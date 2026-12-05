import { useLayoutEffect, useRef, useState } from 'react';
import type { CSSProperties, PointerEvent } from 'react';
import { dismissed } from '../components/Popover';
import { lunarLong } from '../lib/lunarText';
import {
  diffDays,
  formatDate,
  formatTime,
  parts,
  weekday,
  wallMs,
  fromUTC,
  toUTC,
} from '../lib/date';
import { layoutColumns } from '../lib/layout';
import { noDelta } from '../lib/when';
import { dateAt, useDrag } from '../components/useDrag';
import { WEEKDAYS, t } from '../i18n';
import { DayChip } from './DayChip';
import { usePending } from './usePending';
import { Lunar, Markers } from './DayLabel';
import {
  eventKeys,
  itemLabel,
  move,
  onDay,
  paint,
  preview,
  rsvpClass,
} from './model';
import type { Item, ViewProps } from './model';

export const HOUR = 48;
const HOURS = Array.from({ length: 24 }, (_, h) => h);

/** "GMT+7", as the mockup labels the hour gutter. */
const zoneLabel = (timeZone: string, date: string) =>
  new Intl.DateTimeFormat('en-US', { timeZone, timeZoneName: 'shortOffset' })
    .formatToParts(new Date(`${date}T12:00:00Z`))
    .find((p) => p.type === 'timeZoneName')?.value ?? '';

const snap = (minutes: number) =>
  Math.max(0, Math.min(1440, Math.round(minutes / 15) * 15));

function pointAt(x: number, y: number) {
  const column = dateAt(x, y);
  if (!column?.classList.contains('day-col')) return null;
  const minutes = ((y - column.getBoundingClientRect().top) / HOUR) * 60;
  return { date: column.dataset.date!, minutes };
}

