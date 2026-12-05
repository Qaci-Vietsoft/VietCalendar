import { useState } from 'react';
import type { CSSProperties } from 'react';
import { addMonths, formatDate, parts, weekday } from '../lib/date';
import { WEEKDAYS_LONG, t } from '../i18n';
import { canChiYear, lunarLong } from '../lib/lunarText';
import type { Calendar, Day, Resource, User } from '../lib/types';
import type { Page } from './CalendarApp';
import { ResourceFilter, describeResource } from './Resources';
import { Markers } from '../views/DayLabel';
import { MiniMonth } from '../views/MiniMonth';
import { CreateMenu } from './CreateMenu';
import type { CreateKind } from './CreateMenu';

/** A page of the tear-off "lịch bloc" for the selected day. */
function DayCard({
  date,
  today,
  day,
}: {
  date: string;
  today: string;
  day?: Day;
}) {
  const p = parts(date);
  return (
    <section
      className="day-card"
      aria-label={
        date === today
          ? t('almanac.today')
          : t('almanac.selected', { date: formatDate(date) })
      }
    >
      <strong>{p.d}</strong>
      <div>
        <span>
          {WEEKDAYS_LONG[weekday(date) - 1]}, tháng {p.m}
        </span>
        {day && (
          <p>
            {lunarLong(day)} ·{' '}
            {t('almanac.year', { name: canChiYear(day.lunarYear) })}
          </p>
        )}
      </div>
      <div className="markers">
        <Markers day={day} />
      </div>
      {day?.auspiciousHours && day.auspiciousHours.length > 0 && (
        <p className="muted">
          {t('almanac.goodHours', { hours: day.auspiciousHours.join(', ') })}
        </p>
      )}
    </section>
  );
}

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
  onSchedule: () => void;
  offline: boolean;
  onTool: (tool: 'ics' | 'keys') => void;
}) {
  const { calendars, user, date } = props;
  const [folded, setFolded] = useState<string[]>([]);
  const groups = [
    ['cal.mine', calendars.filter((c) => c.ownerId === user.id)],
    ['cal.others', calendars.filter((c) => c.ownerId !== user.id)],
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
      <DayCard date={date} today={props.today} day={props.days.get(date)} />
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
            </button>
            {title === 'cal.mine' && (
              <button
                type="button"
                className="icon-btn"
                aria-label={t('cal.add')}
                onClick={() => props.onEditCalendar(null)}
              >
                +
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
        </section>
      ))}
      {props.resources.length > 0 && (
        <section className="resources">
          <h3>{t('resource.title')}</h3>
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
        </section>
      )}
      <nav className="links" aria-label={t('nav.more')}>
        <button type="button" onClick={props.onSchedule}>
          {t('schedule.title')}
        </button>
        {(['contacts', 'schedules'] as const).map((page) => (
          <button
            type="button"
            key={page}
            aria-current={props.page === page ? 'page' : undefined}
            onClick={() => props.onPage(page)}
          >
            {t(page === 'contacts' ? 'contacts.title' : 'booking.title')}
          </button>
        ))}
        <button
          type="button"
          disabled={props.offline}
          onClick={() => props.onTool('ics')}
        >
          {t('ics.title')}
        </button>
        <button
          type="button"
          className="keys-button"
          onClick={() => props.onTool('keys')}
        >
          {t('keys.title')}
        </button>
      </nav>
    </>
  );
}
