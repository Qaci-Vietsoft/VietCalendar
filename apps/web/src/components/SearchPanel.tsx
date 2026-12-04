import { useEffect, useState } from 'react';
import type { ReactNode } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import {
  addDays,
  addMonths,
  formatDate,
  formatTime,
  instantAt,
  isoInZone,
  zoned,
} from '../lib/date';
import { fold } from '../lib/format';
import { isAllDay } from '../lib/types';
import type { Calendar, Occurrence } from '../lib/types';
import { Modal } from './ui';

const SCOPES = ['view', 'near', 'year'] as const;
type Scope = (typeof SCOPES)[number];

/** Marks the typed text, with or without diacritics. */
function highlight(text: string, query: string): ReactNode {
  const needle = fold(query);
  // Folding keeps one character per Vietnamese letter, so offsets line up.
  const plain = fold(text.normalize('NFC'));
  const at = needle ? plain.indexOf(needle) : -1;
  if (at < 0 || plain.length !== text.normalize('NFC').length) return text;
  const shown = text.normalize('NFC');
  return (
    <>
      {shown.slice(0, at)}
      <mark>{shown.slice(at, at + needle.length)}</mark>
      {shown.slice(at + needle.length)}
    </>
  );
}

export function SearchPanel(props: {
  api: Api;
  calendars: Calendar[];
  /** Visible calendars. */
  ids: string[];
  /** The range on screen, and its anchor date. */
  from: string;
  to: string;
  date: string;
  timeZone: string;
  onPick: (occurrence: Occurrence) => void;
  onClose: () => void;
}) {
  const { api, timeZone } = props;
  const [query, setQuery] = useState('');
  const [scope, setScope] = useState<Scope>('view');
  const [results, setResults] = useState<Occurrence[] | null>(null);
  const [error, setError] = useState('');
  const [from, to] =
    scope === 'view'
      ? [props.from, props.to]
      : scope === 'near'
        ? [addMonths(props.date, -3), addMonths(props.date, 3)]
        : [addDays(props.date, -30), addDays(props.date, 335)];
  const ids = props.ids.join(',');

  useEffect(() => {
    const text = query.trim();
    setError('');
    if (!text || !ids) return setResults(null);
    let stale = false;
    const at = (d: string) => isoInZone(instantAt(d, 0, timeZone), timeZone);
    const timer = setTimeout(() => {
      api.search(at(from), at(to), ids.split(','), text).then(
        (list) => !stale && setResults(list),
        (e: ApiError) => !stale && setError(e.message),
      );
    }, 250);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [api, query, from, to, ids, timeZone]);

  const dateOf = (o: Occurrence) =>
    isAllDay(o.when) ? o.when.startDate : zoned(o.when.start, timeZone).date;
  const timeOf = (o: Occurrence) => {
    if (isAllDay(o.when)) return t('event.allDay');
    return `${formatTime(zoned(o.when.start, timeZone).minutes)}–${formatTime(zoned(o.when.end, timeZone).minutes)}`;
  };

  return (
    <Modal title={t('search.title')} onClose={props.onClose} className="panel">
      <input
        type="search"
        data-autofocus
        aria-label={t('search.title')}
        placeholder={t('search.placeholder')}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
      />
      <div
        className="segmented"
        role="radiogroup"
        aria-label={t('search.range')}
      >
        {SCOPES.map((s) => (
          <button
            type="button"
            role="radio"
            key={s}
            aria-checked={scope === s}
            onClick={() => setScope(s)}
          >
            {t(`search.${s}`)}
          </button>
        ))}
      </div>
      <p className="muted">
        {formatDate(from)} – {formatDate(addDays(to, -1))}
      </p>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {results && (
        <p className="muted" role="status">
          {results.length
            ? t('search.count', { count: results.length })
            : t('search.none')}
        </p>
      )}
      <ul className="rows">
        {results?.slice(0, 200).map((o) => (
          <li
            key={`${o.eventId}|${o.instanceKey}`}
            style={
              {
                '--c': props.calendars.find((c) => c.id === o.calendarId)
                  ?.color,
              } as React.CSSProperties
            }
            className="colored"
          >
            <button
              type="button"
              className="row-main"
              onClick={() => props.onPick(o)}
            >
              <strong>
                {highlight(o.title || t('event.untitled'), query.trim())}
              </strong>
              <small>
                {formatDate(dateOf(o))} · {timeOf(o)}
              </small>
            </button>
          </li>
        ))}
      </ul>
    </Modal>
  );
}
