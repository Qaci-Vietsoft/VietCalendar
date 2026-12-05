import { useCallback, useEffect, useState } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import { fold } from '../lib/format';
import { canEdit } from '../lib/types';
import type { Calendar, Schedule, ScheduleInput } from '../lib/types';
import { TIMEZONES } from './EventEditor';
import { Modal } from './ui';
import { WindowRows, parseRows, useRows } from './WindowRows';

const slugify = (title: string) =>
  fold(title)
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 63);

const link = (slug: string) => `${window.location.origin}/book/${slug}`;

const NUMBERS = [
  ['durationMinutes', 'booking.duration', 5],
  ['bufferBefore', 'booking.before', 0],
  ['bufferAfter', 'booking.after', 0],
  ['maxPerDay', 'booking.max', 1],
] as const;

export function ScheduleForm(props: {
  /** A new page started from a slot on the grid. */
  initial?: Pick<ScheduleInput, 'title' | 'durationMinutes' | 'windows'>;
  api: Api;
  schedule: Schedule | null;
  calendars: Calendar[];
  timeZone: string;
  onDone: () => void;
  onClose: () => void;
}) {
  const { api, schedule } = props;
  const writable = props.calendars.filter(canEdit);
  const [form, setForm] = useState(() => ({
    title: schedule?.title ?? props.initial?.title ?? '',
    slug: schedule?.slug ?? slugify(props.initial?.title ?? ''),
    calendarId: schedule?.calendarId ?? writable[0]?.id ?? '',
    timezone: schedule?.timezone ?? props.timeZone,
    durationMinutes:
      schedule?.durationMinutes ?? props.initial?.durationMinutes ?? 30,
    bufferBefore: schedule?.bufferBefore ?? 0,
    bufferAfter: schedule?.bufferAfter ?? 0,
    maxPerDay: schedule?.maxPerDay ?? 4,
    enabled: schedule?.enabled ?? true,
  }));
  const [rows, setRows] = useRows(
    schedule?.windows ??
      props.initial?.windows ??
      [1, 2, 3, 4, 5].map((weekday) => ({
        weekday,
        start: '09:00',
        end: '17:00',
      })),
  );
  // The link follows the title until the host edits it.
  const [typedSlug, setTypedSlug] = useState(!!schedule);
  const [error, setError] = useState('');
  const set = (patch: Partial<typeof form>) =>
    setForm((f) => ({ ...f, ...patch }));
  const fail = (e: ApiError) =>
    setError(e.status === 409 ? t('booking.taken') : e.message);

  function submit(e: React.FormEvent) {
    e.preventDefault();
    const windows = parseRows(rows);
    if (typeof windows === 'string') return setError(t(windows));
    const body: ScheduleInput = { ...form, title: form.title.trim(), windows };
    if (
      !body.title ||
      !/^[a-z0-9][a-z0-9-]{0,62}$/.test(body.slug) ||
      !windows.length ||
      NUMBERS.some(
        ([key, , min]) => !Number.isInteger(body[key]) || body[key] < min,
      )
    )
      return setError(t('booking.invalid'));
    (schedule
      ? api.updateSchedule(schedule.id, body)
      : api.createSchedule(body)
    ).then(props.onDone, fail);
  }

  return (
    <Modal
      title={
        schedule
          ? t('booking.edit', { title: schedule.title })
          : t('booking.new')
      }
      onClose={props.onClose}
    >
      <form noValidate onSubmit={submit}>
        <label className="field">
          <span>{t('booking.name')}</span>
          <input
            data-autofocus
            value={form.title}
            onChange={(e) =>
              set({
                title: e.target.value,
                ...(typedSlug ? {} : { slug: slugify(e.target.value) }),
              })
            }
          />
        </label>
        <label className="field">
          <span>{t('booking.slug')}</span>
          <input
            value={form.slug}
            autoCapitalize="none"
            onChange={(e) => {
              setTypedSlug(true);
              set({ slug: e.target.value });
            }}
          />
        </label>
        <p className="muted">
          {link(form.slug || '…')} — {t('booking.slugHint')}
        </p>
        <div className="pair">
          <label className="field">
            <span>{t('event.calendar')}</span>
            <select
              value={form.calendarId}
              onChange={(e) => set({ calendarId: e.target.value })}
            >
              {writable.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>{t('event.timezone')}</span>
            <select
              value={form.timezone}
              onChange={(e) => set({ timezone: e.target.value })}
            >
              {[...new Set([form.timezone, ...TIMEZONES])].map((z) => (
                <option key={z}>{z}</option>
              ))}
            </select>
          </label>
        </div>
        <div className="pair">
          {NUMBERS.map(([key, label, min]) => (
            <label className="field" key={key}>
              <span>{t(label)}</span>
              <input
                type="number"
                min={min}
                value={form[key]}
                onChange={(e) => set({ [key]: Number(e.target.value) })}
              />
            </label>
          ))}
        </div>
        <fieldset className="field work">
          <legend>{t('booking.windows')}</legend>
          <p className="muted">{t('booking.windowsHint')}</p>
          <WindowRows rows={rows} onChange={setRows} />
        </fieldset>
        <label className="choice">
          <input
            type="checkbox"
            checked={form.enabled}
            onChange={(e) => set({ enabled: e.target.checked })}
          />
          {t('booking.enabled')}
        </label>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <footer className="actions sticky">
          {schedule && (
            <button
              type="button"
              className="danger"
              onClick={() => {
                if (
                  confirm(t('booking.confirmDelete', { title: schedule.title }))
                )
                  api.deleteSchedule(schedule.id).then(props.onDone, fail);
              }}
            >
              {t('booking.delete')}
            </button>
          )}
          <button type="button" className="ghost" onClick={props.onClose}>
            {t('event.cancel')}
          </button>
          <button type="submit" className="primary">
            {t('event.save')}
          </button>
        </footer>
      </form>
    </Modal>
  );
}

/** The host's appointment schedules. */
export function SchedulesPage(props: {
  api: Api;
  calendars: Calendar[];
  timeZone: string;
}) {
  const { api } = props;
  const [list, setList] = useState<Schedule[] | null>(null);
  const [editing, setEditing] = useState<{ schedule: Schedule | null }>();
  const [copied, setCopied] = useState('');
  const [error, setError] = useState('');
  const load = useCallback(() => {
    api.schedules().then(setList, (e: ApiError) => setError(e.message));
  }, [api]);
  useEffect(load, [load]);

  return (
    <div className="page">
      <p className="muted">{t('booking.hint')}</p>
      <button
        type="button"
        className="primary start"
        onClick={() => setEditing({ schedule: null })}
      >
        {t('booking.new')}
      </button>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {!list && !error && <p className="muted">{t('state.loading')}</p>}
      {list?.length === 0 && <p className="muted">{t('booking.empty')}</p>}
      <ul className="cards">
        {list?.map((s) => (
          <li key={s.id}>
            <div>
              <h3>{s.title}</h3>
              <p className="muted">
                {t('public.duration', { count: s.durationMinutes })}
                {!s.enabled && ` · ${t('booking.disabled')}`}
              </p>
              <p className="link-text">{link(s.slug)}</p>
              {copied === s.id && (
                <p className="muted" role="status">
                  {t('booking.copied')}
                </p>
              )}
            </div>
            <div className="card-actions">
              <button
                type="button"
                className="ghost small"
                onClick={() =>
                  void navigator.clipboard
                    ?.writeText(link(s.slug))
                    .then(() => setCopied(s.id))
                }
              >
                {t('booking.copy')}
              </button>
              <a
                className="ghost small button"
                href={`/book/${s.slug}`}
                target="_blank"
                rel="noreferrer"
              >
                {t('booking.open')}
              </a>
              <button
                type="button"
                className="ghost small"
                aria-label={t('booking.edit', { title: s.title })}
                onClick={() => setEditing({ schedule: s })}
              >
                {t('action.edit')}
              </button>
            </div>
          </li>
        ))}
      </ul>
      {editing && (
        <ScheduleForm
          api={api}
          schedule={editing.schedule}
          calendars={props.calendars}
          timeZone={props.timeZone}
          onClose={() => setEditing(undefined)}
          onDone={() => {
            setEditing(undefined);
            load();
          }}
        />
      )}
    </div>
  );
}
