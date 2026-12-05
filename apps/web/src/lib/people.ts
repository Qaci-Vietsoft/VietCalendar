import type { Calendar, User } from './types';

export const PEOPLE_LIMIT = 5;
export const PEOPLE_COLORS = [
  '#8e3f8c',
  '#1d6a96',
  '#a8501f',
  '#5d6b1c',
  '#4b55b8',
];

export interface Followed {
  id: string;
  name: string;
  color: string;
  shown: boolean;
}

export type PersonAccess = 'details' | 'busy' | 'none';

/** What the viewer may read of a colleague; room calendars are not theirs. */
export function accessTo(
  person: Pick<User, 'id'>,
  calendars: Calendar[],
  rooms: Set<string>,
) {
  const theirs = calendars.filter(
    (c) => c.ownerId === person.id && !rooms.has(c.id),
  );
  const detailed = theirs
    .filter((c) => c.effectiveRole !== 'busy' && c.effectiveRole !== 'none')
    .map((c) => c.id);
  const access: PersonAccess = detailed.length
    ? 'details'
    : theirs.some((c) => c.effectiveRole === 'busy')
      ? 'busy'
      : 'none';
  return { access, detailed };
}

export function follow(list: Followed[], user: User): Followed[] {
  if (list.length >= PEOPLE_LIMIT || list.some((p) => p.id === user.id))
    return list;
  const color =
    PEOPLE_COLORS.find((c) => list.every((p) => p.color !== c)) ??
    PEOPLE_COLORS[0]!;
  return [...list, { id: user.id, name: user.name, color, shown: true }];
}

export type Span = [number, number];

/** What is left of the busy intervals once the known events are cut out. */
export function subtract(busy: Span[], known: Span[]): Span[] {
  const cuts = [...known].sort((a, b) => a[0] - b[0]);
  const left: Span[] = [];
  for (const [start, end] of busy) {
    let from = start;
    for (const [a, b] of cuts) {
      if (b <= from || a >= end) continue;
      if (a > from) left.push([from, a]);
      from = Math.max(from, b);
    }
    if (from < end) left.push([from, end]);
  }
  return left;
}
