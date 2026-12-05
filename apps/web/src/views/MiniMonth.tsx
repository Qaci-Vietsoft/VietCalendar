import { formatDate, monthGrid, parts } from '../lib/date';
import { WEEKDAYS } from '../i18n';
import { isKeyDay, lunarLong } from '../lib/lunarText';
import type { Day } from '../lib/types';
import { Lunar } from './DayLabel';

export function MiniMonth(props: {
  month: string;
  selected: string;
  today: string;
  days: Map<string, Day>;
  title: string;
  onSelect: (date: string) => void;
}) {
  return (
    <div className="mini" aria-label={props.title}>
      <h3>{props.title}</h3>
      <div className="mini-grid">
        {WEEKDAYS.map((w) => (
          <span className="weekday" key={w}>
            {w}
          </span>
        ))}
        {monthGrid(props.month).map((d) => {
          if (parts(d).m !== parts(props.month).m) return <span key={d} />;
          // Hidden by the grid's lunar choice, but always there on hover.
          const day = props.days.get(d);
          return (
            <button
              type="button"
              key={d}
              data-date={d}
              aria-label={[formatDate(d), ...(day?.labels ?? [])].join(', ')}
              title={
                [...(day?.labels ?? []), ...(day ? [lunarLong(day)] : [])].join(
                  ', ',
                ) || undefined
              }
              className={[
                d === props.today ? 'today' : '',
                d === props.selected ? 'selected' : '',
                day?.labels.length ? 'has-holiday' : '',
                day && isKeyDay(day) ? 'lunar-key' : '',
              ].join(' ')}
              onClick={() => props.onSelect(d)}
            >
              <span>{parts(d).d}</span>
              <Lunar day={day} />
            </button>
          );
        })}
      </div>
    </div>
  );
}
