import { bounds, workingWindows } from '@vietcalendar/shared/time';
import { almanacDay } from '@vietcalendar/shared/lunar';
import { expand } from './events.js';
import { access, error, type DB, type S } from './store.js';
const range = (a: number, b: number) => ({
  start: new Date(a).toISOString(),
  end: new Date(b).toISOString(),
});
export function merge(intervals: number[][]) {
  const merged: number[][] = [];
  for (const [a, b] of intervals.sort((x, y) => x[0] - y[0])) {
    const prev = merged.at(-1);
    if (prev && prev[1] >= a) prev[1] = Math.max(prev[1], b);
    else merged.push([a, b]);
  }
  return merged;
}
export async function dayType(db: DB) {
  const adjustments = new Map<string, 'dayOff' | 'workingDay'>(
    (await db.query('SELECT date,kind FROM day_adjustment')).rows.map((r) => [
      r.date,
      r.kind,
    ]),
  );
  return (date: string) =>
    adjustments.get(date) ??
    (almanacDay(date).labels.length ? ('dayOff' as const) : undefined);
}
/** Merged busy intervals of a person: owned busy events and accepted invitations. */
export async function busyOf(
  db: DB,
  id: string,
  email: string,
  start: number,
  end: number,
  skipEvent?: string,
) {
  const rows = (
    await db.query(
      "SELECT e.* FROM event e JOIN calendar c ON c.id=e.calendar_id WHERE (c.owner_id=$1 OR EXISTS(SELECT FROM attendee WHERE event_id=e.id AND email=$2 AND answer='yes')) AND e.id IS DISTINCT FROM $3",
      [id, email, skipEvent ?? null],
    )
  ).rows;
  const intervals: number[][] = [];
  for (const row of rows)
    await expand(
      db,
      { id: row.id, body: row.body, stop_key: row.stop_key },
      end,
      (e) => {
        const [a, b] = bounds(e.when);
        if ((e.busy || e.kind === 'outOfOffice') && a < end && b > start)
          intervals.push([Math.max(a, start), Math.min(b, end)]);
      },
    );
  return merge(intervals);
}
export async function reserved(
  db: DB,
  resource: string,
  start: number,
  end: number,
) {
  const { rows } = await db.query<{ a: Date; b: Date }>(
    'SELECT greatest(lower(during),$2) AS a,least(upper(during),$3) AS b FROM reservation WHERE resource_id=$1 AND during && tstzrange($2,$3) ORDER BY 1',
    [resource, new Date(start), new Date(end)],
  );
  return merge(rows.map((r) => [r.a.getTime(), r.b.getTime()]));
}
export async function availability(
  db: DB,
  user: string,
  org: string,
  input: S['AvailabilityInput'],
  suggest: boolean,
) {
  const start = Date.parse(input.range.start),
    end = Date.parse(input.range.end);
  if (
    !(end > start) ||
    end - start > 366 * 86400000 ||
    !(input.userIds.length + input.resourceIds.length)
  )
    error(422, 'Invalid availability request');
  const kind = await dayType(db);
  const subjects: { id: string; merged: number[][]; windows?: number[][] }[] =
    [];
  for (const id of new Set(input.userIds)) {
    const person = (
      await db.query(
        'SELECT c.id,u.email,u.settings FROM calendar c JOIN app_user u ON u.id=c.owner_id WHERE u.org_id=$1 AND u.id=$2 AND c.is_primary',
        [org, id],
      )
    ).rows[0];
    if (!person) error(404, 'Person unavailable');
    await access(db, user, person.id, 'busy');
    subjects.push({
      id,
      merged: await busyOf(db, id, person.email, start, end),
      windows: suggest
        ? workingWindows(person.settings, start, end, kind)
        : undefined,
    });
  }
  for (const id of new Set(input.resourceIds)) {
    const resource = (
      await db.query('SELECT id FROM resource WHERE org_id=$1 AND id=$2', [
        org,
        id,
      ])
    ).rows[0];
    if (!resource) error(404, 'Resource unavailable');
    subjects.push({ id, merged: await reserved(db, id, start, end) });
  }
  if (!suggest)
    return subjects.map((s) => ({
      subjectId: s.id,
      intervals: s.merged.map(([a, b]) => range(a, b)),
    }));
  const grid = 15 * 60000,
    duration = input.durationMinutes * 60000,
    slots = [];
  for (let t = Math.ceil(start / grid) * grid; t + duration <= end; t += grid) {
    if (
      subjects.every(
        (s) =>
          (!s.windows ||
            s.windows.some(([a, b]) => a <= t && t + duration <= b)) &&
          !s.merged.some(([a, b]) => a < t + duration && b > t),
      )
    )
      slots.push(range(t, t + duration));
  }
  return slots;
}
