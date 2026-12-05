import { useState } from 'react';
import { t } from '../i18n';
import { formatWhen } from '../lib/format';
import { lunarLong } from '../lib/lunarText';
import type { Calendar, Day, EventInput } from '../lib/types';
import { Popover } from './Popover';
import type { Anchor } from './Popover';

/** Title and calendar for the picked time; everything else is one step away. */
export function QuickCreate(props: {
  anchor: Anchor;
  initial: EventInput;
  calendars: Calendar[];
  timeZone: string;
  /** Almanac entry of the first day. */
  day?: Day;
  /** Colleagues laid over the grid, offered as guests. */
  invite?: { name: string; email: string }[];
  onSave: (input: EventInput) => void;
  onMore: (input: EventInput) => void;
  onClose: () => void;
}) {
  const [title, setTitle] = useState('');
  const [calendarId, setCalendarId] = useState(props.initial.calendarId);
  const [inviting, setInviting] = useState(false);
  const invite = props.invite ?? [];
  const input = () => ({
    ...props.initial,
    title: title.trim(),
    calendarId,
    guests: inviting
      ? invite.map(({ email }) => ({ email }))
      : props.initial.guests,
  });
  return (
    <Popover
      label={t('quick.title')}
      anchor={props.anchor}
      target=".block.draft"
      onClose={props.onClose}
      className="quick-create"
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          props.onSave(input());
        }}
      >
        <input
          className="title-input"
          aria-label={t('event.title')}
          placeholder={t('event.titlePlaceholder')}
          value={title}
          data-autofocus
          onChange={(e) => setTitle(e.target.value)}
        />
        <p className="when">
          {formatWhen(props.initial.when, props.timeZone)}
          {props.day && <small>{lunarLong(props.day)}</small>}
        </p>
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
        <footer className="actions">
          <button
            type="button"
            className="ghost"
            onClick={() => props.onMore(input())}
          >
            {t('quick.more')}
          </button>
          <button type="submit" className="primary">
            {t('event.save')}
          </button>
        </footer>
      </form>
    </Popover>
  );
}
