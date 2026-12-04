import type { CSSProperties } from 'react';
import { addMonths, formatDate, parts, weekday } from '../lib/date';
import { WEEKDAYS_LONG, t } from '../i18n';
import { canChiYear, lunarLong } from '../lib/lunarText';
import type { Calendar, Day, Resource, User } from '../lib/types';
import type { Page } from './CalendarApp';
import { ResourceFilter, describeResource } from './Resources';
import { Markers } from '../views/DayLabel';
import { MiniMonth } from '../views/MiniMonth';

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
      <header>
        Tháng {p.m} · {p.y}
      </header>
      <strong>{p.d}</strong>
      <span>{WEEKDAYS_LONG[weekday(date) - 1]}</span>
      {day && (
        <p>
          {lunarLong(day)}
          <br />
          {t('almanac.year', { name: canChiYear(day.lunarYear) })}
        </p>
      )}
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
  onCreate: () => void;
  onBlockTime: (kind: 'focus' | 'outOfOffice') => void;
  onSchedule: () => void;
  offline: boolean;
  onTool: (tool: 'ics' | 'keys') => void;
}) {
  const { calendars, user, date } = props;
  const groups = [
    ['cal.mine', calendars.filter((c) => c.ownerId === user.id)],
    ['cal.others', calendars.filter((c) => c.ownerId !== user.id)],
  ] as const;
  return (
    <>
      <button
        type="button"
        className="primary create"
        disabled={props.offline}
        onClick={props.onCreate}
      >
        <span aria-hidden="true">＋</span> {t('event.new')}
      </button>
      <div className="quick">
        <button type="button" className="ghost" onClick={props.onSchedule}>
          {t('schedule.title')}
        </button>
        {(['focus', 'outOfOffice'] as const).map((kind) => (
          <button
            type="button"
            className="ghost"
            key={kind}
            onClick={() => props.onBlockTime(kind)}
          >
            {t(`block.${kind}`)}
          </button>
        ))}
      </div>
      <nav className="quick">
        {(['contacts', 'schedules'] as const).map((page) => (
          <button
            type="button"
            className="ghost"
            key={page}
            aria-current={props.page === page ? 'page' : undefined}
            onClick={() => props.onPage(page)}
          >
            {t(page === 'contacts' ? 'contacts.title' : 'booking.title')}
          </button>
        ))}
      </nav>
      <DayCard date={date} today={props.today} day={props.days.get(date)} />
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
      {groups.map(([title, list]) => (
        <section className="calendars" key={title}>
          <h3>
            {t(title)}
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
          {list.map((c) => (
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
      <div className="quick">
        <button
          type="button"
          className="ghost"
          disabled={props.offline}
          onClick={() => props.onTool('ics')}
        >
          {t('ics.title')}
        </button>
        <button
          type="button"
          className="ghost keys-button"
          onClick={() => props.onTool('keys')}
        >
          {t('keys.title')}
        </button>
      </div>
    </>
  );
}
