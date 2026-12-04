import { useEffect, useState } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import type { Range, Resource } from '../lib/types';
import { ResourceFilter, describeResource } from './Resources';

const overlaps = (a: number, b: number, range: Range) =>
  Date.parse(range.start!) < b && Date.parse(range.end!) > a;

/** Rooms and equipment for an event, marked free or taken for its time. */
export function RoomPicker(props: {
  api: Api;
  resources: Resource[];
  value: string[];
  onChange: (ids: string[]) => void;
  /** Absent while the form's time is incomplete. */
  time?: { start: string; end: string };
  /** What the saved event already holds, which is not a conflict. */
  held?: { ids: string[]; start: string; end: string };
  repeating: boolean;
  disabled?: boolean;
}) {
  const { api, resources, value, time, held } = props;
  const [open, setOpen] = useState(false);
  const [taken, setTaken] = useState(new Set<string>());
  const [error, setError] = useState('');
  const ids = resources.map((r) => r.id).join(',');
  const wanted = !props.disabled && (open || value.length > 0);

  useEffect(() => {
    setTaken(new Set());
    setError('');
    if (!wanted || !time || !ids) return;
    let stale = false;
    const from = Date.parse(time.start);
    const to = Date.parse(time.end);
    api
      .availability({
        userIds: [],
        resourceIds: ids.split(','),
        range: time,
        durationMinutes: 1,
      })
      .then(
        (list) => {
          if (stale) return;
          setTaken(
            new Set(
              list
                .filter((busy) => {
                  // Cut the event's own reservation out of the busy time.
                  const own = held?.ids.includes(busy.subjectId!);
                  const a = own ? Date.parse(held!.start) : 0;
                  const b = own ? Date.parse(held!.end) : 0;
                  return busy.intervals!.some((i) =>
                    own
                      ? (from < a && overlaps(from, Math.min(to, a), i)) ||
                        (to > b && overlaps(Math.max(from, b), to, i))
                      : overlaps(from, to, i),
                  );
                })
                .map((busy) => busy.subjectId!),
            ),
          );
        },
        (e: ApiError) => !stale && setError(e.message),
      );
    return () => {
      stale = true;
    };
  }, [api, ids, wanted, time?.start, time?.end]);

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
            names: conflicts.map((r) => r.name).join(', '),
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
                  {time && (
                    <em className={taken.has(r.id) ? 'taken' : ''}>
                      {t(taken.has(r.id) ? 'resource.busy' : 'resource.free')}
                    </em>
                  )}
                </label>
              ))}
              {props.repeating && (
                <p className="muted">{t('resource.repeatNote')}</p>
              )}
            </>
          )}
        </ResourceFilter>
      )}
    </div>
  );
}
