import { randomBytes } from 'node:crypto';
import { workingWindows } from '@vietcalendar/shared/time';
import { busyOf, dayType } from './availability.js';
import { publicUrl } from './mail.js';
import { access, error, type DB, type S } from './store.js';

const MINUTE = 60000,
  GRID = 15 * MINUTE;
const fields = `s.id,s.title,s.slug,s.calendar_id AS "calendarId",s.timezone,s.windows,s.duration_minutes AS "durationMinutes",s.buffer_before AS "bufferBefore",s.buffer_after AS "bufferAfter",s.max_per_day AS "maxPerDay",s.enabled`;
type Schedule = S['Schedule'] & { ownerId: string; email: string };
const iso = (t: number) => new Date(t).toISOString();
function localDate(t: number, timeZone: string) {
  return new Intl.DateTimeFormat('en-CA', {
    timeZone,
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
  }).format(new Date(t));
}
function validate(s: S['ScheduleInput']) {
  new Intl.DateTimeFormat('en', { timeZone: s.timezone });
  const time = /^([01]\d|2[0-3]):[0-5]\d$/;
  if (
    !s.title.trim() ||
    !/^[a-z0-9][a-z0-9-]{0,62}$/.test(s.slug) ||
    !s.windows.length ||
    s.windows.some(
      (w) => !time.test(w.start) || !time.test(w.end) || w.end <= w.start,
    ) ||
    !(s.durationMinutes >= 5 && s.durationMinutes <= 1440) ||
    !(s.bufferBefore >= 0 && s.bufferBefore <= 1440) ||
    !(s.bufferAfter >= 0 && s.bufferAfter <= 1440) ||
    !(s.maxPerDay >= 1)
  )
    error(422, 'Invalid schedule');
}
export async function schedules(
  db: DB,
  user: string,
  method: string,
  id: string | undefined,
  input: S['ScheduleInput'],
) {
  if (method === 'GET')
    return (
      await db.query(
        `SELECT ${fields} FROM schedule s WHERE owner_id=$1 ORDER BY title,id`,
        [user],
      )
    ).rows;
  if (method === 'DELETE') {
    const { rowCount } = await db.query(
      'DELETE FROM schedule WHERE id=$1 AND owner_id=$2',
      [id, user],
    );
    if (!rowCount) error(404, 'Schedule unavailable');
    return;
  }
  validate(input);
  await access(db, user, input.calendarId, 'edit');
  const args = [
    input.title.trim(),
    input.slug,
    input.calendarId,
    input.timezone,
    JSON.stringify(input.windows),
    input.durationMinutes,
    input.bufferBefore,
    input.bufferAfter,
    input.maxPerDay,
    input.enabled,
    user,
  ];
  const { rows } = id
    ? await db.query(
        `UPDATE schedule s SET title=$1,slug=$2,calendar_id=$3,timezone=$4,windows=$5,duration_minutes=$6,buffer_before=$7,buffer_after=$8,max_per_day=$9,enabled=$10 WHERE owner_id=$11 AND id=$12 RETURNING ${fields}`,
        [...args, id],
      )
    : await db.query(
        `INSERT INTO schedule AS s(title,slug,calendar_id,timezone,windows,duration_minutes,buffer_before,buffer_after,max_per_day,enabled,owner_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) RETURNING ${fields}`,
        args,
      );
  if (!rows.length) error(404, 'Schedule unavailable');
  return rows[0];
}
async function load(db: DB, condition: string, value: string) {
  const s = (
    await db.query<Schedule>(
      `SELECT ${fields},s.owner_id AS "ownerId",u.email FROM schedule s JOIN app_user u ON u.id=s.owner_id WHERE s.enabled AND ${condition}`,
      [value],
    )
  ).rows[0];
  if (!s) error(404, 'Schedule unavailable');
  return s;
}
/** Bookable starts: schedule windows minus padded host busy time, under the daily cap. */
async function openSlots(
  db: DB,
  s: Schedule,
  from: number,
  end: number,
  skip?: { booking: string; event: string | null },
) {
  const start = Math.max(from, Date.now());
  if (!(end > start)) return [];
  const duration = s.durationMinutes * MINUTE,
    before = s.bufferBefore * MINUTE,
    after = s.bufferAfter * MINUTE;
  const windows = workingWindows(
    { timezone: s.timezone, workingHours: s.windows } as S['Settings'],
    start,
    end,
    await dayType(db),
  );
  const busy = await busyOf(
    db,
    s.ownerId,
    s.email,
    start - after,
    end + before,
    skip?.event ?? undefined,
  );
  const bookings = (
    await db.query<{ a: Date; b: Date; schedule_id: string; day: string }>(
      `SELECT lower(during) AS a,upper(during) AS b,schedule_id,local_date::text AS day FROM booking b JOIN schedule s ON s.id=b.schedule_id
       WHERE s.owner_id=$1 AND b.status='confirmed' AND b.id IS DISTINCT FROM $2`,
      [s.ownerId, skip?.booking ?? null],
    )
  ).rows;
  for (const b of bookings) busy.push([b.a.getTime(), b.b.getTime()]);
  const perDay = new Map<string, number>();
  for (const b of bookings)
    if (b.schedule_id === s.id) perDay.set(b.day, (perDay.get(b.day) ?? 0) + 1);
  const starts = new Set<number>();
  for (const [a, b] of windows)
    for (let t = a; t + duration <= b; t += GRID)
      if (
        t >= start &&
        t + duration <= end &&
        !busy.some(([x, y]) => x < t + duration + after && y > t - before) &&
        (perDay.get(localDate(t, s.timezone)) ?? 0) < s.maxPerDay
      )
        starts.add(t);
  return [...starts]
    .sort((a, b) => a - b)
    .map((t) => ({ start: iso(t), end: iso(t + duration) }));
}
export async function publicSchedule(
  db: DB,
  slug: string,
  query?: { start: string; end: string },
) {
  const s = await load(db, 's.slug=$1', slug);
  if (!query)
    return {
      title: s.title,
      timezone: s.timezone,
      durationMinutes: s.durationMinutes,
    };
  const start = Date.parse(query.start),
    end = Date.parse(query.end);
  if (!(end > start) || end - start > 93 * 86400000)
    error(422, 'Invalid range');
  return openSlots(db, s, start, end);
}
function eventBody(s: Schedule, name: string, email: string, start: number) {
  return {
    calendarId: s.calendarId,
    title: s.title + ' – ' + name,
    when: {
      start: iso(start),
      end: iso(start + s.durationMinutes * MINUTE),
      timezone: s.timezone,
    },
    kind: 'event',
    busy: true,
    guests: [],
    resourceIds: [],
    reminders: [],
    description: name + ' <' + email + '>',
  } satisfies S['EventInput'];
}
async function send(
  db: DB,
  s: Schedule,
  booking: { uid: string; sequence: number; email: string },
  body: S['EventInput'],
  method: 'REQUEST' | 'CANCEL',
  manage?: string,
) {
  await db.query(
    'INSERT INTO invitation_outbox(recipient,payload) VALUES($1,$2)',
    [
      booking.email,
      {
        uid: booking.uid,
        sequence: booking.sequence,
        organizer: s.email,
        body: { ...body, title: s.title, description: undefined },
        method,
        manage,
      },
    ],
  );
}
async function check(
  db: DB,
  s: Schedule,
  start: number,
  skip?: { booking: string; event: string | null },
) {
  if (!Number.isFinite(start)) error(422, 'Invalid start');
  const slots = await openSlots(
    db,
    s,
    start,
    start + s.durationMinutes * MINUTE,
    skip,
  );
  if (!slots.length) error(409, 'Slot unavailable');
}
export async function book(db: DB, slug: string, input: S['BookingInput']) {
  const s = await load(db, 's.slug=$1', slug);
  const name = input.name.trim(),
    email = input.email.trim().toLowerCase();
  if (!name || !/^[^\s@]+@[^\s@]+$/.test(email))
    error(422, 'Name and email required');
  const start = Date.parse(input.start);
  await check(db, s, start);
  const body = eventBody(s, name, email, start);
  const event = (
    await db.query(
      'INSERT INTO event(calendar_id,organizer_id,body) VALUES($1,$2,$3) RETURNING id,uid',
      [s.calendarId, s.ownerId, body],
    )
  ).rows[0];
  const token = randomBytes(32).toString('hex');
  const end = start + s.durationMinutes * MINUTE;
  const booking = (
    await db.query(
      "INSERT INTO booking(schedule_id,event_id,uid,digest,name,email,during,local_date) VALUES($1,$2,$3,digest($4,'sha256'),$5,$6,tstzrange($7,$8,'[)'),$9) RETURNING uid,sequence,email",
      [
        s.id,
        event.id,
        event.uid,
        token,
        name,
        email,
        iso(start),
        iso(end),
        localDate(start, s.timezone),
      ],
    )
  ).rows[0];
  await send(db, s, booking, body, 'REQUEST', token);
  return view(s, body.when, 'confirmed', token);
}
function view(
  s: Schedule,
  when: S['Timed'],
  status: S['Booking']['status'],
  token: string,
) {
  return {
    title: s.title,
    when,
    status,
    manageUrl: publicUrl('/bookings/' + token),
    slug: s.slug,
  };
}
export async function manageBooking(
  db: DB,
  method: string,
  token: string,
  input?: { start: string },
) {
  const booking = (
    await db.query(
      `SELECT id,schedule_id,event_id,uid,sequence,name,email,status,lower(during) AS a,upper(during) AS b
       FROM booking WHERE digest=digest($1,'sha256')${method === 'GET' ? '' : ' FOR UPDATE'}`,
      [token],
    )
  ).rows[0];
  if (!booking) error(404, 'Booking unavailable');
  const s = (
    await db.query<Schedule>(
      `SELECT ${fields},s.owner_id AS "ownerId",u.email FROM schedule s JOIN app_user u ON u.id=s.owner_id WHERE s.id=$1`,
      [booking.schedule_id],
    )
  ).rows[0];
  const current = eventBody(
    s,
    booking.name,
    booking.email,
    booking.a.getTime(),
  );
  if (method === 'GET')
    return view(
      s,
      { ...current.when, end: iso(booking.b.getTime()) },
      booking.status,
      token,
    );
  if (booking.status !== 'confirmed') error(409, 'Booking cancelled');
  booking.sequence += 1;
  if (method === 'DELETE') {
    await db.query(
      "UPDATE booking SET status='cancelled',sequence=$2 WHERE id=$1",
      [booking.id, booking.sequence],
    );
    if (booking.event_id)
      await db.query('DELETE FROM event WHERE id=$1', [booking.event_id]);
    await send(db, s, booking, current, 'CANCEL');
    return;
  }
  if (!s.enabled) error(409, 'Schedule unavailable');
  const start = Date.parse(input!.start);
  // Every check runs before any write, so a refused move keeps the old slot.
  await check(db, s, start, { booking: booking.id, event: booking.event_id });
  const body = eventBody(s, booking.name, booking.email, start);
  await db.query(
    "UPDATE booking SET during=tstzrange($2,$3,'[)'),local_date=$4,sequence=$5 WHERE id=$1",
    [
      booking.id,
      body.when.start,
      body.when.end,
      localDate(start, s.timezone),
      booking.sequence,
    ],
  );
  if (booking.event_id)
    await db.query(
      "UPDATE event SET body=jsonb_set(body,'{when}',$2),sequence=sequence+1 WHERE id=$1",
      [booking.event_id, JSON.stringify(body.when)],
    );
  await send(db, s, booking, body, 'REQUEST', token);
  return view(s, body.when, 'confirmed', token);
}
