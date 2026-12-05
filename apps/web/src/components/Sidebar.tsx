import { useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { addMonths, parts } from '../lib/date';
import { t } from '../i18n';
import type { Calendar, Day, Resource, User } from '../lib/types';
import type { Page } from './CalendarApp';
import { ResourceFilter, describeResource } from './Resources';
import { MiniMonth } from '../views/MiniMonth';
import { CreateMenu } from './CreateMenu';
import { Icon } from './Icon';
import type { CreateKind } from './CreateMenu';

export function Sidebar(props: {
  user: User;
  date: string;
  today: string;
  days: Map<string, Day>;
  calendars: Calendar[];
  resources: Resource[];
  shownResources: string[];
  onToggleResource: (calendarId: string) => void;
  page: Page;
  onPage: (page: Page) => void;
  hidden: string[];
  onSelectDate: (date: string) => void;
  onToggle: (id: string) => void;
  onEditCalendar: (calendar: Calendar | null) => void;
  onCreate: (kind: CreateKind) => void;
  offline: boolean;
  /** The "Tìm người" block, under the mini month. */
  people: ReactNode;
  holidays: boolean;
  onHolidays: () => void;
  onTasks: () => void;
}) {
  const { calendars, user, date } = props;
  const [rooms, setRooms] = useState(false);
  const roomsOpen = rooms || props.shownResources.length > 0;
  const [folded, setFolded] = useState<string[]>([]);
  const groups = [
    ['cal.mine', calendars.filter((c) => c.ownerId === user.id)],
    [
      'cal.others',
      // Busy-only colleagues are found with "Tìm người", not listed here.
      calendars.filter(
        (c) =>
          c.ownerId !== user.id &&
          (c.effectiveRole !== 'busy' || !props.hidden.includes(c.id)),
      ),
    ],
  ] as const;
  return (
    <>
      <CreateMenu disabled={props.offline} onPick={props.onCreate} />
      <div className="mini-nav">
        <button
          type="button"
          className="icon-btn"
          aria-label={`${t('nav.prev')} – tháng`}
          onClick={() => props.onSelectDate(addMonths(date, -1))}
        >
          ‹
        </button>
        <button
          type="button"
          className="icon-btn"
          aria-label={`${t('nav.next')} – tháng`}
          onClick={() => props.onSelectDate(addMonths(date, 1))}
        >
          ›
        </button>
      </div>
      <MiniMonth
        title={`Tháng ${parts(date).m}/${parts(date).y}`}
        month={date}
        selected={date}
        today={props.today}
        days={props.days}
        onSelect={props.onSelectDate}
      />
      {props.people}
      <button
        type="button"
        className="side-link"
        aria-current={props.page === 'schedules' ? 'page' : undefined}
        onClick={() => props.onPage('schedules')}
      >
        {t('booking.title')}
        <Icon name="plus" />
      </button>
      {groups.map(([title, list]) => (
        <section className="calendars" key={title}>
          <h3>
            <button
              type="button"
              className="fold"
              aria-expanded={!folded.includes(title)}
              onClick={() =>
                setFolded(
                  folded.includes(title)
                    ? folded.filter((x) => x !== title)
                    : [...folded, title],
                )
              }
            >
              {t(title)}
              <Icon name="down" />
            </button>
            {title === 'cal.mine' && (
              <button
                type="button"
                className="icon-btn"
                aria-label={t('cal.add')}
                onClick={() => props.onEditCalendar(null)}
              >
                <Icon name="plus" />
              </button>
            )}
          </h3>
          {(folded.includes(title) ? [] : list).map((c) => (
            <div
              className="calendar-row"
              key={c.id}
              style={{ '--c': c.color } as CSSProperties}
            >
              <label>
                <input
                  type="checkbox"
                  checked={!props.hidden.includes(c.id)}
                  onChange={() => props.onToggle(c.id)}
                />
                <span>{c.name}</span>
              </label>
              {c.effectiveRole === 'manage' && (
                <button
                  type="button"
                  className="icon-btn"
                  aria-label={t('cal.edit', { name: c.name })}
                  onClick={() => props.onEditCalendar(c)}
                >
                  ⋯
                </button>
              )}
            </div>
          ))}
          {!folded.includes(title) && title === 'cal.mine' && (
            <button
              type="button"
              className="calendar-link"
              onClick={props.onTasks}
            >
              <span aria-hidden="true">✓</span>
              {t('tasks.title')}
            </button>
          )}
          {!folded.includes(title) && title === 'cal.others' && (
            <div
              className="calendar-row holidays"
              style={{ '--c': 'var(--olive)' } as CSSProperties}
            >
              <label>
                <input
                  type="checkbox"
                  checked={props.holidays}
                  onChange={props.onHolidays}
                />
                <span>{t('cal.holidays')}</span>
              </label>
            </div>
          )}
        </section>
      ))}
      {props.resources.length > 0 && (
        <section className="resources">
          <h3>
            <button
              type="button"
              className="fold"
              aria-expanded={roomsOpen}
              onClick={() => setRooms(!roomsOpen)}
            >
              {t('resource.title')}
              <Icon name="down" />
            </button>
          </h3>
          {roomsOpen && (
            <ResourceFilter resources={props.resources}>
              {(matching) =>
                matching.map((r) => (
                  <label className="resource" key={r.id}>
                    <input
                      type="checkbox"
                      aria-label={t('resource.show', { name: r.name })}
                      checked={props.shownResources.includes(r.calendarId)}
                      onChange={() => props.onToggleResource(r.calendarId)}
                    />
                    <span>
                      {r.name}
                      <small>{describeResource(r)}</small>
                    </span>
                  </label>
                ))
              }
            </ResourceFilter>
          )}
        </section>
      )}
    </>
  );
}
