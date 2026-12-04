// TEST FAKE: demo data relative to first launch.
import { addDays, instantAt, isoInZone, startOfWeek } from '../../src/lib/date';
import type {
  Adjustment,
  Attendee,
  Calendar,
  EventData,
  Grant,
  Group,
  Notice,
  Task,
  Settings,
  User,
  When,
} from '../../src/lib/types';
import { m3Seed } from './m3';
import type { M3 } from './m3';
import { solarToLunar } from '@vietcalendar/shared/lunar';

export const DEMO_EMAIL = 'an@vietcalendar.test';
export const DEMO_PASSWORD = 'matkhau123';
const TZ = 'Asia/Ho_Chi_Minh';

export interface Stored extends EventData {
  /** Keyed by original start date; null means cancelled. */
  exceptions: Record<string, EventData | null>;
}
export interface Db extends M3 {
  tasks: Task[];
  notices: Notice[];
  session: string | null;
  users: (User & { password: string })[];
  settings: Record<string, Settings>;
  calendars: Calendar[];
  acl: Record<string, Grant[]>;
  events: Stored[];
  /** Guest answers, keyed by invitation token. */
  replies: Record<string, Attendee>;
  groups: Group[];
  adjustments: Adjustment[];
  seq: number;
}

export const defaultSettings = (): Settings => ({
  timezone: TZ,
  locale: 'vi-VN',
  theme: 'system',
  showSolarTerms: false,
  showAuspicious: false,
  workingHours: [1, 2, 3, 4, 5].map((weekday) => ({
    weekday,
    start: '08:30',
    end: '17:30',
  })),
  hiddenCalendarIds: [],
});

export function seed(today: string): Db {
  const monday = startOfWeek(today);
  const timed = (day: number, from: number, to: number): When => ({
    start: isoInZone(instantAt(addDays(monday, day), from * 60, TZ), TZ),
    end: isoInZone(instantAt(addDays(monday, day), to * 60, TZ), TZ),
    timezone: TZ,
  });
  const allDay = (day: number, length: number): When => ({
    startDate: addDays(monday, day),
    endDate: addDays(monday, day + length),
    timezone: TZ,
  });
  let n = 0;
  const event = (
    calendarId: string,
    title: string,
    when: When,
    extra: Partial<EventData> = {},
  ): Stored => ({
    id: `ev-${++n}`,
    calendarId,
    title,
    when,
    kind: 'event',
    busy: true,
    guests: [],
    resourceIds: [],
    reminders: [],
    exceptions: {},
    ...extra,
  });
  const calendar = (
    id: string,
    name: string,
    color: string,
    ownerId: string,
    effectiveRole: Calendar['effectiveRole'],
  ): Calendar => ({
    id,
    name,
    color,
    ownerId,
    effectiveRole,
    orgDefault: 'none',
  });
  // A date ten days out gives the giỗ series a visible first occurrence.
  const gio = addDays(today, 10);
  const lunar = solarToLunar(gio);
  const gioWhen: When = {
    startDate: gio,
    endDate: addDays(gio, 1),
    timezone: TZ,
  };
  let ram = today;
  while (solarToLunar(ram).lunarDay !== 15) ram = addDays(ram, -1);

  return {
    session: null,
    users: [
      {
        id: 'u-an',
        name: 'Nguyễn Minh An',
        email: DEMO_EMAIL,
        orgRole: 'admin',
        password: DEMO_PASSWORD,
      },
      {
        id: 'u-binh',
        name: 'Trần Thu Bình',
        email: 'binh@vietcalendar.test',
        orgRole: 'member',
        password: DEMO_PASSWORD,
      },
      {
        id: 'u-chi',
        name: 'Lê Hoàng Chi',
        email: 'chi@vietcalendar.test',
        orgRole: 'member',
        password: DEMO_PASSWORD,
      },
    ],
    settings: { 'u-an': defaultSettings() },
    calendars: [
      calendar('cal-work', 'Công việc', '#2563eb', 'u-an', 'manage'),
      calendar('cal-home', 'Gia đình', '#c2410c', 'u-an', 'manage'),
      calendar('cal-me', 'Cá nhân', '#0f766e', 'u-an', 'manage'),
      calendar('cal-team', 'Nhóm Sản phẩm', '#7c3aed', 'u-binh', 'edit'),
      calendar('cal-sen', 'Phòng Sen', '#8a5a00', 'u-binh', 'busy'),
      calendar('cal-truc', 'Phòng Trúc', '#5a3d8a', 'u-binh', 'busy'),
    ],
    acl: {
      'cal-home': [
        { principalType: 'user', principalId: 'u-chi', role: 'details' },
      ],
    },
    groups: [
      { id: 'g-product', name: 'Nhóm Sản phẩm', memberIds: ['u-an', 'u-binh'] },
    ],
    adjustments: [],
    seq: 100,
    replies: {},
    ...m3Seed(),
    tasks: [],
    notices: [],
    events: [
      event('cal-work', 'Họp giao ban', timed(0, 9, 10), {
        location: 'Phòng Sen, tầng 3',
        repeat: { rrule: 'FREQ=WEEKLY;BYDAY=MO,WE,FR' },
      }),
      event('cal-work', 'Duyệt thiết kế trang chủ', timed(1, 10, 11.5)),
      event('cal-team', 'Lập kế hoạch quý', timed(1, 14, 16), {
        location: 'Phòng Trúc',
      }),
      event('cal-work', 'Gọi khách hàng Nhật', timed(2, 14, 15)),
      event('cal-me', 'Ăn trưa với Chi', timed(3, 12, 13), {
        location: 'Phở Thìn',
      }),
      event('cal-work', 'Thời gian tập trung', timed(4, 14, 17), {
        kind: 'focus',
      }),
      event('cal-team', 'Demo sprint', timed(4, 10, 11)),
      event('cal-me', 'Chạy bộ Hồ Tây', timed(5, 6, 7), {
        repeat: { rrule: 'FREQ=WEEKLY' },
      }),
      event('cal-home', 'Về quê Nam Định', allDay(5, 2)),
      event('cal-team', 'Hội thảo UX', allDay(8, 3)),
      event(
        'cal-home',
        'Cúng rằm',
        { startDate: ram, endDate: addDays(ram, 1), timezone: TZ },
        {
          repeat: { frequency: 'monthly', day: 15, leapMonth: 'both' },
        },
      ),
      event('cal-home', 'Giỗ ông nội', gioWhen, {
        repeat: {
          frequency: 'yearly',
          day: lunar.lunarDay,
          month: lunar.lunarMonth,
          leapMonth: 'regular',
        },
        reminders: [{ channel: 'inApp', minutesBefore: 1440 }],
      }),
    ],
  };
}
