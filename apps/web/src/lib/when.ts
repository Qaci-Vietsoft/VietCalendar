import {
  DAY_MS,
  addDays,
  diffDays,
  instantFromWall,
  isoInZone,
  toUTC,
  wallMs,
  weekday,
  parts,
  zoned,
} from './date';
import { isAllDay, isLunar } from './types';
import type { Day, EventInput, Repeat, Scope, When } from './types';

/** A drag or keyboard change, measured on the viewer's calendar grid. */
export interface Delta {
  startDays: number;
  startMinutes: number;
  endDays: number;
  endMinutes: number;
}
export const noDelta: Delta = {
  startDays: 0,
  startMinutes: 0,
  endDays: 0,
  endMinutes: 0,
};

export function applyDelta(when: When, delta: Delta, viewZone: string): When {
  if (isAllDay(when)) {
    const startDate = addDays(when.startDate, delta.startDays);
    let endDate = addDays(when.endDate, delta.endDays);
    if (endDate <= startDate) endDate = addDays(startDate, 1);
    return { ...when, startDate, endDate };
  }
  const shift = (value: string, days: number, minutes: number) =>
    instantFromWall(
      wallMs(Date.parse(value), viewZone) + days * DAY_MS + minutes * 60_000,
      viewZone,
    );
  const moveOnly =
    delta.startDays === delta.endDays &&
    delta.startMinutes === delta.endMinutes;
  const start = shift(when.start, delta.startDays, delta.startMinutes);
  // A move keeps the elapsed duration, even across a DST change.
  let end = moveOnly
    ? start + (Date.parse(when.end) - Date.parse(when.start))
    : shift(when.end, delta.endDays, delta.endMinutes);
  if (end <= start) end = start + 15 * 60_000;
  return {
    start: isoInZone(start, when.timezone),
    end: isoInZone(end, when.timezone),
    timezone: when.timezone,
  };
}

/** Wall-clock start/end of a value, in its own zone. */
function walls(w: When) {
  return isAllDay(w)
    ? [toUTC(w.startDate), toUTC(w.endDate)]
    : [
        wallMs(Date.parse(w.start), w.timezone),
        wallMs(Date.parse(w.end), w.timezone),
      ];
}

/**
 * For scope=all the API replaces the series master, so the change made to one
 * instance has to be replayed on the master's anchor.
 */
export function rebaseWhen(master: When, before: When, after: When): When {
  // Switching all-day or zone has no meaningful offset: keep the master date.
  if (
    isAllDay(master) !== isAllDay(after) ||
    isAllDay(before) !== isAllDay(after)
  ) {
    const days = diffDays(startDateOf(after), startDateOf(before));
    const anchor = addDays(startDateOf(master), days);
    const offset = diffDays(anchor, startDateOf(after));
    return applyDelta(
      after,
      { ...noDelta, startDays: offset, endDays: offset },
      after.timezone,
    );
  }
  const [m0] = walls(master);
  const [b0, b1] = walls(before);
  const [a0, a1] = walls(after);
  const [, m1] = walls(master);
  const start = m0! + (a0! - b0!);
  // The change in length, not the length: an exception may have its own.
  const end = start + (m1! - m0!) + (a1! - a0! - (b1! - b0!));
  if (isAllDay(after))
    return {
      startDate: new Date(start).toISOString().slice(0, 10),
      endDate: new Date(end).toISOString().slice(0, 10),
      timezone: after.timezone,
    };
  return {
    start: isoInZone(instantFromWall(start, after.timezone), after.timezone),
    end: isoInZone(instantFromWall(end, after.timezone), after.timezone),
    timezone: after.timezone,
  };
}

export const startDateOf = (w: When) =>
  isAllDay(w) ? w.startDate : zoned(w.start, w.timezone).date;

const CODES = ['MO', 'TU', 'WE', 'TH', 'FR', 'SA', 'SU'];

/** Keeps a rule's day selectors consistent after its anchor changes date. */
export function shiftRepeat(
  repeat: Repeat,
  oldDate: string,
  newDate: string,
  lunarDay?: Day,
): Repeat {
  if (oldDate === newDate) return repeat;
  if (isLunar(repeat)) {
    if (!lunarDay) return repeat;
    return {
      ...repeat,
      day: lunarDay.lunarDay,
      ...(repeat.frequency === 'yearly' ? { month: lunarDay.lunarMonth } : {}),
    };
  }
  const days = diffDays(newDate, oldDate);
  const rrule = repeat.rrule
    .split(';')
    .map((part) => {
      const [key, value = ''] = part.split('=');
      if (key === 'BYDAY' && /^[A-Z,]+$/.test(value))
        return `BYDAY=${value
          .split(',')
          .map((c) => CODES[(((CODES.indexOf(c) + days) % 7) + 7) % 7])
          .join(',')}`;
      if (key === 'BYMONTHDAY' && Number(value) === parts(oldDate).d)
        return `BYMONTHDAY=${parts(newDate).d}`;
      if (key === 'BYMONTH' && Number(value) === parts(oldDate).m)
        return `BYMONTH=${parts(newDate).m}`;
      return part;
    })
    .join(';');
  return { rrule };
}

export const weekdayCode = (date: string) => CODES[weekday(date) - 1]!;

const FIELDS = [
  'calendarId',
  'title',
  'kind',
  'busy',
  'location',
  'description',
  'reminders',
  'guests',
  'resourceIds',
] as const;

/** The master with only what differs between the instance and its edit. */
function patched(
  master: EventInput,
  original: EventInput,
  edited: EventInput,
): EventInput {
  const same = (a: unknown, b: unknown) =>
    JSON.stringify(a ?? '') === JSON.stringify(b ?? '');
  return {
    ...master,
    ...Object.fromEntries(
      FIELDS.filter((k) => !same(original[k], edited[k])).map((k) => [
        k,
        edited[k],
      ]),
    ),
  };
}

/** Builds the PUT body for a scope from the edited instance. */
export function inputForScope(args: {
  scope: Scope;
  master: EventInput;
  before: When;
  edited: EventInput;
  repeatChanged: boolean;
  newLunarDay?: Day;
  /** The instance as it was; keeps its own text off the whole series. */
  original?: EventInput;
}): EventInput {
  const { scope, master, before, edited, repeatChanged, newLunarDay } = args;
  const oldDate = startDateOf(before);
  const newDate = startDateOf(edited.when);
  const repeat =
    edited.repeat && !repeatChanged && scope !== 'this'
      ? shiftRepeat(edited.repeat, oldDate, newDate, newLunarDay)
      : edited.repeat;
  const when =
    scope === 'all'
      ? rebaseWhen(master.when, before, edited.when)
      : edited.when;
  const base =
    scope === 'all' && args.original
      ? patched(master, args.original, edited)
      : edited;
  return { ...base, when, ...(repeat ? { repeat } : {}) };
}
