import { useEffect, useState } from 'react';
import type { Api } from '../api/client';
import { t } from '../i18n';
import { formatDate, zoned } from '../lib/date';
import { expandSeries, subtract } from '../lib/series';
import type { EventInput, Resource, When } from '../lib/types';
import { ResourceFilter, describeResource } from './Resources';

const YEAR = 366 * 86_400_000;

/** The API answers at most 366 days at a time. */
function chunks(from: number, to: number) {
  const list: [string, string][] = [];
  for (let a = from; a < to; a += YEAR)
    list.push([
      new Date(a).toISOString(),
      new Date(Math.min(to, a + YEAR)).toISOString(),
    ]);
  return list;
}

interface Taken {
  /** How many occurrences collide, and where the first one starts. */
  count: number;
  first: number;
}

/** Rooms and equipment for an event, checked against every occurrence. */
export function RoomPicker(props: {
  api: Api;
  resources: Resource[];
  value: string[];
  onChange: (ids: string[]) => void;
  /** Absent while the form's time is incomplete. */
  when?: When;
  repeat?: EventInput['repeat'];
  /** The saved event, whose own reservations are not conflicts. */
  held?: { eventId: string; calendarId: string; ids: string[] };
  disabled?: boolean;
}) {
  const { api, resources, value, when, repeat, held } = props;
  const [open, setOpen] = useState(false);
  const [taken, setTaken] = useState(new Map<string, Taken>());
  const [checked, setChecked] = useState({ total: 0, tooLong: false });
  const [error, setError] = useState('');
  const ids = resources.map((r) => r.id).join(',');
  const wanted = !props.disabled && (open || value.length > 0);
  const key = JSON.stringify([when, repeat]);

  useEffect(() => {
    setTaken(new Map());
    setChecked({ total: 0, tooLong: false });
    setError('');
    if (!wanted || !when || !ids) return;
    let stale = false;
    async function check() {
      const { occurrences, tooLong } = await expandSeries(when!, repeat);
      if (!occurrences.length) return;
      const from = occurrences[0]!.start;
      const to = Math.max(...occurrences.map((o) => o.end));
      const ranges = chunks(from, to);
      const busy = (
        await Promise.all(
          ranges.map(([start, end]) =>
            api.availability({
              userIds: [],
              resourceIds: ids.split(','),
              range: { start, end },
              durationMinutes: 1,
            }),
          ),
        )
      ).flat();
      // What this event already reserves, moved exceptions included.
      const own: { start: number; end: number }[] = [];
      if (held?.ids.length) {
        const { bounds } = await import('../lib/recurrence');
        for (const [start, end] of ranges)
          for (const o of await api.occurrences(start, end, [held.calendarId]))
            if (o.eventId === held.eventId) {
              const [a, b] = bounds(o.when);
              own.push({ start: a!, end: b! });
            }
      }
      if (stale) return;
      const result = new Map<string, Taken>();
      for (const id of ids.split(',')) {
        const spans = subtract(
          busy.filter((b) => b.subjectId === id).flatMap((b) => b.intervals!),
          held?.ids.includes(id) ? own : [],
        );
        const hits = occurrences.filter((o) =>
          spans.some((s) => s.start < o.end && s.end > o.start),
        );
        if (hits.length)
          result.set(id, { count: hits.length, first: hits[0]!.start });
      }
      setTaken(result);
      setChecked({ total: occurrences.length, tooLong });
    }
    check().catch((e: Error) => !stale && setError(e.message));
    return () => {
      stale = true;
    };
  }, [api, ids, wanted, key]);

  const detail = (id: string) => {
    const hit = taken.get(id)!;
    return checked.total === 1
      ? ''
      : t('resource.seriesDetail', {
          count: hit.count,
          total: checked.total,
          date: formatDate(zoned(hit.first, when!.timezone).date),
        });
  };
  const selected = resources.filter((r) => value.includes(r.id));
  const conflicts = selected.filter((r) => taken.has(r.id));
  return (
    <div className="field resources">
      <span>{t('resource.title')}</span>
      {selected.length > 0 && (
        <ul className="tags">
          {selected.map((r) => (
            <li key={r.id}>
              {r.name}
              {!props.disabled && (
                <button
                  type="button"
                  aria-label={t('guest.remove', { name: r.name })}
                  onClick={() =>
                    props.onChange(value.filter((x) => x !== r.id))
                  }
                >
                  ✕
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
      {conflicts.length > 0 && (
        <p className="error" role="alert">
          {t('resource.conflict', {
            names: conflicts.map((r) => `${r.name}${detail(r.id)}`).join(', '),
          })}
        </p>
      )}
      {!props.disabled && (
        <button
          type="button"
          className="ghost small start"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          {t(open ? 'resource.hide' : 'resource.add')}
        </button>
      )}
      {error && <p className="error">{error}</p>}
      {checked.tooLong && value.length > 0 && (
        <p className="error" role="alert">
          {t('resource.tooLong')}
        </p>
      )}
      {checked.total > 1 && !checked.tooLong && wanted && (
        <p className="muted">
          {t('resource.seriesChecked', { total: checked.total })}
        </p>
      )}
      {open && !props.disabled && (
        <ResourceFilter resources={resources}>
          {(matching) => (
            <>
              {matching.map((r) => (
                <label className="resource" key={r.id}>
                  <input
                    type="checkbox"
                    aria-label={r.name}
                    checked={value.includes(r.id)}
                    onChange={(e) =>
                      props.onChange(
                        e.target.checked
                          ? [...value, r.id]
                          : value.filter((x) => x !== r.id),
                      )
                    }
                  />
                  <span>
                    {r.name}
                    <small>{describeResource(r)}</small>
                  </span>
                  {when && (
                    <em className={taken.has(r.id) ? 'taken' : ''}>
                      {t(taken.has(r.id) ? 'resource.busy' : 'resource.free')}
                    </em>
                  )}
                </label>
              ))}
            </>
          )}
        </ResourceFilter>
      )}
    </div>
  );
}
