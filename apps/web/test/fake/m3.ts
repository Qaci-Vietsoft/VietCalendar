// TEST FAKE: rooms, contacts and appointment booking for component tests. The
// Playwright suite runs against the real API.
import { addDays, instantAt, isoInZone, zoned } from '../../src/lib/date';
import type {
  Booking,
  BookingInput,
  Contact,
  Resource,
  Schedule,
} from '../../src/lib/types';

export const RESOURCES: Resource[] = [
  {
    id: 'room-sen',
    calendarId: 'cal-sen',
    name: 'Phòng Sen',
    kind: 'room',
    capacity: 8,
    floor: '3',
    equipment: ['tv', 'whiteboard'],
  },
  {
    id: 'room-truc',
    calendarId: 'cal-truc',
    name: 'Phòng Trúc',
    kind: 'room',
    capacity: 4,
    floor: '2',
    equipment: [],
  },
];

export interface M3 {
  contacts: Contact[];
  schedules: Schedule[];
  bookings: Record<string, Booking>;
}

export const m3Seed = (): M3 => ({
  contacts: [
    { id: 'c-1', name: 'Chú Ba', email: 'chuba@example.test' },
    // Also a directory account: listed once.
    { id: 'c-2', name: 'Bình riêng', email: 'binh@vietcalendar.test' },
  ],
  schedules: [
    {
      id: 's-1',
      title: 'Tư vấn',
      slug: 'tu-van',
      calendarId: 'cal-work',
      timezone: 'Asia/Ho_Chi_Minh',
      windows: [{ weekday: 1, start: '09:00', end: '10:00' }],
      durationMinutes: 30,
      bufferBefore: 0,
      bufferAfter: 0,
      maxPerDay: 4,
      enabled: true,
    },
  ],
  bookings: {},
});

const TZ = 'Asia/Ho_Chi_Minh';

/** 09:00 and 09:30 on each of the next three days, unless booked. */
export function slots(db: M3, today: string, start: string, end: string) {
  const taken = new Set(
    Object.values(db.bookings)
      .filter((b) => b.status === 'confirmed')
      .map((b) => Date.parse(b.when.start)),
  );
  return [1, 2, 3]
    .flatMap((n) => [540, 570].map((m) => instantAt(addDays(today, n), m, TZ)))
    .filter(
      (t) => t >= Date.parse(start) && t < Date.parse(end) && !taken.has(t),
    )
    .map((t) => ({
      start: new Date(t).toISOString(),
      end: new Date(t + 30 * 60_000).toISOString(),
    }));
}

export const free = (db: M3, start: string) => {
  const date = zoned(start, TZ).date;
  return slots(
    db,
    addDays(date, -1),
    start,
    new Date(Date.parse(start) + 1).toISOString(),
  ).length;
};

export function booking(
  token: string,
  start: string,
  schedule: Schedule,
): Booking {
  const from = Date.parse(start);
  return {
    title: schedule.title,
    slug: schedule.slug,
    when: {
      start: isoInZone(from, TZ),
      end: isoInZone(from + 30 * 60_000, TZ),
      timezone: TZ,
    },
    status: 'confirmed',
    manageUrl: `http://localhost:3000/bookings/${token}`,
  };
}

export type { BookingInput };
