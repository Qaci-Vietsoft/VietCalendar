import { Temporal } from '@js-temporal/polyfill';
import * as recurrence from 'rrule';
import type { components } from '../generated/schema.js';
import { solarToLunar } from '../lunar/index.js';
// Node resolves rrule's CommonJS entry, while Vite uses its ESM entry.
function resolveRRule(
  module: Pick<typeof recurrence, 'RRule'> & {
    default?: Pick<typeof recurrence, 'RRule'>;
  },
) {
  return (module.default ?? module).RRule;
}
const RRule = resolveRRule(recurrence);
type S = components['schemas'];
const dayMs = 86400000;
const fail = (message: string): never => {
  throw new RangeError(message);
};
export function bounds(when: S['When']) {
  if ('start' in when) return [Date.parse(when.start), Date.parse(when.end)];
  return [when.startDate, when.endDate].map(
    (date) =>
      Temporal.PlainDate.from(date).toZonedDateTime(when.timezone)
        .epochMilliseconds,
  );
}
export function instanceKey(when: S['When']) {
  return 'start' in when ? new Date(when.start).toISOString() : when.startDate;
}
function parseRule(text: string) {
  const parts: Record<string, string> = Object.fromEntries(
    text.split(';').map((part) => part.split('=')),
  );
  const positive = /^[1-9]\d*$/;
  const lists = (value: string, pattern: RegExp) =>
    value.split(',').every((x) => pattern.test(x));
  if (
    !/^\w+=[^=;]+(;\w+=[^=;]+)*$/.test(text) ||
    Object.keys(parts).length !== text.split(';').length ||
    !['DAILY', 'WEEKLY', 'MONTHLY', 'YEARLY'].includes(parts.FREQ) ||
    (parts.COUNT && parts.UNTIL)
  )
    fail('Invalid RRULE');
  for (const [key, v] of Object.entries(parts)) {
    const ok =
      key === 'FREQ' ||
      (['COUNT', 'INTERVAL'].includes(key) && positive.test(v)) ||
      (key === 'UNTIL' && /^\d{8}(T\d{6}Z)?$/.test(v)) ||
      (key === 'BYDAY' && lists(v, /^([+-]?[1-5])?(MO|TU|WE|TH|FR|SA|SU)$/)) ||
      (key === 'BYMONTH' && lists(v, /^([1-9]|1[012])$/)) ||
      (key === 'BYMONTHDAY' && lists(v, /^-?([1-9]|[12]\d|3[01])$/));
    if (!ok) fail('Unsupported RRULE part');
  }
  return RRule.parseString(text);
}
export function validateEvent(e: S['EventInput']) {
  const zone = e.when.timezone;
  new Intl.DateTimeFormat('en', { timeZone: zone });
  const [start, end] = bounds(e.when);
  if (!(start < end)) fail('End must follow start');
  if (
    new Set(e.guests.map((g) => g.email.toLowerCase())).size !==
      e.guests.length ||
    new Set(e.resourceIds).size !== e.resourceIds.length
  )
    fail('Invalid guest or resource');
  if (e.repeat) {
    if ('rrule' in e.repeat) parseRule(e.repeat.rrule);
    else {
      if (
        (e.repeat.frequency === 'yearly') !== (e.repeat.month !== undefined) ||
        ('start' in e.when && zone !== 'Asia/Ho_Chi_Minh')
      )
        fail('Invalid lunar recurrence');
      solarToLunar(
        'startDate' in e.when
          ? e.when.startDate
          : Temporal.Instant.from(e.when.start)
              .toZonedDateTimeISO(zone)
              .toPlainDate()
              .toString(),
      );
    }
  }
}
// Generate original identities through an exclusive instant, preserving elapsed or civil duration.
export function instances(
  e: S['EventInput'],
  end: number,
  visit: (when: S['When'], index: number) => void | boolean,
) {
  const { when, repeat } = e;
  const [start, finish] = bounds(when);
  if (start >= end) return;
  if (!repeat) {
    visit(when, 0);
    return;
  }
  const timed = 'start' in when,
    zone = when.timezone;
  const local = Temporal.Instant.fromEpochMilliseconds(start)
    .toZonedDateTimeISO(zone)
    .toPlainDateTime();
  const float = Date.parse(local.toString() + 'Z');
  const days = timed
    ? 0
    : (Date.parse(when.endDate) - Date.parse(when.startDate)) / dayMs;
  let index = 0;
  function candidate(t: number) {
    if (t > end + 2 * dayMs) return false;
    const dt = Temporal.PlainDateTime.from(
      new Date(t).toISOString().slice(0, -1),
    );
    const z = dt.toZonedDateTime(zone);
    if (!dt.equals(z.toPlainDateTime())) return true;
    const ms = t === float ? start : z.epochMilliseconds;
    if (ms >= end) return false;
    const next = timed
      ? {
          timezone: zone,
          start: new Date(ms).toISOString(),
          end: new Date(ms + finish - start).toISOString(),
        }
      : {
          timezone: zone,
          startDate: dt.toPlainDate().toString(),
          endDate: dt.toPlainDate().add({ days }).toString(),
        };
    return visit(next, index++) !== false;
  }
  if ('rrule' in repeat) {
    const opts = parseRule(repeat.rrule),
      { count, until } = opts;
    const rule = new RRule(
      {
        ...opts,
        count: null,
        until: new Date(Math.min(Date.UTC(9999, 11, 31), end + 2 * dayMs)),
        dtstart: new Date(float),
      },
      true,
    );
    rule.all((d) => {
      if (count && index >= count) return false;
      if (until) {
        const dt = Temporal.PlainDateTime.from(d.toISOString().slice(0, -1));
        if (
          repeat.rrule.match(/UNTIL=\d{8}T/)
            ? dt.toZonedDateTime(zone).epochMilliseconds > until.getTime()
            : d.toISOString().slice(0, 10) > until.toISOString().slice(0, 10)
        )
          return false;
      }
      return candidate(d.getTime());
    });
    return;
  }
  for (let t = float; t < end + 2 * dayMs; t += dayMs) {
    const date = new Date(t).toISOString().slice(0, 10);
    if (date >= '2100' || (repeat.until && date > repeat.until)) break;
    const lunar = solarToLunar(date);
    if (
      lunar.lunarDay === repeat.day &&
      (repeat.frequency === 'monthly' || repeat.month === lunar.lunarMonth) &&
      (repeat.leapMonth === 'both' ||
        lunar.leap === (repeat.leapMonth === 'leap')) &&
      !candidate(t)
    )
      break;
  }
}

