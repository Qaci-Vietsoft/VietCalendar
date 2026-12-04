import { error, type DB, type S } from './store.js';
const fields = `id,title,done,to_char(due AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') AS due,to_char(reminder AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') AS reminder`;
const strip = (t: Record<string, unknown>) => {
  for (const k of ['due', 'reminder']) if (t[k] == null) delete t[k];
  return t;
};
export async function tasks(
  db: DB,
  user: string,
  method: string,
  id: string | undefined,
  input: S['TaskInput'],
) {
  if (method === 'GET')
    return (
      await db.query(
        `SELECT ${fields} FROM task WHERE owner_id=$1 ORDER BY done,task.due NULLS LAST,created_at,id`,
        [user],
      )
    ).rows.map(strip);
  if (method === 'DELETE') {
    const { rowCount } = await db.query(
      'DELETE FROM task WHERE id=$1 AND owner_id=$2',
      [id, user],
    );
    if (!rowCount) error(404, 'Task unavailable');
    return;
  }
  const title = input.title.trim();
  if (!title) error(422, 'Title required');
  for (const v of [input.due, input.reminder])
    if (v !== undefined && Number.isNaN(Date.parse(v)))
      error(422, 'Invalid date-time');
  const args = [
    user,
    title,
    input.done,
    input.due ?? null,
    input.reminder ?? null,
  ];
  const { rows } = id
    ? await db.query(
        `UPDATE task SET title=$2,done=$3,due=$4,reminder=$5 WHERE owner_id=$1 AND id=$6 RETURNING ${fields}`,
        [...args, id],
      )
    : await db.query(
        `INSERT INTO task(owner_id,title,done,due,reminder) VALUES($1,$2,$3,$4,$5) RETURNING ${fields}`,
        args,
      );
  if (!rows.length) error(404, 'Task unavailable');
  return strip(rows[0]);
}
export async function notifications(
  db: DB,
  user: string,
  method: string,
  id?: string,
) {
  if (method === 'GET')
    return (
      await db.query(
        `SELECT id,message,to_char(created_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') AS "createdAt",read,event_id AS "eventId"
         FROM notification WHERE user_id=$1 ORDER BY created_at DESC,id LIMIT 200`,
        [user],
      )
    ).rows.map((n) => {
      if (n.eventId == null) delete n.eventId;
      return n;
    });
  const { rowCount } = await db.query(
    'UPDATE notification SET read=true WHERE id=$1 AND user_id=$2',
    [id, user],
  );
  if (!rowCount) error(404, 'Notification unavailable');
}
