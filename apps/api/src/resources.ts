import { bounds, instanceKey, instances } from '@vietcalendar/shared/time';
import { expand } from './events.js';
import { error, type DB, type S } from './store.js';
const YEAR = 366 * 86400000;
export async function listResources(db: DB, org: string) {
  return (
    await db.query(
      `SELECT id,calendar_id AS "calendarId",name,kind,capacity,floor,equipment
       FROM resource WHERE org_id=$1 ORDER BY kind DESC,floor,name,id`,
      [org],
    )
  ).rows;
}
export async function checkResources(db: DB, org: string, ids: string[]) {
  if (new Set(ids).size !== ids.length) error(422, 'Duplicate resource');
  if (!ids.length) return;
  const { rowCount } = await db.query(
    'SELECT 1 FROM resource WHERE org_id=$1 AND id=ANY($2)',
    [org, ids],
  );
  if (rowCount !== ids.length) error(422, 'Unknown resource');
}
/**
 * Replace every reservation of an event series with its current occurrences.
 * The exclusion constraint rejects overlaps, failing the whole transaction so
 * the previous reservations survive.
 */
export async function reserve(db: DB, id: string) {
  await db.query('DELETE FROM reservation WHERE event_id=$1', [id]);
  const row = (
    await db.query<{ id: string; body: S['EventInput']; stop_key: string }>(
      'SELECT id,body,stop_key FROM event WHERE id=$1',
      [id],
    )
  ).rows[0];
  if (!row) return;
  const exceptions = (
    await db.query<{ replacement: S['EventInput'] | null }>(
      'SELECT replacement FROM event_exception WHERE event_id=$1',
      [id],
    )
  ).rows;
  if (
    !row.body.resourceIds.length &&
    !exceptions.some((e) => e.replacement?.resourceIds.length)
  )
    return;
  const [first] = bounds(row.body.when);
  let last = first;
  instances(row.body, Date.parse('9999-12-31'), (when) => {
    if (row.stop_key && instanceKey(when) >= row.stop_key) return false;
    last = bounds(when)[0];
    return last - first <= YEAR;
  });
  if (last - first > YEAR)
    error(422, 'Resource series must end within 366 days');
  const rows: [string, Date, Date][] = [];
  await expand(db, row, first + YEAR + 86400000, (e) => {
    const [a, b] = bounds(e.when);
    for (const resource of e.resourceIds)
      rows.push([resource, new Date(a), new Date(b)]);
  });
  for (const [resource, a, b] of rows)
    await db.query(
      "INSERT INTO reservation VALUES($1,$2,tstzrange($3,$4,'[)'))",
      [resource, id, a, b],
    );
}
