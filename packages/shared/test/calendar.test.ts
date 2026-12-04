import { expect, test } from 'vitest';
import { solarToLunar, lunarToSolar, almanacDay } from '../src/lunar/index.js';
import { instances } from '../src/time/index.js';
test.each([
  ['2023-01-22', 2023, 1, 1, false],
  ['2024-02-10', 2024, 1, 1, false],
  ['2025-01-29', 2025, 1, 1, false],
  ['2026-02-17', 2026, 1, 1, false],
  ['2023-03-22', 2023, 2, 1, true],
  ['2024-09-17', 2024, 8, 15, false],
] as const)('converts %s both ways', (date, year, month, day, leap) => {
  expect(solarToLunar(date)).toEqual({
    lunarDay: day,
    lunarMonth: month,
    lunarYear: year,
    leap,
  });
  expect(lunarToSolar(year, month, day, leap)).toBe(date);
});
test('day 30 skips short months and almanac decorations are optional', () => {
  expect(lunarToSolar(2023, 2, 30, true)).toBeNull();
  expect(almanacDay('2024-02-10').labels).toContain('Tết Nguyên đán');
  expect(almanacDay('2024-02-10', true, true).auspiciousHours).toHaveLength(6);
});
test('daily wall time skips the spring gap without consuming count', () => {
  const dates: string[] = [];
  instances(
    {
      calendarId: 'c',
      title: 't',
      guests: [],
      resourceIds: [],
      reminders: [],
      kind: 'event',
      busy: true,
      when: {
        start: '2024-03-09T02:30:00-05:00',
        end: '2024-03-09T03:30:00-05:00',
        timezone: 'America/New_York',
      },
      repeat: { rrule: 'FREQ=DAILY;COUNT=3' },
    },
    Date.parse('2024-04-01'),
    (when) => {
      if ('start' in when) dates.push(when.start);
    },
  );
  expect(dates).toEqual([
    '2024-03-09T07:30:00.000Z',
    '2024-03-11T06:30:00.000Z',
    '2024-03-12T06:30:00.000Z',
  ]);
});

test.each([
  ['both', ['2023-02-20', '2023-03-22']],
  ['regular', ['2023-02-20']],
  ['leap', ['2023-03-22']],
] as const)('lunar series applies %s month policy', (leapMonth, expected) => {
  const dates: string[] = [];
  instances(
    {
      calendarId: 'c',
      title: 'Giỗ',
      guests: [],
      resourceIds: [],
      reminders: [],
      kind: 'event',
      busy: false,
      when: {
        startDate: '2023-01-01',
        endDate: '2023-01-02',
        timezone: 'Asia/Ho_Chi_Minh',
      },
      repeat: { frequency: 'yearly', month: 2, day: 1, leapMonth },
    },
    Date.parse('2024-01-01'),
    (when) => {
      if ('startDate' in when) dates.push(when.startDate);
    },
  );
  expect(dates).toEqual(expected);
});
