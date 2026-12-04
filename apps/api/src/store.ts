import type { PoolClient } from 'pg';
import type { components } from '@vietcalendar/shared';
export type S = components['schemas'];
export type DB = PoolClient;
export function error(statusCode: number, message: string): never {
  throw Object.assign(new Error(message), { statusCode });
}
export async function calendars(db: DB, user: string) {
  return (
    await db.query<S['Calendar'] & { primary: boolean }>(
      `SELECT c.id,name,color,owner_id AS "ownerId",org_default AS "orgDefault",is_primary AS primary,
 CASE WHEN owner_id=$1 THEN 'manage'::permission ELSE greatest(org_default,(SELECT max(role) FROM calendar_grant g WHERE g.calendar_id=c.id AND ((principal_type='user' AND principal_id=$1) OR (principal_type='group' AND principal_id IN (SELECT group_id FROM group_member WHERE user_id=$1))))) END AS "effectiveRole"
 FROM calendar c ORDER BY name,id`,
      [user],
    )
  ).rows;
}
export async function access(
  db: DB,
  user: string,
  id: string,
  role: S['Calendar']['effectiveRole'],
) {
  const c = (await calendars(db, user)).find((c) => c.id === id);
  if (!c || c.effectiveRole === 'none') error(404, 'Calendar unavailable');
  const ranks = ['none', 'busy', 'details', 'edit', 'manage'];
  if (ranks.indexOf(c.effectiveRole) < ranks.indexOf(role))
    error(403, 'Insufficient calendar access');
  return c;
}
