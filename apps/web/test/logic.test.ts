import { describe, expect, test } from 'vitest';
import type { EventInput } from '../src/lib/types';
import { fromForm, toForm } from '../src/components/repeat';
import {
  formatDate,
  instantAt,
  isoInZone,
  parseDate,
  startOfWeek,
} from '../src/lib/date';
import { layoutColumns } from '../src/lib/layout';
import { applyDelta, inputForScope, noDelta } from '../src/lib/when';
import { icsReason } from '../src/lib/icsError';
import { move } from '../src/views/model';

const VN = 'Asia/Ho_Chi_Minh';

describe('dates', () => {
  test('uses dd/mm/yyyy and Monday-first weeks', () => {
    expect(formatDate('2026-12-04')).toBe('04/12/2026');
    expect(parseDate('4/12/2026')).toBe('2026-12-04');
    expect(parseDate('31/02/2026')).toBeNull();
    expect(startOfWeek('2026-12-06')).toBe('2026-11-30');
  });

  test('a move keeps elapsed time and the event zone across DST', () => {
    const zone = 'America/New_York';
    const start = instantAt('2026-03-07', 9 * 60, zone);
    const moved = applyDelta(
      {
        start: isoInZone(start, zone),
        end: isoInZone(start + 3_600_000, zone),
        timezone: zone,
      },
      move(1),
      zone,
    );
    expect(moved).toEqual({
      start: '2026-03-08T09:00:00-04:00',
      end: '2026-03-08T10:00:00-04:00',
      timezone: zone,
    });
  });

  test('all-day spans keep an exclusive end', () => {
    expect(
      applyDelta(
        { startDate: '2026-12-04', endDate: '2026-12-05', timezone: VN },
        { ...noDelta, endDays: 2 },
        VN,
      ),
    ).toMatchObject({ startDate: '2026-12-04', endDate: '2026-12-07' });
  });
});

describe('series scopes', () => {
  const at = (date: string, hour: string) => `${date}T${hour}:00:00+07:00`;
  const series: EventInput = {
    calendarId: 'c',
    title: 'Họp',
    kind: 'event',
    busy: true,
    guests: [],
    resourceIds: [],
    reminders: [],
    when: {
      start: at('2026-11-30', '09'),
      end: at('2026-11-30', '10'),
      timezone: VN,
    },
    repeat: { rrule: 'FREQ=WEEKLY;BYDAY=MO,WE' },
  };
  const before = {
    start: at('2026-12-07', '09'),
    end: at('2026-12-07', '10'),
    timezone: VN,
  };
  const edited = {
    ...series,
    when: {
      start: at('2026-12-08', '11'),
      end: at('2026-12-08', '12'),
      timezone: VN,
    },
  };

  test('all replays the change on the master and shifts BYDAY', () => {
    const body = inputForScope({
      scope: 'all',
      master: series,
      before,
      edited,
      repeatChanged: false,
    });
    expect(body.when).toMatchObject({ start: at('2026-12-01', '11') });
    expect(body.repeat).toEqual({ rrule: 'FREQ=WEEKLY;BYDAY=TU,TH' });
  });

  test('this keeps the rule and the instance time', () => {
    const body = inputForScope({
      scope: 'this',
      master: series,
      before,
      edited,
      repeatChanged: false,
    });
    expect(body.when).toBe(edited.when);
    expect(body.repeat).toEqual(series.repeat);
  });
});

test('overlapping events share columns and touching ones do not', () => {
  const placed = layoutColumns([
    { start: 60, end: 120 },
    { start: 90, end: 150 },
    { start: 150, end: 180 },
  ]);
  expect(placed.map((p) => [p.column, p.columns])).toEqual([
    [0, 2],
    [1, 2],
    [0, 1],
  ]);
});

test('repeat form round-trips solar and lunar rules', () => {
  const rules = [
    { rrule: 'FREQ=MONTHLY;INTERVAL=2;UNTIL=20270101' },
    { rrule: 'FREQ=WEEKLY;BYDAY=MO' },
    {
      frequency: 'yearly' as const,
      day: 10,
      month: 3,
      leapMonth: 'both' as const,
    },
  ];
  for (const rule of rules) expect(fromForm(toForm(rule), true)).toEqual(rule);
});

test('moving a changed occurrence for the whole series keeps its text out', () => {
  const at = (date: string, from: string, to: string) => ({
    start: `${date}T${from}:00+07:00`,
    end: `${date}T${to}:00+07:00`,
    timezone: 'Asia/Ho_Chi_Minh',
  });
  const master: EventInput = {
    calendarId: 'c',
    title: 'Họp tuần',
    when: at('2026-12-07', '09:00', '10:00'),
    repeat: { rrule: 'FREQ=WEEKLY' },
    kind: 'event',
    busy: true,
    guests: [],
    resourceIds: [],
    reminders: [],
  };
  const original: EventInput = {
    ...master,
    title: 'Họp tổng kết',
    location: 'Phòng 2',
    when: at('2026-12-14', '09:00', '11:00'),
  };
  const body = inputForScope({
    scope: 'all',
    master,
    original,
    before: original.when,
    edited: { ...original, when: at('2026-12-14', '09:15', '11:15') },
    repeatChanged: false,
  });
  expect(body.title).toBe('Họp tuần');
  expect(body.location).toBeUndefined();
  expect(body.when).toEqual(at('2026-12-07', '09:15', '10:15'));
});

test('import refusals are explained in Vietnamese', () => {
  expect(icsReason('Not an iCalendar file')).toBe(
    'đây không phải tệp iCalendar (.ics)',
  );
  expect(icsReason('abc@x: Unsupported RRULE part')).toBe(
    'có quy tắc lặp lại không được hỗ trợ (sự kiện abc@x)',
  );
  expect(icsReason('Something new')).toBe('tệp có nội dung chưa được hỗ trợ');
});
