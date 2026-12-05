import { useEffect, useState } from 'react';
import type { CSSProperties } from 'react';
import type { Api } from '../api/client';
import { t } from '../i18n';
import { formatWhen } from '../lib/format';
import { lunarLong } from '../lib/lunarText';
import type {
  Answer,
  Attendee,
  Day,
  EventData,
  Occurrence,
  Resource,
} from '../lib/types';
import { Popover } from './Popover';
import type { Anchor } from './Popover';

const ANSWERS = ['yes', 'maybe', 'no'] as const;
const MARK: Record<Answer, string> = {
  yes: '✓',
  maybe: '?',
  no: '✕',
  pending: '·',
};

/** One click answers; a note already stored is kept. */
function Rsvp(props: {
  api: Api;
  eventId: string;
  fallback: Answer;
  onReplied: () => void;
}) {
  const { api, eventId } = props;
  const [mine, setMine] = useState({ answer: props.fallback, note: '' });
  const [status, setStatus] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(true);
  useEffect(() => {
    let stale = false;
    api.myRsvp(eventId).then(
      (stored) => {
        if (stale) return;
        setMine(stored);
        setBusy(false);
      },
      () => !stale && setBusy(false),
    );
    return () => {
      stale = true;
    };
  }, [api, eventId]);
  const send = (answer: (typeof ANSWERS)[number]) => {
    setBusy(true);
    setError('');
    api
      .rsvp(eventId, { answer, note: mine.note })
      .then(
        () => {
          setMine({ ...mine, answer });
          setStatus(t('reply.sent', { answer: t(`answer.${answer}`) }));
          props.onReplied();
        },
        (e: Error) => setError(e.message),
      )
      .finally(() => setBusy(false));
  };
  return (
    <div className="rsvp">
      <div
        className="segmented"
        role="radiogroup"
        aria-label={t('reply.title')}
      >
        {ANSWERS.map((a) => (
          <button
            type="button"
            role="radio"
            key={a}
            aria-checked={mine.answer === a}
            disabled={busy}
            onClick={() => send(a)}
          >
            {t(`answer.${a}`)}
          </button>
        ))}
      </div>
      {status && (
        <p className="muted" role="status">
          {status}
        </p>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

export function EventPopover(props: {
  api: Api;
  anchor: Anchor;
  occurrence: Occurrence;
  /** Absent while loading, or offline. */
  event?: EventData;
  calendarName?: string;
  color: string;
  timeZone: string;
  day?: Day;
  resources: Resource[];
  canEdit: boolean;
  offline: boolean;
  onReplied: () => void;
  onEdit: () => void;
  onPropose: () => void;
  onDelete: () => void;
  onClose: () => void;
}) {
  const { api, occurrence, event, offline } = props;
  const { eventId, answer } = occurrence;
  const guests = event?.guests ?? [];
  const [attendees, setAttendees] = useState<Attendee[]>([]);
  const invited = !!answer;
  useEffect(() => {
    if (invited || !guests.length) return;
    let stale = false;
    // Viewers who may not read replies still see who was invited.
    api.attendees(eventId).then(
      (list) => !stale && setAttendees(list),
      () => undefined,
    );
    return () => {
      stale = true;
    };
  }, [api, eventId, invited, guests.length]);

  const rooms = props.resources.filter((r) =>
    event?.resourceIds.includes(r.id),
  );
  const editable = props.canEdit && !offline && !!event;
  return (
    <Popover
      label={t('event.view')}
      anchor={props.anchor}
      onClose={props.onClose}
      className="peek"
    >
      <div
        className="peek-body"
        style={{ '--c': props.color } as CSSProperties}
        onKeyDown={(e) => {
          if (editable && (e.key === 'Delete' || e.key === 'Backspace')) {
            e.preventDefault();
            props.onDelete();
          }
        }}
      >
        <h2>{occurrence.title || t('event.untitled')}</h2>
        <p className="when">
          {formatWhen(occurrence.when, props.timeZone)}
          {props.day && <small>{lunarLong(props.day)}</small>}
        </p>
        {event?.location && <p>📍 {event.location}</p>}
        {rooms.length > 0 && <p>{rooms.map((r) => r.name).join(', ')}</p>}
        {event?.description && <p className="desc">{event.description}</p>}
        {guests.length > 0 && (
          <ul className="peek-guests" aria-label={t('guest.title')}>
            {guests.map((g) => {
              const reply = attendees.find((a) => a.email === g.email);
              return (
                <li key={g.email} data-attendee={g.email}>
                  {reply && (
                    <span className={`mark ${reply.answer}`} aria-hidden="true">
                      {MARK[reply.answer]}
                    </span>
                  )}
                  <span>{g.name || g.email}</span>
                  {reply && (
                    <span className="sr-only">
                      {t(`answer.${reply.answer}`)}
                    </span>
                  )}
                </li>
              );
            })}
          </ul>
        )}
        {props.calendarName && <p className="muted">{props.calendarName}</p>}
        {offline && <p className="notice">{t('offline.readOnly')}</p>}
        {!offline && !props.canEdit && !invited && (
          <p className="notice">{t('event.readOnly')}</p>
        )}
        {invited && !offline && (
          <>
            <Rsvp
              api={api}
              eventId={eventId}
              fallback={answer}
              onReplied={props.onReplied}
            />
            {event && !('startDate' in event.when) && (
              <button type="button" className="link" onClick={props.onPropose}>
                {t('propose.open')}
              </button>
            )}
          </>
        )}
        {!offline && event && (
          <footer className="actions">
            {editable && (
              <button
                type="button"
                className="ghost danger"
                onClick={props.onDelete}
              >
                {t('event.delete')}
              </button>
            )}
            <button
              type="button"
              className={editable ? 'primary' : 'ghost'}
              data-autofocus
              onClick={props.onEdit}
            >
              {t(editable ? 'action.edit' : 'event.details')}
            </button>
          </footer>
        )}
      </div>
    </Popover>
  );
}
