import { useCallback, useEffect, useState } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import { formatWhen } from '../lib/format';
import { isAllDay } from '../lib/types';
import type { Invitation } from '../lib/types';
import { ProposeForm, RsvpForm } from './Reply';

/** The page behind the private link in an invitation email. No account. */
export function InvitePage({ api, token }: { api: Api; token: string }) {
  const [invitation, setInvitation] = useState<Invitation | null>(null);
  const [error, setError] = useState('');
  const resolved = Intl.DateTimeFormat().resolvedOptions().timeZone;
  // Some browsers still report Vietnam by its old alias.
  const timeZone =
    !resolved || resolved === 'Asia/Saigon' ? 'Asia/Ho_Chi_Minh' : resolved;
  const load = useCallback(() => {
    setError('');
    api.invitation(token).then(setInvitation, (e: ApiError) => {
      setInvitation(null);
      setError(e.status === 404 ? t('invite.invalid') : e.message);
    });
  }, [api, token]);
  useEffect(load, [load]);
  useEffect(() => {
    const media = window.matchMedia?.('(prefers-color-scheme: dark)');
    document.documentElement.dataset.theme = media?.matches ? 'dark' : 'light';
  }, []);

  return (
    <main className="invite">
      <div className="brand">
        <img src="/icon-192.png" alt="" /> {t('app.name')}
      </div>
      <article>
        <p className="muted">{t('invite.title')}</p>
        {!invitation && !error && <p>{t('state.loading')}</p>}
        {error && (
          <>
            <p className="error" role="alert">
              {error}
            </p>
            <button type="button" className="ghost" onClick={load}>
              {t('state.retry')}
            </button>
          </>
        )}
        {invitation && (
          <>
            <h1>{invitation.title || t('event.untitled')}</h1>
            <p className="invite-when" aria-label={t('invite.when')}>
              {formatWhen(invitation.when, timeZone)}
            </p>
            {!isAllDay(invitation.when) && (
              <p className="muted">{t('schedule.zone', { zone: timeZone })}</p>
            )}
            {invitation.location && <p>{invitation.location}</p>}
            {invitation.organizer && (
              <p className="muted">
                {t('invite.organizer', { email: invitation.organizer })}
              </p>
            )}
            {invitation.proposal && (
              <p className="notice">
                {t('invite.proposed', {
                  when: formatWhen(invitation.proposal, timeZone),
                })}
              </p>
            )}
            <p>
              {t('invite.current', {
                answer: t(`answer.${invitation.answer}`),
              })}
            </p>
            <RsvpForm
              initial={invitation}
              onSend={(reply) =>
                api.inviteRsvp(token, reply).then(setInvitation)
              }
            />
            <ProposeForm
              when={invitation.when}
              timeZone={timeZone}
              onSend={(proposal) =>
                api
                  .invitePropose(token, proposal)
                  .then(() => setInvitation({ ...invitation, proposal }))
              }
            />
            <button type="button" className="link" onClick={load}>
              {t('invite.reload')}
            </button>
          </>
        )}
      </article>
    </main>
  );
}
