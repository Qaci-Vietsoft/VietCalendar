import { bounds, workingWindows } from '@vietcalendar/shared/time';
import { almanacDay } from '@vietcalendar/shared/lunar';
import { expand } from './events.js';
import { access, error, type DB, type S } from './store.js';
const range = (a: number, b: number) => ({
  start: new Date(a).toISOString(),
  end: new Date(b).toISOString(),
});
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
    input.resourceIds.length ||
    !input.userIds.length
  )
    error(422, 'Invalid availability request');
  const adjustments = new Map(
    (await db.query('SELECT date,kind FROM day_adjustment')).rows.map((r) => [
      r.date,
      r.kind,
    ]),
  );
  const subjects = [];
  for (const id of new Set(input.userIds)) {
    const person = (
      await db.query(
        'SELECT c.id,u.email,u.settings FROM calendar c JOIN app_user u ON u.id=c.owner_id WHERE u.org_id=$1 AND u.id=$2 AND c.is_primary',
        [org, id],
      )
    ).rows[0];
    if (!person) error(404, 'Person unavailable');
    await access(db, user, person.id, 'busy');
    const rows = (
      await db.query(
        "SELECT e.* FROM event e JOIN calendar c ON c.id=e.calendar_id WHERE c.owner_id=$1 OR EXISTS(SELECT FROM attendee WHERE event_id=e.id AND email=$2 AND answer='yes')",
        [id, person.email],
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
    const merged: number[][] = [];
    for (const [a, b] of intervals.sort((x, y) => x[0] - y[0])) {
      const prev = merged.at(-1);
      if (prev && prev[1] >= a) prev[1] = Math.max(prev[1], b);
      else merged.push([a, b]);
    }
    const windows = suggest
      ? workingWindows(
          person.settings,
          start,
          end,
          (date) =>
            adjustments.get(date) ??
            (almanacDay(date).labels.length ? 'dayOff' : undefined),
        )
      : [];
    subjects.push({ id, merged, windows });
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
          s.windows.some(([a, b]) => a <= t && t + duration <= b) &&
          !s.merged.some(([a, b]) => a < t + duration && b > t),
      )
    )
      slots.push(range(t, t + duration));
  }
  return slots;
}
