import { formatDate, parts, range, weekday } from '../lib/date';
import { WEEKDAYS_LONG, t } from '../i18n';
import { isKeyDay, lunarLong, lunarShort } from '../lib/lunarText';
import { Markers } from './DayLabel';
import { dayLabel, onDay, paint, rsvpClass } from './model';
import type { ViewProps } from './model';

export const AGENDA_DAYS = 30;

export function AgendaView(props: ViewProps) {
  const rows = range(props.date, AGENDA_DAYS)
    .map((d) => ({
      d,
      list: onDay(props.items, d),
      day: props.days.get(d),
    }))
    .filter(
      (r) => r.list.length || r.day?.labels.length || r.day?.lunarDay === 1,
    );
  return (
    <div className="agenda">
      {rows.length === 0 && <p className="muted">{t('agenda.empty')}</p>}
      {rows.map(({ d, list, day }) => (
        <section
          key={d}
          className={[
            d === props.today ? 'today' : '',
            // Listed for mùng 1 alone: gone when lunar dates are hidden.
            !list.length && !day?.labels.length ? 'lunar-only' : '',
          ].join(' ')}
        >
          <button
            type="button"
            className="agenda-date"
            onClick={() => props.onSelectDate(d, 'day')}
          >
            <strong>{parts(d).d}</strong>
            <span>{WEEKDAYS_LONG[weekday(d) - 1]}</span>
          </button>
          <div className="agenda-items">
            <h3>
              {formatDate(d)}
              {day && (
                <span
                  className={isKeyDay(day) ? 'lunar key' : 'lunar'}
                  title={lunarLong(day)}
                >
                  {' '}
                  {isKeyDay(day) && day.lunarDay === 1 ? 'ÂL ' : ''}
                  {isKeyDay(day)
                    ? lunarShort(day)
                    : `${day.lunarDay}/${day.lunarMonth}`}
                </span>
              )}
            </h3>
            <div className="markers">
              <Markers day={day} />
            </div>
            {list.map((item) => (
              <button
                type="button"
                key={item.key}
                className={`row ${rsvpClass(item)}`}
                data-event={item.title}
                style={paint(item)}
                onClick={() => props.onOpen(item)}
              >
                <time>{dayLabel(item, d)}</time>
                <span>{item.title}</span>
                {item.occ.answer && (
                  <em className={`answer ${item.occ.answer}`}>
                    {t(`answer.${item.occ.answer}`)}
                  </em>
                )}
              </button>
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}
