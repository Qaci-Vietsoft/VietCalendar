import { useCallback, useEffect, useState } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import { formatWhen, localZone } from '../lib/format';
import type { Booking } from '../lib/types';
import { SlotPicker } from './SlotPicker';
import { useSystemTheme } from './ui';

/** The page behind a booking's private link: move it or cancel it. */
export function ManageBookingPage({ api, token }: { api: Api; token: string }) {
  const [booking, setBooking] = useState<Booking | null>(null);
  const [moving, setMoving] = useState(false);
  const [start, setStart] = useState<string>();
  const [version, setVersion] = useState(0);
  const [status, setStatus] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const timeZone = localZone();
  useSystemTheme();

  const load = useCallback(() => {
    api.booking(token).then(setBooking, (e: ApiError) => {
      setError(e.status === 404 ? t('manage.invalid') : e.message);
    });
  }, [api, token]);
  useEffect(load, [load]);

  function open() {
    setMoving(true);
    setStatus('');
  }

  function move(to: string) {
    setBusy(true);
    setError('');
    api
      .reschedule(token, to)
      .then(
        (next) => {
          setBooking(next);
          setMoving(false);
          setStart(undefined);
          setStatus(t('manage.moved'));
        },
        (e: ApiError) => {
          setError(e.status === 409 ? t('manage.moveFailed') : e.message);
          setStart(undefined);
          setVersion((v) => v + 1);
          load();
        },
      )
      .finally(() => setBusy(false));
  }

  function cancel() {
    if (!confirm(t('manage.confirmCancel'))) return;
    setBusy(true);
    setError('');
    api
      .cancelBooking(token)
      .then(
        () => {
          setMoving(false);
          setStatus('');
          load();
        },
        (e: ApiError) => setError(e.message),
      )
      .finally(() => setBusy(false));
  }

  return (
    <main className="invite">
      <div className="brand">
        <img src="/icon-192.png" alt="" /> {t('app.name')}
      </div>
      <article>
        <p className="muted">{t('manage.title')}</p>
        {!booking && !error && <p>{t('state.loading')}</p>}
        {booking && (
          <>
            <h1>{booking.title}</h1>
            <p
              className={`invite-when${booking.status === 'cancelled' ? ' struck' : ''}`}
              aria-label={t('invite.when')}
            >
              {formatWhen(booking.when, timeZone)}
            </p>
            <p className="muted">{t('schedule.zone', { zone: timeZone })}</p>
            <p>
              <em
                className={`answer ${booking.status === 'confirmed' ? 'yes' : 'no'}`}
              >
                {t(`manage.${booking.status}`)}
              </em>
            </p>
          </>
        )}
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
        {booking?.status === 'confirmed' && !moving && (
          <>
            <button type="button" className="primary" onClick={open}>
              {t('manage.reschedule')}
            </button>
            <button
              type="button"
              className="danger wide-button"
              disabled={busy}
              onClick={cancel}
            >
              {t('manage.cancel')}
            </button>
          </>
        )}
        {booking?.status === 'confirmed' && moving && (
          <>
            <SlotPicker
              api={api}
              slug={booking.slug}
              timeZone={timeZone}
              selected={start}
              version={version}
              onPick={setStart}
            />
            {start && (
              <button
                type="button"
                className="primary"
                disabled={busy}
                onClick={() => move(start)}
              >
                {t('manage.confirmMove', {
                  when: formatWhen(
                    {
                      start,
                      // A move keeps the booked length.
                      end: new Date(
                        Date.parse(start) +
                          Date.parse(booking.when.end) -
                          Date.parse(booking.when.start),
                      ).toISOString(),
                      timezone: timeZone,
                    },
                    timeZone,
                  ),
                })}
              </button>
            )}
            <button
              type="button"
              className="link"
              onClick={() => setMoving(false)}
            >
              {t('event.cancel')}
            </button>
          </>
        )}
      </article>
    </main>
  );
}
