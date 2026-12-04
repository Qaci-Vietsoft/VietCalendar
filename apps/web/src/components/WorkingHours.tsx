import { useState } from 'react';
import { t } from '../i18n';
import type { WorkingWindow } from '../lib/types';
import { WindowRows, parseRows, useRows } from './WindowRows';

/** Weekly work windows. Saved as one set once every row is valid. */
export function WorkingHours(props: {
  value: WorkingWindow[];
  onSave: (windows: WorkingWindow[]) => void;
}) {
  const [rows, setRows] = useRows(props.value);
  const [error, setError] = useState('');
  const [saved, setSaved] = useState(false);

  function save() {
    const windows = parseRows(rows);
    if (typeof windows === 'string') return setError(t(windows));
    props.onSave(windows);
    setSaved(true);
  }

  return (
    <fieldset className="field work">
      <legend>{t('work.title')}</legend>
      <p className="muted">{t('work.hint')}</p>
      <WindowRows
        rows={rows}
        onChange={(next) => {
          setRows(next);
          setSaved(false);
          setError('');
        }}
      />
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
