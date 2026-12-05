import { useState } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import { fold } from '../lib/format';
import { icsReason } from '../lib/icsError';
import { canEdit } from '../lib/types';
import type { Calendar } from '../lib/types';
import { Modal } from './ui';

function download(name: string, text: string) {
  const url = URL.createObjectURL(
    new Blob([text], { type: 'text/calendar;charset=utf-8' }),
  );
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}

const fileName = (name: string) =>
  `${
    fold(name)
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '') || 'lich'
  }.ics`;

/** Moves events in and out as iCalendar files. */
export function IcsDialog(props: {
  api: Api;
  calendars: Calendar[];
  onImported: () => void;
  onClose: () => void;
}) {
  const { api } = props;
  const readable = props.calendars.filter((c) => c.effectiveRole !== 'busy');
  const writable = props.calendars.filter(canEdit);
  const [source, setSource] = useState(readable[0]?.id ?? '');
  const [target, setTarget] = useState(writable[0]?.id ?? '');
  const [status, setStatus] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  function run(work: () => Promise<string>) {
    setBusy(true);
    setStatus('');
    setError('');
    work()
      .then(setStatus, (e: ApiError) =>
        setError(
          e.status === 422
            ? t('ics.refused', { reason: icsReason(e.message) })
            : e.message,
        ),
      )
      .finally(() => setBusy(false));
  }

  const picker = (
    label: string,
    value: string,
    list: Calendar[],
    onChange: (id: string) => void,
  ) => (
    <label className="field">
      <span>{label}</span>
      <select value={value} onChange={(e) => onChange(e.target.value)}>
        {list.map((c) => (
          <option key={c.id} value={c.id}>
            {c.name}
          </option>
        ))}
      </select>
    </label>
  );

  return (
    <Modal title={t('ics.title')} onClose={props.onClose}>
      <section className="card">
        <h3>{t('ics.export')}</h3>
        {picker(t('ics.exportFrom'), source, readable, setSource)}
        <button
          type="button"
          className="ghost"
          disabled={!source || busy}
          onClick={() =>
            run(async () => {
              const name = fileName(
                readable.find((c) => c.id === source)!.name,
              );
              download(name, await api.exportCalendar(source));
              return t('ics.exported', { name });
            })
          }
        >
          {t('ics.download')}
        </button>
      </section>
      <section className="card">
        <h3>{t('ics.import')}</h3>
        {picker(t('ics.importInto'), target, writable, setTarget)}
        <label className="field">
          <span>{t('ics.file')}</span>
          <input
            type="file"
            accept=".ics,text/calendar"
            disabled={!target || busy}
            onChange={(e) => {
              const input = e.target;
              const file = input.files?.[0];
              if (!file) return;
              run(async () => {
                const result = await api.importCalendar(
                  target,
                  await file.text(),
                );
                // Lets the same file be chosen again.
                input.value = '';
                props.onImported();
                return t('ics.imported', {
                  created: result.created,
                  skipped: result.skipped,
                });
              });
            }}
          />
        </label>
        <p className="muted">{t('ics.note')}</p>
      </section>
      {status && (
        <p className="notice" role="status">
          {status}
        </p>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </Modal>
  );
}
