import { useEffect, useState } from 'react';
import type { Api } from '../api/client';
import { accessTo, subtract } from '../lib/people';
import type { Followed, PersonAccess, Span } from '../lib/people';
import { load, save } from '../lib/prefs';
import { isAllDay } from '../lib/types';
import type { Calendar, Occurrence, When } from '../lib/types';

export interface Overlay {
  person: Followed;
  access: PersonAccess;
  events: Occurrence[];
  busy: Span[];
}

/** The colleagues laid over the grid, remembered on this device. */
export function useFollowed(userId: string) {
  const key = `vietcalendar-people-${userId}`;
  const [list, setList] = useState(() => load<Followed[]>(key, []));
  return [
    list,
    (next: Followed[]) => {
      setList(next);
      save(key, next);
    },
  ] as const;
}

const span = (when: When): Span | null =>
  isAllDay(when) ? null : [Date.parse(when.start), Date.parse(when.end)];

export function useOverlays(props: {
  api: Api;
  followed: Followed[];
  calendars: Calendar[];
  rooms: Set<string>;
  /** RFC 3339 bounds of the visible range, or null to fetch nothing. */
  range: [string, string] | null;
  /** Month and agenda draw shared events only. */
  withBusy: boolean;
  version: number;
}) {
  const { api, followed, calendars, rooms, range, withBusy } = props;
  const [overlays, setOverlays] = useState<Overlay[]>([]);
  const plan = followed
    .filter((p) => p.shown)
    .map((person) => ({ person, ...accessTo(person, calendars, rooms) }));
  const key = JSON.stringify([plan, range, withBusy, props.version]);
  useEffect(() => {
    if (!range || !plan.length) return setOverlays([]);
    let stale = false;
    const [start, end] = range;
    void Promise.all(
      plan.map(async ({ person, access, detailed }): Promise<Overlay> => {
        const none = { person, access, events: [], busy: [] };
        if (access === 'none') return none;
        try {
          const events = detailed.length
            ? await api.occurrences(start, end, detailed)
            : [];
          if (!withBusy) return { ...none, events };
          // One call each: one person without access fails a whole request.
          const answer = await api.availability({
            userIds: [person.id],
            resourceIds: [],
            durationMinutes: 30,
            range: { start, end },
          });
          const busy = answer.flatMap((b) =>
            b.intervals.map(
              (i) => [Date.parse(i.start!), Date.parse(i.end!)] as Span,
            ),
          );
          const known = events
            .map((o) => span(o.when))
            .filter((x): x is Span => !!x);
          return {
            ...none,
            events,
            busy: subtract(busy, known),
          };
        } catch {
          return { ...none, access: 'none' };
        }
      }),
    ).then((next) => !stale && setOverlays(next));
    return () => {
      stale = true;
    };
  }, [api, key]);
  // Hiding or removing a person must not wait for the next answer.
  return overlays.filter((o) => plan.some((p) => p.person.id === o.person.id));
}