export function workingWindows(
  settings: S['Settings'],
  start: number,
  end: number,
  dayType: (date: string) => 'dayOff' | 'workingDay' | undefined,
) {
  const zone = settings.timezone;
  let date = Temporal.Instant.fromEpochMilliseconds(start)
    .toZonedDateTimeISO(zone)
    .toPlainDate();
  const last = Temporal.Instant.fromEpochMilliseconds(end)
    .toZonedDateTimeISO(zone)
    .toPlainDate();
  const windows: number[][] = [];
  while (Temporal.PlainDate.compare(date, last) <= 0) {
    const adjustment = dayType(date.toString());
    let hours = settings.workingHours.filter(
      (w) => w.weekday === date.dayOfWeek,
    );
    if (adjustment === 'workingDay' && !hours.length) {
      const weekday = settings.workingHours.find(
        (w) => w.weekday >= 1 && w.weekday <= 5,
      )?.weekday;
      hours = settings.workingHours.filter((w) => w.weekday === weekday);
    }
    if (adjustment !== 'dayOff')
      for (const w of hours)
        windows.push(
          [w.start, w.end].map(
            (t) =>
              date.toZonedDateTime({ timeZone: zone, plainTime: t })
                .epochMilliseconds,
          ),
        );
    date = date.add({ days: 1 });
  }
  return windows;
}
/** Wall-clock iCalendar stamp (YYYYMMDDTHHmmss) of an instant in a zone. */
export function localStamp(ms: number, zone: string) {
  return Temporal.Instant.fromEpochMilliseconds(ms)
    .toZonedDateTimeISO(zone)
    .toPlainDateTime()
    .toString({ smallestUnit: 'second' })
    .replace(/[-:]/g, '');
}
/** Instant of a wall-clock iCalendar stamp in a zone (earlier time on gaps/folds). */
export function fromLocalStamp(stamp: string, zone: string) {
  const m = /^(\d{4})(\d{2})(\d{2})T(\d{2})(\d{2})(\d{2})$/.exec(stamp);
  if (!m) fail('Invalid date-time ' + stamp);
  const [year, month, day, hour, minute, second] = m!.slice(1).map(Number);
  return Temporal.PlainDateTime.from(
    { year, month, day, hour, minute, second },
    { overflow: 'reject' },
  ).toZonedDateTime(zone).epochMilliseconds;
}
/** ISO civil date of an instant in a zone. */
export function localDate(ms: number, zone: string) {
  return Temporal.Instant.fromEpochMilliseconds(ms)
    .toZonedDateTimeISO(zone)
    .toPlainDate()
    .toString();
}
