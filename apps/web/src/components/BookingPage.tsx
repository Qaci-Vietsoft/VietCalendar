import { useEffect, useState } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import { formatWhen, isEmail, localZone } from '../lib/format';
import type { Booking, PublicSchedule } from '../lib/types';
import { SlotPicker } from './SlotPicker';
import { useSystemTheme } from './ui';

/** The confirmation link, kept on whatever origin serves this page. */
export const managePath = (booking: Booking) =>
  new URL(booking.manageUrl, window.location.origin).pathname;

/** Public page of a host's appointment schedule. No account. */
export function BookingPage({ api, token: slug }: { api: Api; token: string }) {
  const [schedule, setSchedule] = useState<PublicSchedule | null>(null);
  const [start, setStart] = useState<string>();
  const [name, setName] = useState('');
  const [email, setEmail] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [version, setVersion] = useState(0);
  const [booked, setBooked] = useState<Booking | null>(null);
  const timeZone = localZone();
  useSystemTheme();
  useEffect(() => {
    api.publicSchedule(slug).then(setSchedule, (e: ApiError) => {
      setError(e.status === 404 ? t('public.unavailable') : e.message);
    });
  }, [api, slug]);

  const when = (from: string) => ({
    start: from,
    end: new Date(
      Date.parse(from) + schedule!.durationMinutes * 60_000,
    ).toISOString(),
    timezone: timeZone,
  });

  function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!name.trim() || !isEmail(email.trim()))
      return setError(t('public.required'));
    setError('');
    setBusy(true);
    api
      .book(slug, { start: start!, name: name.trim(), email: email.trim() })
      .then(setBooked, (err: ApiError) => {
        if (err.status !== 409) return setError(err.message);
        setError(t('public.slotTaken'));
        setStart(undefined);
        setVersion((v) => v + 1);
      })
      .finally(() => setBusy(false));
  }

  return (
    <main className="invite">
      <div className="brand">
        <img src="/icon-192.png" alt="" /> {t('app.name')}
      </div>
      <article>
        <p className="muted">{t('public.eyebrow')}</p>
        {!schedule && !error && <p>{t('state.loading')}</p>}
        {schedule && (
          <>
            <h1>{schedule.title}</h1>
            <p className="muted">
              {t('public.duration', { count: schedule.durationMinutes })} ·{' '}
              {t('schedule.zone', { zone: timeZone })}
            </p>
          </>
        )}
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {schedule && booked && (
          <div className="reply" role="status">
            <h2>{t('public.done')}</h2>
            <p className="invite-when">{formatWhen(booked.when, timeZone)}</p>
            <p>{t('public.mailed', { email: email.trim() })}</p>
            <a className="primary button" href={managePath(booked)}>
              {t('public.manage')}
            </a>
          </div>
        )}
        {schedule && !booked && (
          <>
            <SlotPicker
              api={api}
              slug={slug}
              timeZone={timeZone}
              selected={start}
              version={version}
              onPick={setStart}
            />
            {start && (
              <form className="reply" noValidate onSubmit={submit}>
                <p className="invite-when">
                  {formatWhen(when(start), timeZone)}
                </p>
                <label className="field">
                  <span>{t('public.name')}</span>
                  <input
                    autoComplete="name"
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                  />
                </label>
                <label className="field">
                  <span>{t('public.email')}</span>
                  <input
                    type="email"
                    autoComplete="email"
                    value={email}
                    onChange={(e) => setEmail(e.target.value)}
                  />
                </label>
                <button type="submit" className="primary" disabled={busy}>
                  {t('public.confirm')}
                </button>
              </form>
            )}
          </>
        )}
      </article>
    </main>
  );
}
