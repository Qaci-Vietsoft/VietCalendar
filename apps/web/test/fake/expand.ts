// TEST FAKE: recurrence expansion comes from the shared module.
import { instances } from '@vietcalendar/shared/time';
import {
  addDays,
  diffDays,
  instantAt,
  isoInZone,
  toUTC,
  zoned,
} from '../../src/lib/date';
import { isAllDay } from '../../src/lib/types';
import type { EventInput, Repeat, When } from '../../src/lib/types';
import { startDateOf } from '../../src/lib/when';

export function ruleParts(rrule: string) {
  return Object.fromEntries(
    rrule.split(';').map((p) => p.split('=') as [string, string]),
  );
}

/** Original start dates of the series before `beforeDate` (exclusive). */
export function seriesDates(when: When, repeat: Repeat, beforeDate: string) {
  const dates: string[] = [];
  const event = { when, repeat } as EventInput;
  instances(event, toUTC(addDays(beforeDate, 2)), (next) => {
    const date = startDateOf(next);
    if (date >= beforeDate) return false;
    dates.push(date);
  });
  return dates;
}

/** The master's span moved onto another civil date. */
export function instanceAt(when: When, date: string): When {
  const offset = diffDays(date, startDateOf(when));
  if (isAllDay(when))
    return {
      ...when,
      startDate: date,
      endDate: addDays(when.endDate, offset),
    };
  const start = instantAt(
    date,
    zoned(when.start, when.timezone).minutes,
    when.timezone,
  );
  const duration = Date.parse(when.end) - Date.parse(when.start);
  return {
    start: isoInZone(start, when.timezone),
    end: isoInZone(start + duration, when.timezone),
    timezone: when.timezone,
  };
}
