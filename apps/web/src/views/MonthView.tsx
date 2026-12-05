import { useEffect, useState } from 'react';
import type { CSSProperties } from 'react';
import { formatDate, monthGrid, parts, weekday } from '../lib/date';
import { dateAt, useDrag } from '../components/useDrag';
import { dismissed } from '../components/Popover';
import { lunarLong, lunarSpoken } from '../lib/lunarText';
import { WEEKDAYS, WEEKDAYS_LONG, t } from '../i18n';
import { DayChip } from './DayChip';
import { usePending } from './usePending';
import { Lunar, Markers } from './DayLabel';
import { dayLabel, onDay, paint, preview, rsvpClass } from './model';
import type { ViewProps } from './model';

const VISIBLE = 3;
const narrow = () => window.matchMedia?.('(max-width: 720px)').matches ?? false;
const touch = () => window.matchMedia?.('(hover: none)').matches ?? false;

export function MonthView(props: ViewProps) {
  const { date, today, items, days, onCreate, onSelectDate } = props;
  const [pending, setPending] = usePending();
  const [selection, setSelection] = useState<[string, string] | null>(null);
  const drag = useDrag();
  // The day whose number was tapped; any press elsewhere puts the tip away.
  const [tip, setTip] = useState<string | null>(null);
  useEffect(() => {
    if (!tip) return;
    const away = (e: Event) => {
      if (!(e.target as Element).closest?.(`[data-date="${tip}"] .num`))
        setTip(null);
    };
    window.addEventListener('pointerdown', away, true);
    return () => window.removeEventListener('pointerdown', away, true);
  }, [tip]);
  const tapped = tip ? days.get(tip) : undefined;
  const shown = items.map((i) => preview(i, pending));
  const selected = onDay(shown, date);

  const startSelect = (e: React.PointerEvent, from: string) => {
    let range: [string, string] = [from, from];
    const create = () =>
      onCreate({
        startDate: range[0],
        endDate: range[1],
        allDay: true,
        startMinutes: 540,
        endMinutes: 600,
      });
    drag(e, {
      move: (x, y) => {
        const to = dateAt(x, y)?.dataset.date ?? from;
        range = from < to ? [from, to] : [to, from];
        setSelection(range);
      },
      drop: () => {
        setSelection(null);
        create();
      },
      cancel: () => setSelection(null),
      tap: () => (narrow() ? onSelectDate(from) : create()),
    });
  };

  return (
    <div className="month">
      <div className="month-grid" role="grid">
        {WEEKDAYS.map((w) => (
          <div className="weekday" key={w} role="columnheader">
            {w}
          </div>
        ))}
        {monthGrid(date).map((d) => {
          const list = onDay(shown, d);
          const day = days.get(d);
          return (
            <div
              key={d}
              role="gridcell"
              data-date={d}
              className={[
                'cell',
                parts(d).m === parts(date).m ? '' : 'outside',
                d === today ? 'today' : '',
                d === date ? 'selected' : '',
                weekday(d) === 7 ? 'sunday' : '',
                day?.labels.length ? 'has-holiday' : '',
                (selection && d >= selection[0] && d <= selection[1]) ||
                (props.ghost &&
                  d >= props.ghost.startDate &&
                  d <= props.ghost.endDate)
                  ? 'range'
                  : '',
              ].join(' ')}
              title={day ? lunarLong(day) : undefined}
              onPointerDown={(e) => !dismissed(e) && startSelect(e, d)}
            >
              <div className="cell-head">
                <button
                  type="button"
                  className="num"
                  aria-label={`${WEEKDAYS_LONG[weekday(d) - 1]} ${formatDate(d)}`}
                  onPointerDown={(e) => e.stopPropagation()}
                  onClick={() => {
                    // Touch: the first tap tells the lunar date, the next opens.
                    if (touch() && tip !== d) {
                      setTip(d);
                      onSelectDate(d);
                    } else
                      onSelectDate(
                        d,
                        narrow() && d !== date ? undefined : 'day',
                      );
                  }}
                >
                  {parts(d).d === 1 ? `1 thg ${parts(d).m}` : parts(d).d}
                </button>
                <Lunar day={day} />
                <button
                  type="button"
                  className="cell-add"
                  aria-label={t('event.createAt', { date: formatDate(d) })}
                  onPointerDown={(e) => e.stopPropagation()}
                  onClick={() =>
                    onCreate({
                      startDate: d,
                      endDate: d,
                      allDay: false,
                      startMinutes: 540,
                      endMinutes: 600,
                    })
                  }
                >
                  +
                </button>
              </div>
              <div className="markers">
                <Markers day={day} />
              </div>
              <div className="chips">
                {list.slice(0, VISIBLE).map((item) => (
                  <DayChip
                    key={item.key}
                    item={item}
                    original={items.find((i) => i.key === item.key)!}
                    date={d}
                    pending={pending}
                    drag={drag}
                    setPending={setPending}
                    onOpen={props.onOpen}
                    onChange={props.onChange}
                  />
                ))}
                {list.length > VISIBLE && (
                  <button
                    type="button"
                    className="more"
                    onPointerDown={(e) => e.stopPropagation()}
                    onClick={() => onSelectDate(d, 'day')}
                  >
                    {t('event.more', { count: list.length - VISIBLE })}
                  </button>
                )}
              </div>
              <div className="dots" aria-hidden="true">
                {list.slice(0, 4).map((i) => (
                  <i key={i.key} style={{ '--c': i.color } as CSSProperties} />
                ))}
              </div>
            </div>
          );
        })}
      </div>
      {tip && tapped && (
        <div className="lunar-tip" role="status">
          {formatDate(tip)} · {lunarSpoken(tapped)}
        </div>
      )}
      <section className="day-list" aria-label={formatDate(date)}>
        <h3>
          {WEEKDAYS_LONG[weekday(date) - 1]}, {formatDate(date)}
        </h3>
        <div className="markers">
          <Markers day={days.get(date)} />
        </div>
        {selected.length === 0 && <p className="muted">{t('agenda.empty')}</p>}
        {selected.map((item) => (
          <button
            type="button"
            key={item.key}
            className={`row ${rsvpClass(item)}`}
            style={paint(item)}
            onClick={() => props.onOpen(items.find((i) => i.key === item.key)!)}
          >
            <time>{dayLabel(item, date)}</time>
            <span>{item.title}</span>
          </button>
        ))}
        <button
          type="button"
          className="ghost"
          onClick={() =>
            onCreate({
              startDate: date,
              endDate: date,
              allDay: false,
              startMinutes: 540,
              endMinutes: 600,
            })
          }
        >
          + {t('event.new')}
        </button>
      </section>
    </div>
  );
}
