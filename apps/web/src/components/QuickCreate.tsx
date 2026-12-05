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
  onSave: (input: EventInput) => void;
  onMore: (input: EventInput) => void;
  onClose: () => void;
}) {
  const [title, setTitle] = useState('');
  const [calendarId, setCalendarId] = useState(props.initial.calendarId);
  const input = () => ({
    ...props.initial,
    title: title.trim(),
    calendarId,
  });
  return (
    <Popover
      label={t('quick.title')}
      anchor={props.anchor}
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
