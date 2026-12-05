import { useEffect, useState } from 'react';
import type { CSSProperties } from 'react';
import type { Api } from '../api/client';
import { t } from '../i18n';
import { formatCard } from '../lib/format';
import { lunarSpoken } from '../lib/lunarText';
import type {
  Answer,
  Attendee,
  Day,
  EventData,
  Occurrence,
  Resource,
} from '../lib/types';
import { Icon } from './Icon';
import { Menu } from './Menu';
import { Popover } from './Popover';
import { Row } from './Row';
import type { Anchor } from './Popover';

const ANSWERS = ['yes', 'no', 'maybe'] as const;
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
      <div className="pills" role="radiogroup" aria-label={t('reply.title')}>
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
  onDuplicate: () => void;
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
  const accepted = attendees.filter((a) => a.answer === 'yes').length;
  const place = [
    ...rooms.map((r) => r.name),
    ...(event?.location ? [event.location] : []),
  ].join(', ');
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
        <div className="peek-tools">
          {!offline && event && (
            <button
              type="button"
              className="icon-btn"
              aria-label={t(editable ? 'action.edit' : 'event.details')}
              title={t(editable ? 'action.edit' : 'event.details')}
              data-autofocus
              onClick={props.onEdit}
            >
              <Icon name={editable ? 'edit' : 'open'} />
            </button>
          )}
          {editable && (
            <>
              <button
                type="button"
                className="icon-btn"
                aria-label={t('event.delete')}
                title={t('event.delete')}
                onClick={props.onDelete}
              >
                <Icon name="trash" />
              </button>
              <Menu
                label={t('event.moreActions')}
                ariaLabel
                className="peek-more"
                buttonClass="icon-btn"
                items={[
                  { label: t('event.details'), onPick: props.onEdit },
                  { label: t('event.duplicate'), onPick: props.onDuplicate },
                ]}
              >
                <Icon name="more" />
              </Menu>
            </>
          )}
        </div>
        <Row icon={{ color: props.color }}>
          <h2>{occurrence.title || t('event.untitled')}</h2>
          <p className="when">
            {formatCard(occurrence.when, props.timeZone)}
            {props.day && <small>{lunarSpoken(props.day)}</small>}
          </p>
        </Row>
        {place && (
          <Row icon="pin">
            <p>{place}</p>
          </Row>
        )}
        {guests.length > 0 && (
          <Row icon="people">
            <p>
              {t('guest.count', { count: guests.length })}
              {attendees.length > 0 &&
                ` · ${t('guest.accepted', { count: accepted })}`}
            </p>
            <ul className="peek-guests" aria-label={t('guest.title')}>
              {guests.map((g) => {
                const reply = attendees.find((a) => a.email === g.email);
                return (
                  <li key={g.email} data-attendee={g.email}>
                    <span>{g.name || g.email}</span>
                    {reply && (
                      <>
                        <span
                          className={`mark ${reply.answer}`}
                          aria-hidden="true"
                        >
                          {MARK[reply.answer]}
                        </span>
                        <span className="sr-only">
                          {t(`answer.${reply.answer}`)}
                        </span>
                      </>
                    )}
                  </li>
                );
              })}
            </ul>
          </Row>
        )}
        {event?.description && (
          <Row icon="text">
            <p className="desc">{event.description}</p>
          </Row>
        )}
        {props.calendarName && (
          <Row icon="today">
            <p className="muted">{props.calendarName}</p>
          </Row>
        )}
        {offline && <p className="notice">{t('offline.readOnly')}</p>}
        {!offline && !props.canEdit && !invited && (
          <p className="notice">{t('event.readOnly')}</p>
        )}
        {invited && !offline && (
          <footer className="peek-reply">
            <span>{t('reply.ask')}</span>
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
          </footer>
        )}
      </div>
    </Popover>
  );
}
