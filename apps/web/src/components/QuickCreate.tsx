import { useState } from 'react';
import type { Api } from '../api/client';
import { t } from '../i18n';
import { formatTime, instantAt, isoInZone } from '../lib/date';
import { formatCard } from '../lib/format';
import { lunarSpoken } from '../lib/lunarText';
import type {
  Calendar,
  Day,
  EventInput,
  Resource,
  TaskInput,
} from '../lib/types';
import type { Draft } from '../views/model';
import { GuestPicker } from './GuestPicker';
import { Popover } from './Popover';
import type { Anchor } from './Popover';
import { Row } from './Row';
import { useDirectory } from './useDirectory';

const TABS = ['event', 'task', 'appointment'] as const;
type Tab = (typeof TABS)[number];

function Guests(props: {
  api: Api;
  ownEmail: string;
  value: EventInput['guests'];
  onChange: (guests: EventInput['guests']) => void;
}) {
  const directory = useDirectory(props.api);
  return (
    <GuestPicker
      label={t('guest.title')}
      placeholder={t('guest.placeholder')}
      value={props.value}
      onChange={props.onChange}
      directory={directory}
      ownEmail={props.ownEmail}
      allowEmail
    />
  );
}

/** Title first; the type, time and the few details most events need. */
export function QuickCreate(props: {
  api: Api;
  ownEmail: string;
  anchor: Anchor;
  draft: Draft;
  initial: EventInput;
  calendars: Calendar[];
  rooms: Resource[];
  timeZone: string;
  /** Almanac entry of the first day. */
  day?: Day;
  /** Colleagues laid over the grid, offered as guests. */
  invite?: { name: string; email: string }[];
  onSave: (input: EventInput) => void;
  onMore: (input: EventInput) => void;
  onTask: (task: TaskInput) => void;
  /** Task details live in the tasks panel. */
  onTasks: () => void;
  onAppointment: (title: string) => void;
  onClose: () => void;
}) {
  const { initial, draft, timeZone } = props;
  const [tab, setTab] = useState<Tab>('event');
  const [title, setTitle] = useState('');
  const [calendarId, setCalendarId] = useState(initial.calendarId);
  const [guests, setGuests] = useState(initial.guests);
  const [asking, setAsking] = useState(false);
  const [placing, setPlacing] = useState(false);
  const [location, setLocation] = useState('');
  const [room, setRoom] = useState('');
  const [inviting, setInviting] = useState(false);
  const [error, setError] = useState('');
  const invite = props.invite ?? [];
  // A task picked on a whole day is due at the end of working hours.
  const due = draft.allDay ? 17 * 60 : draft.startMinutes;
  const calendar = props.calendars.find((c) => c.id === calendarId);

  const input = (): EventInput => ({
    ...initial,
    title: title.trim(),
    calendarId,
    guests: inviting
      ? [
          ...guests,
          ...invite
            .filter((p) => guests.every((g) => g.email !== p.email))
            .map(({ email }) => ({ email })),
        ]
      : guests,
    ...(location.trim() ? { location: location.trim() } : {}),
    resourceIds: room ? [room] : initial.resourceIds,
  });

  function submit(e: React.FormEvent) {
    e.preventDefault();
    if (tab === 'event') return props.onSave(input());
    if (tab === 'appointment') return props.onAppointment(title.trim());
    if (!title.trim()) return setError(t('quick.needTitle'));
    props.onTask({
      title: title.trim(),
      done: false,
      due: isoInZone(instantAt(draft.startDate, due, timeZone), timeZone),
    });
  }

  return (
    <Popover
      label={t('quick.title')}
      anchor={props.anchor}
      target=".block.draft"
      onClose={props.onClose}
      className="quick-create"
    >
      <form onSubmit={submit} noValidate>
        <input
          className="title-input"
          aria-label={t('event.title')}
          placeholder={t('event.titlePlaceholder')}
          value={title}
          data-autofocus
          onChange={(e) => {
            setTitle(e.target.value);
            setError('');
          }}
        />
        <div className="quick-tabs" role="tablist" aria-label={t('quick.kind')}>
          {TABS.map((x) => (
            <button
              type="button"
              role="tab"
              key={x}
              aria-selected={tab === x}
              onClick={() => {
                setTab(x);
                setError('');
              }}
            >
              {t(x === 'event' ? 'create.event' : `create.${x}`)}
            </button>
          ))}
        </div>
        <Row icon="clock">
          <p className="when">
            {tab === 'task'
              ? t('tasks.dueAt', {
                  when: `${formatCard(
                    {
                      startDate: draft.startDate,
                      endDate: draft.startDate,
                      timezone: timeZone,
                    },
                    timeZone,
                  )
                    .split(' – ')[0]!
                    .replace(
                      ` · ${t('event.allDay')}`,
                      '',
                    )} · ${formatTime(due)}`,
                })
              : formatCard(initial.when, timeZone)}
            {props.day && <small>{lunarSpoken(props.day)}</small>}
          </p>
          {tab === 'event' && (
            <button
              type="button"
              className="quiet"
              onClick={() => props.onMore(input())}
            >
              {t('quick.repeat')}
            </button>
          )}
        </Row>
        {tab === 'event' && (
          <>
            <Row icon="people">
              {asking ? (
                <Guests
                  api={props.api}
                  ownEmail={props.ownEmail}
                  value={guests}
                  onChange={setGuests}
                />
              ) : (
                <button
                  type="button"
                  className="quiet"
                  onClick={() => setAsking(true)}
                >
                  {t('guest.add')}
                </button>
              )}
              {invite.length > 0 && (
                <label className="choice">
                  <input
                    type="checkbox"
                    checked={inviting}
                    onChange={(e) => setInviting(e.target.checked)}
                  />
                  {t('people.invite', {
                    names: invite.map((p) => p.name).join(', '),
                  })}
                </label>
              )}
            </Row>
            <Row icon="pin">
              {placing ? (
                <>
                  <input
                    aria-label={t('event.location')}
                    placeholder={t('event.location')}
                    value={location}
                    autoFocus
                    onChange={(e) => setLocation(e.target.value)}
                  />
                  {props.rooms.length > 0 && (
                    <select
                      aria-label={t('quick.room')}
                      value={room}
                      onChange={(e) => setRoom(e.target.value)}
                    >
                      <option value="">{t('quick.noRoom')}</option>
                      {props.rooms.map((r) => (
                        <option key={r.id} value={r.id}>
                          {r.name}
                        </option>
                      ))}
                    </select>
                  )}
                </>
              ) : (
                <button
                  type="button"
                  className="quiet"
                  onClick={() => setPlacing(true)}
                >
                  {t('quick.place')}
                </button>
              )}
            </Row>
            <Row icon={{ color: calendar?.color ?? 'var(--jade)' }}>
              <select
                aria-label={t('event.calendar')}
                value={calendarId}
                onChange={(e) => setCalendarId(e.target.value)}
              >
                {props.calendars.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </Row>
          </>
        )}
        {tab === 'appointment' && (
          <Row icon="people">
            <p className="muted">{t('quick.appointment')}</p>
          </Row>
        )}
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <footer className="actions">
          {tab !== 'appointment' && (
            <button
              type="button"
              className="link"
              onClick={() =>
                tab === 'task' ? props.onTasks() : props.onMore(input())
              }
            >
              {t('quick.more')}
            </button>
          )}
          <button type="submit" className="primary">
            {t(tab === 'appointment' ? 'quick.continue' : 'event.save')}
          </button>
        </footer>
      </form>
    </Popover>
  );
}
