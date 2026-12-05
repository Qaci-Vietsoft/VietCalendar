import type { Calendar } from './types';

/**
 * The user's primary calendar. `GET /calendars` does not say which one it is,
 * so it is recognised by how the server creates it: the seeded id, then the
 * name given at sign-up, then (renamed) the organisation default of `busy`.
 */
export function primaryCalendar(
  calendars: Calendar[],
  userId: string,
): Calendar | undefined {
  const own = calendars.filter((c) => c.ownerId === userId);
  return (
    own.find((c) => c.id === `${userId}-personal`) ??
    own.find((c) => c.name === 'Lịch cá nhân') ??
    own.find((c) => c.orgDefault === 'busy')
  );
}
