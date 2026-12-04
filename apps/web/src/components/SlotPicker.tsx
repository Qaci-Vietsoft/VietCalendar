import { useEffect, useState } from 'react';
import type { Api, ApiError } from '../api/client';
import { WEEKDAYS, t } from '../i18n';
import {
  addDays,
  formatDate,
  formatTime,
  instantAt,
  isoInZone,
  parts,
  weekday,
  zoned,
} from '../lib/date';
import type { Range } from '../lib/types';

const SPAN = 14;

/** Open times of a public schedule, two weeks at a time. */
export function SlotPicker(props: {
  api: Api;
  slug: string;
  timeZone: string;
  selected?: string;
  /** Changing it reloads, e.g. after a refused booking. */
  version: number;
  onPick: (start: string | undefined) => void;
}) {
  const { api, slug, timeZone } = props;
  const [page, setPage] = useState(0);
  const [slots, setSlots] = useState<Range[] | null>(null);
  const [day, setDay] = useState('');
  const [error, setError] = useState('');
  const from = addDays(zoned(Date.now(), timeZone).date, page * SPAN);

  useEffect(() => {
    let stale = false;
    const at = (d: string) => isoInZone(instantAt(d, 0, timeZone), timeZone);
    setSlots(null);
    setError('');
    api.publicSlots(slug, at(from), at(addDays(from, SPAN))).then(
      (list) => !stale && setSlots(list),
      (e: ApiError) => !stale && setError(e.message),
    );
    return () => {
      stale = true;
    };
  }, [api, slug, from, timeZone, props.version]);

  const days = new Map<string, string[]>();
  for (const slot of slots ?? []) {
    const { date } = zoned(slot.start!, timeZone);
    days.set(date, [...(days.get(date) ?? []), slot.start!]);
  }
  const shown = days.has(day) ? day : (days.keys().next().value ?? '');
  const turn = (step: number) => {
    setPage(page + step);
    props.onPick(undefined);
  };

  return (
    <div className="slot-picker">
      <div className="day-switch">
        <button
          type="button"
          className="ghost small"
          disabled={page === 0}
          onClick={() => turn(-1)}
        >
          ‹ {t('public.earlier')}
        </button>
        <button type="button" className="ghost small" onClick={() => turn(1)}>
          {t('public.later')} ›
        </button>
      </div>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {!slots && !error && <p className="muted">{t('state.loading')}</p>}
      {slots?.length === 0 && <p className="muted">{t('public.none')}</p>}
      {shown && (
        <>
          <div
            className="slot-days"
            role="radiogroup"
            aria-label={t('public.pickDay')}
          >
            {[...days.keys()].map((d) => (
              <button
                type="button"
                role="radio"
                key={d}
                aria-checked={d === shown}
                aria-label={formatDate(d)}
                onClick={() => {
                  setDay(d);
                  props.onPick(undefined);
                }}
              >
                <small>{WEEKDAYS[weekday(d) - 1]}</small>
                <strong>
                  {parts(d).d}/{parts(d).m}
                </strong>
              </button>
            ))}
          </div>
          <div
            className="slot-times"
            role="radiogroup"
            aria-label={t('public.pickTime')}
          >
            {days.get(shown)!.map((start) => (
              <button
                type="button"
                role="radio"
                key={start}
                aria-checked={start === props.selected}
                onClick={() => props.onPick(start)}
              >
                {formatTime(zoned(start, timeZone).minutes)}
              </button>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
