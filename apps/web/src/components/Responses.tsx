import { useCallback, useEffect, useState } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import { formatWhen } from '../lib/format';
import type { Attendee, Guest, Timed, When } from '../lib/types';

const sameTime = (a: Timed, b: When) =>
  'start' in b &&
  Date.parse(a.start) === Date.parse(b.start) &&
  Date.parse(a.end) === Date.parse(b.end);

/** Organizer's view of answers, notes and proposed times. */
export function Responses(props: {
  api: Api;
  eventId: string;
  guests: Guest[];
  /** The saved time, to tell which proposal is already in effect. */
  when: When;
  timeZone: string;
  onApply: (proposal: Timed) => void;
}) {
  const { api, eventId } = props;
  const [list, setList] = useState<Attendee[] | null>(null);
  const [error, setError] = useState('');
  const load = useCallback(() => {
    setError('');
    api.attendees(eventId).then(setList, (e: ApiError) => setError(e.message));
  }, [api, eventId]);
  useEffect(load, [load]);

  const count = (answer: Attendee['answer']) =>
    list?.filter((a) => a.answer === answer).length ?? 0;
  const nameOf = (email: string) =>
    props.guests.find((g) => g.email.toLowerCase() === email.toLowerCase())
      ?.name || email;
  return (
    <section className="field responses" aria-label={t('responses.title')}>
      <span>{t('responses.title')}</span>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {list && list.length > 0 && (
        <p className="muted">
          {t('responses.summary', {
            yes: count('yes'),
            maybe: count('maybe'),
            no: count('no'),
            pending: count('pending'),
          })}
        </p>
      )}
      {list?.length === 0 && <p className="muted">{t('responses.empty')}</p>}
      <ul>
        {list?.map((a) => (
          <li key={a.email} data-attendee={a.email}>
            <div>
              <strong title={a.email}>{nameOf(a.email)}</strong>
              <em className={`answer ${a.answer}`}>
                {t(`answer.${a.answer}`)}
              </em>
            </div>
            {a.note && <p>“{a.note}”</p>}
            {a.proposal && (
              <div className="proposal">
                <p>
                  {t('responses.proposal', {
                    when: formatWhen(a.proposal, props.timeZone),
                  })}
                </p>
                {sameTime(a.proposal, props.when) ? (
                  <em className="answer yes">{t('responses.current')}</em>
                ) : (
                  <button
                    type="button"
                    className="ghost small"
                    aria-label={t('responses.applyFor', { email: a.email })}
                    onClick={() => props.onApply(a.proposal!)}
                  >
                    {t('responses.apply')}
                  </button>
                )}
              </div>
            )}
          </li>
        ))}
      </ul>
      <button type="button" className="link" onClick={load}>
        {t('responses.refresh')}
      </button>
    </section>
  );
}
