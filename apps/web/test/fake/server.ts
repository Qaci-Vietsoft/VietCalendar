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
import { RESOURCES, booking, free, slots } from './m3';
import type { BookingInput } from './m3';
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

/** The server's instance key: the original start. */
const keyOf = (when: When) =>
  isAllDay(when) ? when.startDate : new Date(when.start).toISOString();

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
    return overlaps(event.when, start, end)
      ? [make(event, keyOf(event.when))]
      : [];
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

    const published = (slug: string) =>
      db.schedules.find((s) => s.slug === slug && s.enabled) ??
      fail(404, 'Không có trang này.');
    if (head === 'public') {
      const schedule = published(id!);
      if (sub === 'slots')
        return slots(db, today, q.get('start')!, q.get('end')!);
      if (sub !== 'bookings')
        return {
          title: schedule.title,
          timezone: schedule.timezone,
          durationMinutes: schedule.durationMinutes,
        };
      const { start } = body as BookingInput;
      if (!free(db, start)) fail(409, 'Hết chỗ.');
      const token = nextId('book');
      return (db.bookings[token] = booking(token, start, schedule));
    }
    if (head === 'bookings') {
      const current = db.bookings[id!] ?? fail(404, 'Không có lịch hẹn.');
      if (method === 'GET') return current;
      if (method === 'DELETE') {
        current.status = 'cancelled';
        return undefined;
      }
      const { start } = body as { start: string };
      if (!free(db, start)) fail(409, 'Hết chỗ.');
      return (db.bookings[id!] = booking(id!, start, published(current.slug)));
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
    if (head === 'tasks') {
      if (method === 'GET') return db.tasks;
      if (method === 'DELETE') {
        db.tasks = db.tasks.filter((x) => x.id !== id);
        return undefined;
      }
      const saved = { ...(body as object), id: id ?? nextId('task') };
      db.tasks = [
        ...db.tasks.filter((x) => x.id !== id),
        saved as Db['tasks'][number],
      ];
      return saved;
    }
    if (head === 'notifications') {
      if (method === 'GET') return db.notices;
      db.notices = db.notices.map((n) =>
        n.id === id ? { ...n, read: true } : n,
      );
      return undefined;
    }
    if (head === 'resources') return RESOURCES;
    if (head === 'contacts') {
      if (method === 'GET') return db.contacts;
      if (method === 'DELETE') {
        db.contacts = db.contacts.filter((c) => c.id !== id);
        return undefined;
      }
      const input = body as { name: string; email: string };
      if (db.contacts.some((c) => c.email === input.email && c.id !== id))
        fail(409, 'Trùng email.');
      const saved = { ...input, id: id ?? nextId('c') };
      db.contacts = [...db.contacts.filter((c) => c.id !== id), saved];
      return saved;
    }
    if (head === 'schedules') {
      if (method === 'GET') return db.schedules;
      if (method === 'DELETE') {
        db.schedules = db.schedules.filter((s) => s.id !== id);
        return undefined;
      }
      const input = body as Db['schedules'][number];
      if (db.schedules.some((s) => s.slug === input.slug && s.id !== id))
        fail(409, 'Trùng đường dẫn.');
      const saved = { ...input, id: id ?? nextId('s') };
      db.schedules = [...db.schedules.filter((s) => s.id !== id), saved];
      return saved;
    }
    if (head === 'directory')
      return id === 'people'
        ? db.users
            .filter((u) =>
              `${u.name} ${u.email}`
                .toLowerCase()
                .includes((q.get('search') ?? '').toLowerCase()),
            )
            .map((u) => publicUser(u.id))
        : id === 'groups'
          ? db.groups
          : [];
    if (head === 'availability') {
      const input = body as AvailabilityInput;
      if (input.userIds.includes('u-chi')) fail(403, 'Chưa chia sẻ.');
      return [
        ...availability(db, input),
        ...input.resourceIds.map((subjectId) => ({
          subjectId,
          intervals: db.events
            .filter((e) => e.resourceIds.includes(subjectId))
            .map((e) => e.when as { start: string; end: string }),
        })),
      ];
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
      const search = q.get('search')?.toLowerCase();
      const wanted = search
        ? db.events.filter((e) =>
            [e.title, e.location, e.description].some((v) =>
              v?.toLowerCase().includes(search),
            ),
          )
        : db.events;
      return wanted.flatMap((e) => {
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
      if ((method === 'POST' || method === 'PUT') && !sub) {
        const next = body as EventInput;
        const when = next.when as { start: string; end: string };
        const clash = db.events.some(
          (e) =>
            e.id !== id &&
            e.resourceIds.some((r) => next.resourceIds.includes(r)) &&
            'start' in e.when &&
            Date.parse(e.when.start) < Date.parse(when.end) &&
            Date.parse(e.when.end) > Date.parse(when.start),
        );
        if (clash) fail(409, 'Đã đặt.');
      }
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
      if (sub === 'rsvp' && method === 'GET') {
        const { email } = publicUser(me);
        const { answer, note } = attendee(db, event.id, email);
        return {
          title: event.title,
          when: event.when,
          answer,
          note,
          organizer: 'an@vietcalendar.test',
        };
      }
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
        if (key && !event.repeat && key !== keyOf(event.when))
          fail(404, 'Không tìm thấy lần lặp.');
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
