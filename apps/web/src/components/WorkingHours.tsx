import { useState } from 'react';
import { WEEKDAYS_LONG, t } from '../i18n';
import { normalizeTime } from '../lib/date';
import type { WorkingWindow } from '../lib/types';

const sorted = (list: WorkingWindow[]) =>
  [...list].sort(
    (a, b) => a.weekday - b.weekday || a.start.localeCompare(b.start),
  );

/** Weekly work windows. Saved as one set once every row is valid. */
export function WorkingHours(props: {
  value: WorkingWindow[];
  onSave: (windows: WorkingWindow[]) => void;
}) {
  const [rows, setRows] = useState(() =>
    sorted(props.value).map((w, id) => ({ ...w, id })),
  );
  const [error, setError] = useState('');
  const [saved, setSaved] = useState(false);
  const change = (next: typeof rows) => {
    setRows(next);
    setSaved(false);
    setError('');
  };
  const edit = (id: number, patch: Partial<WorkingWindow>) =>
    change(rows.map((r) => (r.id === id ? { ...r, ...patch } : r)));

  function save() {
    const windows: WorkingWindow[] = [];
    for (const row of rows) {
      const start = normalizeTime(row.start);
      const end = normalizeTime(row.end);
      if (!start || !end || end <= start) return setError(t('work.invalid'));
      windows.push({ weekday: row.weekday, start, end });
    }
    const ordered = sorted(windows);
    if (
      ordered.some((w, i) => {
        const previous = ordered[i - 1];
        return previous?.weekday === w.weekday && w.start < previous.end;
      })
    )
      return setError(t('work.overlap'));
    props.onSave(ordered);
    setSaved(true);
  }

  return (
    <fieldset className="field work">
      <legend>{t('work.title')}</legend>
      <p className="muted">{t('work.hint')}</p>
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
                    onClick={() => change(rows.filter((x) => x.id !== r.id))}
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
                change([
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
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {saved && (
        <p className="notice" role="status">
          {t('work.saved')}
        </p>
      )}
      <button type="button" className="ghost" onClick={save}>
        {t('work.save')}
      </button>
    </fieldset>
  );
}
