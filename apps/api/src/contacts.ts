import { error, type DB, type S } from './store.js';
const fields = 'id,name,email';
export async function contacts(
  db: DB,
  user: string,
  method: string,
  id: string | undefined,
  input: S['ContactInput'],
  search = '',
) {
  if (method === 'GET')
    return (
      await db.query(
        `SELECT ${fields} FROM contact WHERE owner_id=$1 AND (strpos(lower(name),lower($2))>0 OR strpos(email,lower($2))>0) ORDER BY name,email`,
        [user, search.trim()],
      )
    ).rows;
  if (method === 'DELETE') {
    const { rowCount } = await db.query(
      'DELETE FROM contact WHERE id=$1 AND owner_id=$2',
      [id, user],
    );
    if (!rowCount) error(404, 'Contact unavailable');
    return;
  }
  const name = input.name.trim(),
    email = input.email.trim().toLowerCase();
  if (!name || !/^[^\s@]+@[^\s@]+$/.test(email))
    error(422, 'Name and email required');
  const { rows } = id
    ? await db.query(
        `UPDATE contact SET name=$3,email=$4 WHERE id=$1 AND owner_id=$2 RETURNING ${fields}`,
        [id, user, name, email],
      )
    : await db.query(
        `INSERT INTO contact(owner_id,name,email) VALUES($1,$2,$3) RETURNING ${fields}`,
        [user, name, email],
      );
  if (!rows.length) error(404, 'Contact unavailable');
  return rows[0];
}
