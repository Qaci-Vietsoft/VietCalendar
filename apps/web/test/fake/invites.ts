// TEST FAKE: invitations and free/busy until Backend M2 lands. Component
// tests only; the Playwright suite runs against the real API.
import { instantAt, weekday, zoned } from '../../src/lib/date';
import { isAllDay } from '../../src/lib/types';
import type {
  Attendee,
  AvailabilityInput,
  Invitation,
  Reply,
  Timed,
  When,
} from '../../src/lib/types';
import { defaultSettings } from './seed';
import type { Db, Stored } from './seed';

export const inviteToken = (eventId: string, email: string) =>
  `tok~${eventId}~${email}`;

const bounds = (when: When) =>
  isAllDay(when)
    ? [
        instantAt(when.startDate, 0, when.timezone),
        instantAt(when.endDate, 0, when.timezone),
      ]
    : [Date.parse(when.start), Date.parse(when.end)];

export function attendee(db: Db, eventId: string, email: string): Attendee {
  return (
    db.replies[inviteToken(eventId, email)] ?? {
      email,
      answer: 'pending',
      note: '',
    }
  );
}

export function reply(
  db: Db,
  eventId: string,
  email: string,
  patch: Reply | { proposal: Timed },
) {
  db.replies[inviteToken(eventId, email)] = {
    ...attendee(db, eventId, email),
    ...patch,
  };
}

export const isGuest = (event: Stored, email: string) =>
  event.guests.some((g) => g.email === email);

export function invitation(db: Db, token: string): Invitation | undefined {
  const [, eventId, email] = token.split('~');
  const event = db.events.find((e) => e.id === eventId);
  if (!event || !email || !isGuest(event, email)) return;
  const { answer, note, proposal } = attendee(db, event.id, email);
  return {
    organizer: db.users.find(
      (u) =>
        u.id === db.calendars.find((c) => c.id === event.calendarId)!.ownerId,
    )!.email,
    title: event.title,
    when: event.when,
    answer,
    note,
    ...(proposal ? { proposal } : {}),
    ...(event.location ? { location: event.location } : {}),
  };
}

/** Busy spans of a user: their own events and accepted invitations. */
function busy(db: Db, userId: string) {
  const email = db.users.find((u) => u.id === userId)!.email;
  const owned = new Set(
    db.calendars.filter((c) => c.ownerId === userId).map((c) => c.id),
  );
  return db.events
    .filter(
      (e) =>
        (e.busy || e.kind === 'outOfOffice') &&
        (owned.has(e.calendarId) ||
          (isGuest(e, email) && attendee(db, e.id, email).answer === 'yes')),
    )
    .map((e) => bounds(e.when));
}

export function availability(db: Db, input: AvailabilityInput) {
  const from = Date.parse(input.range.start!);
  const to = Date.parse(input.range.end!);
  return input.userIds.map((subjectId) => ({
    subjectId,
    intervals: busy(db, subjectId)
      .filter(([a, b]) => a! < to && b! > from)
      .map(([a, b]) => ({
        start: new Date(Math.max(a!, from)).toISOString(),
        end: new Date(Math.min(b!, to)).toISOString(),
      })),
  }));
}

export function suggestions(db: Db, input: AvailabilityInput) {
  const from = Date.parse(input.range.start!);
  const to = Date.parse(input.range.end!);
  const length = input.durationMinutes * 60_000;
  const people = input.userIds.map((id) => ({
    settings: db.settings[id] ?? defaultSettings(),
    busy: busy(db, id),
  }));
  const fits = (start: number) =>
    people.every(({ settings, busy }) => {
      const local = zoned(start, settings.timezone);
      return (
        settings.workingHours.some((w) => {
          const at = (time: string) =>
            instantAt(
              local.date,
              Number(time.slice(0, 2)) * 60 + Number(time.slice(3)),
              settings.timezone,
            );
          return (
            w.weekday === weekday(local.date) &&
            start >= at(w.start) &&
            start + length <= at(w.end)
          );
        }) && busy.every(([a, b]) => a! >= start + length || b! <= start)
      );
    });
  const slots = [];
  for (let start = from; start + length <= to; start += 15 * 60_000)
    if (fits(start))
      slots.push({
        start: new Date(start).toISOString(),
        end: new Date(start + length).toISOString(),
      });
  return slots;
}
