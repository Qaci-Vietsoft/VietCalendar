import { useState } from 'react';
import { WEEKDAYS_LONG, t } from '../i18n';
import type { MessageKey } from '../i18n';
import { normalizeTime } from '../lib/date';
import type { WorkingWindow } from '../lib/types';

export type Row = WorkingWindow & { id: number };

const sorted = <T extends WorkingWindow>(list: T[]) =>
  [...list].sort(
    (a, b) => a.weekday - b.weekday || a.start.localeCompare(b.start),
  );

export const useRows = (value: WorkingWindow[]) =>
  useState<Row[]>(() => sorted(value).map((w, id) => ({ ...w, id })));

/** Sorted windows, or the message explaining why the rows are not usable. */
export function parseRows(rows: Row[]): WorkingWindow[] | MessageKey {
  const windows: WorkingWindow[] = [];
  for (const row of rows) {
    const start = normalizeTime(row.start);
    const end = normalizeTime(row.end);
    if (!start || !end || end <= start) return 'work.invalid';
    windows.push({ weekday: row.weekday, start, end });
  }
  const ordered = sorted(windows);
  const overlap = ordered.some((w, i) => {
    const previous = ordered[i - 1];
    return previous?.weekday === w.weekday && w.start < previous.end;
  });
  return overlap ? 'work.overlap' : ordered;
}

/** Monday to Sunday, each with any number of from/to windows. */
export function WindowRows(props: {
  rows: Row[];
  onChange: (rows: Row[]) => void;
}) {
  const { rows, onChange } = props;
  const edit = (id: number, patch: Partial<WorkingWindow>) =>
    onChange(rows.map((r) => (r.id === id ? { ...r, ...patch } : r)));
  return (
    <>
      {WEEKDAYS_LONG.map((day, index) => {
        const weekday = index + 1;
        const list = rows.filter((r) => r.weekday === weekday);
        return (
          <div className="work-day" key={day}>
            <strong>{day}</strong>
            <div>
              {list.length === 0 && (
                <span className="muted">{t('work.off')}</span>
              )}
              {list.map((r) => (
                <div className="work-window" key={r.id}>
                  {(['start', 'end'] as const).map((key) => (
                    <input
                      key={key}
                      inputMode="numeric"
                      placeholder="hh:mm"
                      aria-label={t(`work.${key}`, { day })}
                      aria-invalid={!normalizeTime(r[key])}
                      value={r[key]}
                      onChange={(e) => edit(r.id, { [key]: e.target.value })}
                    />
                  ))}
                  <button
                    type="button"
                    className="icon-btn"
                    aria-label={t('work.remove', { day })}
                    onClick={() => onChange(rows.filter((x) => x.id !== r.id))}
                  >
                    ✕
                  </button>
                </div>
              ))}
            </div>
            <button
              type="button"
              className="icon-btn"
              aria-label={t('work.add', { day })}
              onClick={() =>
                onChange([
                  ...rows,
                  {
                    id: Math.max(-1, ...rows.map((r) => r.id)) + 1,
                    weekday,
                    ...(list.length
                      ? { start: '18:00', end: '19:00' }
                      : { start: '08:00', end: '17:00' }),
                  },
                ])
              }
            >
              +
            </button>
          </div>
        );
      })}
    </>
  );
}
