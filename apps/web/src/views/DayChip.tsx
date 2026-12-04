import type { CSSProperties, PointerEvent } from 'react';
import { diffDays, formatTime } from '../lib/date';
import { t } from '../i18n';
import { dateAt } from '../components/useDrag';
import type { useDrag } from '../components/useDrag';
import { noDelta } from '../lib/when';
import { eventKeys, itemLabel, move, rsvpClass } from './model';
import type { Item, Pending, ViewProps } from './model';

/** An event pill on a day-based grid (month cells and the all-day row). */
export function DayChip(
  props: Pick<ViewProps, 'onOpen' | 'onChange'> & {
    item: Item;
    original: Item;
    date: string;
    pending: Pending | null;
    /** Owned by the grid: a chip unmounts while it is being dragged. */
    drag: ReturnType<typeof useDrag>;
    setPending: (p: Pending | null) => void;
  },
) {
  const { item, original, date, pending, setPending, drag } = props;
  const first = date === item.startDate;
  const last = date === item.lastDate;

  const start = (e: PointerEvent, resize: boolean) => {
    if (!original.editable) return e.stopPropagation();
    // Handlers outlive this chip, so the delta lives in a closure.
    let delta = noDelta;
    drag(e, {
      move: (x, y) => {
        const target = dateAt(x, y)?.dataset.date;
        if (!target) return;
        const days = diffDays(target, resize ? original.lastDate : date);
        delta = resize
          ? {
              ...noDelta,
              endDays: Math.max(
                days,
                diffDays(original.startDate, original.lastDate),
              ),
            }
          : move(days);
        setPending({ key: original.key, delta });
      },
      drop: () => {
        setPending(null);
        if (delta.startDays || delta.endDays) props.onChange(original, delta);
      },
      cancel: () => setPending(null),
    });
  };

  return (
    <div
      className={[
        'chip',
        item.allDay || item.startDate !== item.lastDate ? 'solid' : 'timed',
        first ? '' : 'cont-left',
        last ? '' : 'cont-right',
        pending?.key === item.key ? 'pending' : '',
        item.occ.kind,
        rsvpClass(item),
      ].join(' ')}
      style={{ '--c': item.color } as CSSProperties}
      role="button"
      tabIndex={0}
      data-event={item.title}
      data-key={original.key}
      aria-label={itemLabel(item)}
      aria-describedby="kbd-hint"
      onPointerDown={(e) => start(e, false)}
      onClick={(e) => {
        e.stopPropagation();
        props.onOpen(original);
      }}
      onKeyDown={(e) =>
        eventKeys(e, original, 'days', pending, setPending, props)
      }
      onBlur={(e) =>
        // No related target means the node moved, not that the user left.
        e.relatedTarget && pending?.key === original.key && setPending(null)
      }
    >
      {!item.allDay && first && <time>{formatTime(item.startMinutes)}</time>}
      <span>{item.title}</span>
      {item.allDay && last && original.editable && (
        <i
          className="resize-x"
          data-resize={item.title}
          title={t('event.resize')}
          onPointerDown={(e) => start(e, true)}
          onClick={(e) => e.stopPropagation()}
        />
      )}
      {pending?.key === item.key && (
        <span className="sr-only" role="status">
          {t('event.pending', { when: itemLabel(item) })}
        </span>
      )}
    </div>
  );
}
