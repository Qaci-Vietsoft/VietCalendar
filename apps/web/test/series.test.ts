import { expect, test } from 'vitest';
import { expandSeries, subtract } from '../src/lib/series';

const when = {
  start: '2026-12-07T09:00:00+07:00',
  end: '2026-12-07T10:00:00+07:00',
  timezone: 'Asia/Ho_Chi_Minh',
};

test('expands a series the way the server reserves it', async () => {
  const weekly = await expandSeries(when, { rrule: 'FREQ=WEEKLY;COUNT=3' });
  expect(weekly.tooLong).toBe(false);
  expect(
    weekly.occurrences.map((o) => new Date(o.start).toISOString()),
  ).toEqual([
    '2026-12-07T02:00:00.000Z',
    '2026-12-14T02:00:00.000Z',
    '2026-12-21T02:00:00.000Z',
  ]);
  // An open-ended room series is refused beyond 366 days.
  expect((await expandSeries(when, { rrule: 'FREQ=DAILY' })).tooLong).toBe(
    true,
  );
  expect((await expandSeries(when, undefined)).occurrences).toHaveLength(1);
});

test('cuts an event’s own reservation out of busy time', () => {
  const at = (hour: number) => Date.UTC(2026, 0, 1, hour);
  expect(
    subtract(
      [{ start: '2026-01-01T09:00:00Z', end: '2026-01-01T12:00:00Z' }],
      [{ start: at(10), end: at(11) }],
    ),
  ).toEqual([
    { start: at(9), end: at(10) },
    { start: at(11), end: at(12) },
  ]);
});
