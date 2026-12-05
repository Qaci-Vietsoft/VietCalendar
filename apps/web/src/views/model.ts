import type { CSSProperties, KeyboardEvent } from 'react';
import { inkOn } from '../lib/color';
import { addDays, zoned } from '../lib/date';
import { isAllDay } from '../lib/types';
import type { Calendar, Day, Occurrence } from '../lib/types';
import { noDelta } from '../lib/when';
import type { Delta } from '../lib/when';
import { t } from '../i18n';
import { formatDate, formatTime } from '../lib/date';

/** An occurrence placed on the viewer's grid. */
export interface Item {
  key: string;
  occ: Occurrence;
  title: string;
  color: string;
  editable: boolean;
  allDay: boolean;
  startDate: string;
  /** Last day that shows the item (inclusive). */
  lastDate: string;
  startMinutes: number;
  endMinutes: number;
  /** A colleague's block laid over the grid; `busy` has no event behind it. */
  person?: { name: string; busy: boolean };
}

export interface ViewProps {
  date: string;
  today: string;
  items: Item[];
  days: Map<string, Day>;
  onOpen: (item: Item) => void;
  onChange: (item: Item, delta: Delta) => void;
  onCreate: (draft: Draft) => void;
  onSelectDate: (date: string, view?: 'day') => void;
  /** The time being typed in the quick-create popover. */
  ghost?: Draft | null;
}

export interface Draft {
  startDate: string;
  endDate: string;
  allDay: boolean;
  startMinutes: number;
  endMinutes: number;
}

export function toItem(
  occ: Occurrence,
  calendar: Calendar | undefined,
  viewZone: string,
): Item {
  const base = {
    key: `${occ.eventId}|${occ.instanceKey}`,
    occ,
    title: occ.title || t('event.untitled'),
    color: calendar?.color ?? '#64748b',
    // An invitation is answered, never moved, by its guest.
    editable:
      !occ.answer &&
      (calendar?.effectiveRole === 'edit' ||
        calendar?.effectiveRole === 'manage'),
  };
  if (isAllDay(occ.when))
    return {
      ...base,
      allDay: true,
      startDate: occ.when.startDate,
      lastDate: addDays(occ.when.endDate, -1),
      startMinutes: 0,
      endMinutes: 1440,
    };
  const start = zoned(occ.when.start, viewZone);
  const end = zoned(occ.when.end, viewZone);
  // An event ending exactly at midnight does not spill onto the next day.
  const spill = end.minutes === 0 && end.date > start.date;
  return {
    ...base,
    allDay: false,
    startDate: start.date,
    lastDate: spill ? addDays(end.date, -1) : end.date,
    startMinutes: start.minutes,
    endMinutes: spill ? 1440 : end.minutes,
  };
}

export const onDay = (items: Item[], date: string) =>
  items
    .filter((i) => i.startDate <= date && i.lastDate >= date)
    .sort(
      (a, b) =>
        Number(b.allDay) - Number(a.allDay) ||
        a.startDate.localeCompare(b.startDate) ||
        a.startMinutes - b.startMinutes,
    );

export const timeLabel = (item: Item) =>
  item.allDay
    ? t('event.allDay')
    : `${formatTime(item.startMinutes)}–${formatTime(item.endMinutes)}`;

/** What one day of a list says: a trip starts, goes on, then ends. */
export function dayLabel(item: Item, date: string) {
  if (item.allDay || item.startDate === item.lastDate) return timeLabel(item);
  if (date === item.startDate)
    return t('event.from', { time: formatTime(item.startMinutes) });
  if (date === item.lastDate)
    return t('event.until', { time: formatTime(item.endMinutes) });
  return t('event.allDay');
}

export const itemLabel = (item: Item) =>
  `${item.title}, ${formatDate(item.startDate)}, ${timeLabel(item)}` +
  (item.person ? `, ${item.person.name}` : '') +
  (item.occ.answer ? `, ${t(`answer.${item.occ.answer}`)}` : '');

export const rsvpClass = (item: Item) =>
  [
    item.occ.answer ? `rsvp-${item.occ.answer}` : '',
    item.person?.busy ? 'busy-block' : '',
  ]
    .filter(Boolean)
    .join(' ');

/** The CSS variables a chip is painted with. */
export const paint = (item: Item) =>
  ({ '--c': item.color, '--on': inkOn(item.color) }) as CSSProperties;

const add = (a: Delta, b: Partial<Delta>): Delta => ({
  startDays: a.startDays + (b.startDays ?? 0),
  startMinutes: a.startMinutes + (b.startMinutes ?? 0),
  endDays: a.endDays + (b.endDays ?? 0),
  endMinutes: a.endMinutes + (b.endMinutes ?? 0),
});
export const move = (days: number, minutes = 0): Delta => ({
  startDays: days,
  endDays: days,
  startMinutes: minutes,
  endMinutes: minutes,
});

export interface Pending {
  key: string;
  delta: Delta;
}

/** Keyboard equivalent of drag: arrows preview, Enter saves, Esc cancels. */
export function eventKeys(
  e: KeyboardEvent,
  item: Item,
  grid: 'time' | 'days',
  pending: Pending | null,
  setPending: (p: Pending | null) => void,
  props: Pick<ViewProps, 'onOpen' | 'onChange'>,
) {
  const mine = pending?.key === item.key ? pending : null;
  if (e.key === 'Enter' || e.key === ' ') {
    e.preventDefault();
    if (mine) {
      props.onChange(item, mine.delta);
      setPending(null);
    } else props.onOpen(item);
    return;
  }
  if (e.key === 'Escape') return setPending(null);
  const dir = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  }[e.key];
  if (!dir || !item.editable) return;
  e.preventDefault();
  e.stopPropagation();
  const [x, y] = dir as [number, number];
  let step: Partial<Delta>;
  if (grid === 'time')
    step = e.shiftKey ? { endDays: x, endMinutes: y * 15 } : move(x, y * 15);
  else step = e.shiftKey ? { endDays: x + y * 7 } : move(x + y * 7);
  setPending({ key: item.key, delta: add(mine?.delta ?? noDelta, step) });
}

/** The item as it would look after a pending change. */
export function preview(item: Item, pending: Pending | null): Item {
  if (pending?.key !== item.key) return item;
  const d = pending.delta;
  const startDate = addDays(item.startDate, d.startDays);
  let lastDate = addDays(item.lastDate, d.endDays);
  if (lastDate < startDate) lastDate = startDate;
  const startMinutes = item.allDay ? 0 : item.startMinutes + d.startMinutes;
  const endMinutes = item.allDay
    ? 1440
    : Math.max(
        item.endMinutes + d.endMinutes,
        lastDate === startDate ? startMinutes + 15 : 0,
      );
  return { ...item, startDate, lastDate, startMinutes, endMinutes };
}
