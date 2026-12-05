import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { solarToLunar, lunarToSolar, almanacDay } from '../src/lunar/index.js';
import { instances } from '../src/time/index.js';
const fixtures = JSON.parse(
  readFileSync(new URL('./calendar-fixtures.json', import.meta.url), 'utf8'),
) as {
  lunar: [string, number, number, number, boolean][];
  springGap: {
    when: { start: string; end: string; timezone: string };
    repeat: { rrule: string };
    end: string;
    starts: string[];
  };
  solarRules: [string, string[]][];
  leapPolicies: ['both' | 'regular' | 'leap', string[]][];
};

test.each(fixtures.lunar)(
  'converts %s both ways',
  (date, year, month, day, leap) => {
    expect(solarToLunar(date)).toEqual({
      lunarDay: day,
      lunarMonth: month,
      lunarYear: year,
      leap,
    });
    expect(lunarToSolar(year, month, day, leap)).toBe(date);
  },
);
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
      when: fixtures.springGap.when,
      repeat: fixtures.springGap.repeat,
    },
    Date.parse(fixtures.springGap.end),
    (when) => {
      if ('start' in when) dates.push(when.start);
    },
  );
  expect(dates).toEqual(fixtures.springGap.starts);
});

test.each(fixtures.leapPolicies)(
  'lunar series applies %s month policy',
  (leapMonth, expected) => {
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
  },
);

test.each(fixtures.solarRules)('expands %s', (rrule, expected) => {
  const dates: string[] = [];
  instances(
    {
      calendarId: 'c',
      title: 't',
      kind: 'event',
      busy: true,
      guests: [],
      reminders: [],
      resourceIds: [],
      when: { startDate: '2024-01-01', endDate: '2024-01-02', timezone: 'UTC' },
      repeat: { rrule },
    },
    Date.parse('2026-01-01'),
    (when) => {
      if ('startDate' in when) dates.push(when.startDate);
    },
  );
  expect(dates).toEqual(expected);
});
