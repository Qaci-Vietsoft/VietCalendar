// TEST FAKE: an in-memory stand-in for the API, injected as the client's fetch
// so component tests stay hermetic. The Playwright smoke uses the real API.
import { addDays, zoned } from '../../src/lib/date';
import { isAllDay } from '../../src/lib/types';
import type {
  AvailabilityInput,
  EventData,
  EventInput,
  Occurrence,
  Reply,
  Scope,
  Timed,
  When,
} from '../../src/lib/types';
import { startDateOf } from '../../src/lib/when';
import { instanceAt, ruleParts, seriesDates } from './expand';
import { almanacDay } from '@vietcalendar/shared/lunar';
import {
  attendee,
  availability,
  invitation,
  isGuest,
  reply,
  suggestions,
} from './invites';
import { defaultSettings, seed } from './seed';
import type { Db, Stored } from './seed';

const KEY = 'vietcalendar-mock-db';

export interface Store {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

const strip = ({ exceptions: _exceptions, ...event }: Stored): EventData => {
  void _exceptions;
  return event;
};

function overlaps(when: When, start: number, end: number) {
  const [from, to] = isAllDay(when)
    ? [
        Date.parse(`${when.startDate}T00:00:00+07:00`),
        Date.parse(`${when.endDate}T00:00:00+07:00`),
      ]
    : [Date.parse(when.start), Date.parse(when.end)];
  return from < end && to > start;
}

function occurrences(event: Stored, start: number, end: number): Occurrence[] {
  const make = (
    e: EventData,
    instanceKey: string,
    when = e.when,
  ): Occurrence => ({
    eventId: event.id,
    instanceKey,
    calendarId: e.calendarId,
    title: e.title,
    when,
    kind: e.kind,
    busy: e.busy,
  });
  if (!event.repeat)
    return overlaps(event.when, start, end) ? [make(event, event.id)] : [];
  const horizon = addDays(new Date(end).toISOString().slice(0, 10), 2);
  const result: Occurrence[] = [];
  for (const date of seriesDates(event.when, event.repeat, horizon)) {
    if (date in event.exceptions) continue;
    const when = instanceAt(event.when, date);
    if (overlaps(when, start, end)) result.push(make(event, date, when));
  }
  for (const [date, override] of Object.entries(event.exceptions))
    if (override && overlaps(override.when, start, end))
      result.push(make(override, date));
  return result;
}

function truncate(event: Stored, key: string) {
  const repeat = event.repeat!;
  if ('rrule' in repeat) {
    const r: Record<string, string> = ruleParts(repeat.rrule);
    delete r.COUNT;
    r.UNTIL = addDays(key, -1).replaceAll('-', '');
    event.repeat = {
      rrule: Object.entries(r)
        .map((p) => p.join('='))
        .join(';'),
    };
  } else event.repeat = { ...repeat, until: addDays(key, -1) };
  for (const date of Object.keys(event.exceptions))
    if (date >= key) delete event.exceptions[date];
}

export function createMockServer(
  store: Store,
  today = zoned(Date.now(), 'Asia/Ho_Chi_Minh').date,
) {
  const saved = store.getItem(KEY);
  const db: Db = saved ? (JSON.parse(saved) as Db) : seed(today);
  const nextId = (prefix: string) => `${prefix}-${++db.seq}`;

  function route(method: string, url: URL, body: unknown): unknown {
    const path = url.pathname
      .replace(/^\/api\/v1/, '')
      .split('/')
      .slice(1);
    const [head, rawId, sub] = path;
    const id = rawId && decodeURIComponent(rawId);
    const q = url.searchParams;
    const fail = (status: number, message: string): never => {
      throw { status, message };
    };
    const publicUser = (userId: string) => {
      const user = db.users.find((u) => u.id === userId)!;
      return {
        id: user.id,
        name: user.name,
        email: user.email,
        orgRole: user.orgRole,
      };
    };

    if (head === 'auth') {
      const input = body as { name: string; email: string; password: string };
      if (id === 'logout') {
        db.session = null;
        return undefined;
      }
      if (id === 'register') {
        if (db.users.some((u) => u.email === input.email))
          fail(409, 'Email này đã được đăng ký.');
        const user = { id: nextId('u'), orgRole: 'member' as const, ...input };
        db.users.push(user);
        db.calendars.push({
          id: nextId('cal'),
          name: 'Cá nhân',
          color: '#0f766e',
          ownerId: user.id,
          effectiveRole: 'manage',
          orgDefault: 'none',
        });
        db.session = user.id;
        return publicUser(user.id);
      }
      const user = db.users.find(
        (u) => u.email === input.email && u.password === input.password,
      );
      if (!user) return fail(401, 'Email hoặc mật khẩu chưa đúng.');
      db.session = user.id;
      return publicUser(user.id);
    }

    if (head === 'invites') {
      const [, eventId, email] = id!.split('~');
      if (!invitation(db, id!)) fail(404, 'Không tìm thấy lời mời.');
      if (sub === 'rsvp') reply(db, eventId!, email!, body as Reply);
      if (sub === 'proposal') {
        reply(db, eventId!, email!, { proposal: body as Timed });
        return undefined;
      }
      return invitation(db, id!);
    }

    const me = db.session ?? fail(401, 'Chưa đăng nhập.');
    const mine = db.calendars.filter(
      (c) => c.ownerId === me || (me === 'u-an' && c.id === 'cal-team'),
    );

    if (head === 'me') {
      if (id !== 'settings') return publicUser(me);
      if (method === 'PUT') db.settings[me] = body as Db['settings'][string];
      return (db.settings[me] ??= defaultSettings());
    }
    if (head === 'calendars') {
      if (!id) {
        if (method === 'GET') return mine;
        const created = {
          ...(body as { name: string; color: string; orgDefault: 'none' }),
          id: nextId('cal'),
          ownerId: me,
          effectiveRole: 'manage' as const,
        };
        db.calendars.push(created);
        return created;
      }
      const calendar =
        mine.find((c) => c.id === id) ?? fail(404, 'Không tìm thấy lịch.');
      if (sub === 'acl') {
        if (method === 'GET') return db.acl[id] ?? [];
        db.acl[id] = body as Db['acl'][string];
        return undefined;
      }
      if (method === 'PUT') return Object.assign(calendar, body);
      db.calendars = db.calendars.filter((c) => c.id !== id);
      db.events = db.events.filter((e) => e.calendarId !== id);
      return undefined;
    }
    if (head === 'directory')
      return id === 'people'
        ? db.users.map((u) => publicUser(u.id))
        : id === 'groups'
          ? db.groups
          : [];
    if (head === 'availability') {
      const input = body as AvailabilityInput;
      if (input.userIds.includes('u-chi')) fail(403, 'Chưa chia sẻ.');
      return availability(db, input);
    }
    if (head === 'suggestions')
      return suggestions(db, body as AvailabilityInput);
    if (head === 'occurrences') {
      const ids = q.getAll('calendarIds');
      const start = Date.parse(q.get('start')!);
      const end = Date.parse(q.get('end')!);
      const { email } = publicUser(me);
      // Invitations show up in the guest's own (first) calendar.
      const primary = db.calendars.find((c) => c.ownerId === me)?.id;
      return db.events.flatMap((e) => {
        if (primary && ids.includes(primary) && isGuest(e, email))
          return occurrences(e, start, end).map((o) => ({
            ...o,
            calendarId: primary,
            answer: attendee(db, e.id, email).answer,
          }));
        return ids.includes(e.calendarId) ? occurrences(e, start, end) : [];
      });
    }
    if (head === 'almanac') {
      const settings = db.settings[me] ?? defaultSettings();
      const days = [];
      for (
        let date = q.get('start')!;
        date < q.get('end')!;
        date = addDays(date, 1)
      ) {
        const day = almanacDay(
          date,
          settings.showSolarTerms,
          settings.showAuspicious,
        );
        const adjustment = db.adjustments.find((a) => a.date === date);
        if (adjustment) day.labels.push(adjustment.label);
        days.push(day);
      }
      return days;
    }
    if (head === 'adjustments') {
      if (method === 'GET') return db.adjustments;
      if (method === 'POST') {
        const created = {
          ...(body as Omit<Db['adjustments'][number], 'id'>),
          id: nextId('adj'),
        };
        db.adjustments.push(created);
        return created;
      }
      db.adjustments = db.adjustments.filter((a) => a.id !== id);
      return undefined;
    }
    if (head === 'events') {
      if (!id) {
        const created: Stored = {
          ...(body as EventInput),
          id: nextId('ev'),
          exceptions: {},
        };
        db.events.push(created);
        return strip(created);
      }
      const event =
        db.events.find((e) => e.id === id) ??
        fail(404, 'Không tìm thấy sự kiện.');
      if (sub === 'attendees')
        return event.guests.map((g) => attendee(db, event.id, g.email));
      if (sub === 'rsvp' || sub === 'proposal') {
        const { email } = publicUser(me);
        if (!isGuest(event, email)) fail(403, 'Không phải khách mời.');
        reply(
          db,
          event.id,
          email,
          sub === 'rsvp' ? (body as Reply) : { proposal: body as Timed },
        );
        return undefined;
      }
      const key = q.get('instanceKey');
      const scope = q.get('scope') as Scope | null;
      if (method === 'GET') {
        if (!key || !event.repeat) return strip(event);
        return (
          event.exceptions[key] ?? {
            ...strip(event),
            when: instanceAt(event.when, key),
          }
        );
      }
      if (scope !== 'all' && event.repeat && !key)
        fail(422, 'Thiếu instanceKey.');
      if (method === 'DELETE') {
        if (
          !event.repeat ||
          scope === 'all' ||
          (scope === 'following' && key! <= startDateOf(event.when))
        )
          db.events = db.events.filter((e) => e !== event);
        else if (scope === 'this') event.exceptions[key!] = null;
        else truncate(event, key!);
        return undefined;
      }
      const input = body as EventInput;
      if (event.repeat && scope === 'this') {
        event.exceptions[key!] = { ...input, id: event.id };
        return event.exceptions[key!];
      }
      if (
        event.repeat &&
        scope === 'following' &&
        key! > startDateOf(event.when)
      ) {
        const next: Stored = {
          ...input,
          id: nextId('ev'),
          exceptions: Object.fromEntries(
            Object.entries(event.exceptions).filter(([date]) => date >= key!),
          ),
        };
        if (next.repeat && 'rrule' in next.repeat) {
          const r: Record<string, string> = ruleParts(next.repeat.rrule);
          if (r.COUNT) {
            const used = seriesDates(event.when, event.repeat, key!).length;
            r.COUNT = String(Number(r.COUNT) - used);
            next.repeat = {
              rrule: Object.entries(r)
                .map((p) => p.join('='))
                .join(';'),
            };
          }
        }
        truncate(event, key!);
        db.events.push(next);
        return strip(next);
      }
      const replaced: Stored = {
        ...input,
        id: event.id,
        exceptions: event.exceptions,
      };
      db.events[db.events.indexOf(event)] = replaced;
      return strip(replaced);
    }
    return fail(404, 'Không tìm thấy.');
  }

  return async function mockFetch(request: Request): Promise<Response> {
    const text = await request.text();
    try {
      const result = route(
        request.method,
        new URL(request.url),
        text ? JSON.parse(text) : undefined,
      );
      const json = result === undefined ? null : JSON.stringify(result);
      store.setItem(KEY, JSON.stringify(db));
      return new Response(json, {
        status: json === null ? 204 : 200,
        headers: { 'content-type': 'application/json' },
      });
    } catch (error) {
      const { status = 500, message = String(error) } = error as {
        status?: number;
        message?: string;
      };
      return new Response(JSON.stringify({ code: 'mock', message }), {
        status,
        headers: { 'content-type': 'application/json' },
      });
    }
  };
}