export function TimeGrid(
  props: ViewProps & {
    dates: string[];
    timezone: string;
    /** Scroll position shared by day and week, kept across view switches. */
    scroll: { current: number | null };
  },
) {
  const { dates, today, items, days, timezone, onCreate } = props;
  const [pending, setPending] = usePending();
  const [draft, setDraft] = useState<{
    date: string;
    from: number;
    to: number;
  } | null>(null);
  const scroller = useRef<HTMLDivElement>(null);
  /** The block a pointer is carrying, and where it started. */
  const [lifted, setLifted] = useState<string | null>(null);
  const drag = useDrag();
  const swallowed = useRef(false);
  const shown = items.map((i) => preview(i, pending));
  const original = (key: string) => items.find((i) => i.key === key)!;
  // Items of a day or longer sit in the all-day strip.
  const banner = (i: Item) =>
    i.allDay ||
    diffDays(i.lastDate, i.startDate) * 1440 + i.endMinutes - i.startMinutes >=
      1440;
  const wall = wallMs(Date.now(), timezone);
  const nowMinutes = (wall - toUTC(fromUTC(wall))) / 60_000;

  // Opens an hour before now; later visits return to where one left off.
  useLayoutEffect(() => {
    scroller.current!.scrollTop =
      props.scroll.current ?? Math.max(0, ((nowMinutes - 60) / 60) * HOUR);
  }, []);

  const startCreate = (e: PointerEvent<HTMLDivElement>, date: string) => {
    const top = e.currentTarget.getBoundingClientRect().top;
    const anchor = Math.floor(((e.clientY - top) / HOUR) * 4) * 15;
    let range = { date, from: anchor, to: Math.min(1440, anchor + 30) };
    const create = () =>
      onCreate({
        startDate: date,
        endDate: date,
        allDay: false,
        startMinutes: range.from,
        endMinutes: range.to,
      });
    drag(e, {
      move: (x, y) => {
        const point = pointAt(x, y);
        if (!point) return;
        const minutes = snap(point.minutes);
        range = {
          date,
          from: Math.min(anchor, minutes),
          to: Math.max(anchor + 15, minutes),
        };
        setDraft(range);
      },
      drop: () => {
        setDraft(null);
        create();
      },
      cancel: () => setDraft(null),
      tap: create,
    });
  };

  const startChange = (
    e: PointerEvent,
    item: Item,
    segmentDate: string,
    resize: boolean,
  ) => {
    if (!item.editable) return e.stopPropagation();
    const column = (e.target as Element).closest<HTMLElement>('.day-col')!;
    const grabbed =
      ((e.clientY - column.getBoundingClientRect().top) / HOUR) * 60;
    let delta = noDelta;
    drag(e, {
      move: (x, y) => {
        const point = pointAt(x, y);
        if (!point) return;
        setLifted(item.key);
        if (resize) {
          const endDays = diffDays(point.date, item.lastDate);
          delta = {
            ...noDelta,
            endDays,
            // Relative to the grab point, so the handle's size does not matter.
            endMinutes: Math.round((point.minutes - grabbed) / 15) * 15,
          };
        } else {
          const minutes = Math.round((point.minutes - grabbed) / 15) * 15;
          delta = move(diffDays(point.date, segmentDate), minutes);
        }
        setPending({ key: item.key, delta });
      },
      drop: () => {
        setLifted(null);
        setPending(null);
        if (Object.values(delta).some(Boolean)) props.onChange(item, delta);
      },
      cancel: () => {
        setLifted(null);
        setPending(null);
      },
    });
  };

  return (
    <div
      className={`time-view cols-${dates.length}`}
      style={{ '--cols': dates.length, '--hour': `${HOUR}px` } as CSSProperties}
    >
      <div className="time-head">
        <div />
        {dates.map((d) => (
          <div
            key={d}
            className={`head-day${d === today ? ' today' : ''}${weekday(d) === 7 ? ' sunday' : ''}`}
          >
            <button
              type="button"
              onClick={() => props.onSelectDate(d, 'day')}
              aria-label={formatDate(d)}
              title={days.get(d) ? lunarLong(days.get(d)!) : undefined}
            >
              <span>{WEEKDAYS[weekday(d) - 1]}</span>
              <strong>{parts(d).d}</strong>
              {dates.length === 1 && days.get(d) ? (
                <span className="lunar-full">{lunarLong(days.get(d)!)}</span>
              ) : (
                <Lunar day={days.get(d)} />
              )}
            </button>
            <div className="markers">
              <Markers day={days.get(d)} />
            </div>
          </div>
        ))}
      </div>
      <div className="all-day">
        <div className="gutter" title={t('event.allDay')}>
          {zoneLabel(props.timezone, dates[0]!)}
        </div>
        {dates.map((d) => (
          <div
            key={d}
            className="all-cell"
            data-date={d}
            onPointerDown={(e) => (swallowed.current = dismissed(e))}
            onClick={() =>
              !swallowed.current &&
              onCreate({
                startDate: d,
                endDate: d,
                allDay: true,
                startMinutes: 540,
                endMinutes: 600,
              })
            }
          >
            {onDay(shown.filter(banner), d).map((item) => (
              <DayChip
                key={item.key}
                item={item}
                original={original(item.key)}
                date={d}
                pending={pending}
                drag={drag}
                setPending={setPending}
                onOpen={props.onOpen}
                onChange={props.onChange}
              />
            ))}
          </div>
        ))}
      </div>
      <div
        className="time-scroll"
        ref={scroller}
        onScroll={(e) => (props.scroll.current = e.currentTarget.scrollTop)}
      >
        <div className="time-body">
          <div className="hours" aria-hidden="true">
            {HOURS.map((h) => (
              <span key={h}>{h > 0 && formatTime(h * 60)}</span>
            ))}
          </div>
          {dates.map((d) => {
            const quick = props.ghost;
            const ghost =
              draft?.date === d
                ? draft
                : !draft && quick && !quick.allDay && quick.startDate === d
                  ? {
                      from: quick.startMinutes,
                      to: quick.endDate === d ? quick.endMinutes : 1440,
                    }
                  : null;
            const segments = onDay(
              shown.filter((i) => !banner(i)),
              d,
            ).map((item) => ({
              item,
              start: d === item.startDate ? item.startMinutes : 0,
              end: d === item.lastDate ? item.endMinutes : 1440,
            }));
            return (
              <div
                key={d}
                className={`day-col${d === today ? ' today' : ''}`}
                data-date={d}
                onPointerDown={(e) => !dismissed(e) && startCreate(e, d)}
              >
                {onDay(
                  items.filter((i) => i.key === lifted && !banner(i)),
                  d,
                ).map((i) => (
                  <div
                    key={`origin-${i.key}`}
                    className="drag-origin"
                    style={{
                      ...paint(i),
                      top:
                        ((d === i.startDate ? i.startMinutes : 0) / 60) * HOUR,
                      height:
                        (((d === i.lastDate ? i.endMinutes : 1440) -
                          (d === i.startDate ? i.startMinutes : 0)) /
                          60) *
                        HOUR,
                    }}
                  />
                ))}
                {layoutColumns(segments).map(({ item: s, column, columns }) => (
                  <div
                    key={s.item.key}
                    className={`block ${s.item.occ.kind}${pending?.key === s.item.key ? ' pending' : ''}${lifted === s.item.key ? ' lifted' : ''}${s.end - s.start <= 45 ? ' short' : ''} ${rsvpClass(s.item)}`}
                    style={
                      {
                        ...paint(s.item),
                        top: (s.start / 60) * HOUR,
                        height: Math.max(
                          20,
                          ((s.end - s.start) / 60) * HOUR - 2,
                        ),
                        left: `calc(${(column / columns) * 100}% + 2px)`,
                        width: `calc(${100 / columns}% - 4px)`,
                      } as CSSProperties
                    }
                    role="button"
                    tabIndex={0}
                    data-event={s.item.title}
                    data-key={s.item.key}
                    aria-label={itemLabel(s.item)}
                    aria-describedby="kbd-hint"
                    onPointerDown={(e) =>
                      startChange(e, original(s.item.key), d, false)
                    }
                    onClick={(e) => {
                      e.stopPropagation();
                      props.onOpen(original(s.item.key));
                    }}
                    onKeyDown={(e) =>
                      eventKeys(
                        e,
                        original(s.item.key),
                        'time',
                        pending,
                        setPending,
                        props,
                      )
                    }
                    onBlur={(e) =>
                      // No related target means the node moved, not that the user left.
                      e.relatedTarget &&
                      pending?.key === s.item.key &&
                      setPending(null)
                    }
                  >
                    <strong>{s.item.title}</strong>
                    <time>
                      {formatTime(s.start)}
                      <span className="until">–{formatTime(s.end)}</span>
                    </time>
                    {pending?.key === s.item.key && (
                      <span className="sr-only" role="status">
                        {t('event.pending', { when: itemLabel(s.item) })}
                      </span>
                    )}
                    {s.item.editable && d === s.item.lastDate && (
                      <i
                        className="resize-y"
                        data-resize={s.item.title}
                        title={t('event.resize')}
                        onPointerDown={(e) =>
                          startChange(e, original(s.item.key), d, true)
                        }
                      />
                    )}
                  </div>
                ))}
                {ghost && (
                  <div
                    className="block draft"
                    style={{
                      top: (ghost.from / 60) * HOUR,
                      height: ((ghost.to - ghost.from) / 60) * HOUR,
                      left: 2,
                      right: 2,
                    }}
                  >
                    <time>
                      {formatTime(ghost.from)}–{formatTime(ghost.to)}
                    </time>
                  </div>
                )}
                {d === today && (
                  <div
                    className="now"
                    style={{ top: (nowMinutes / 60) * HOUR }}
                  />
                )}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
