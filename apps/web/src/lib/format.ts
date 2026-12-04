import { WEEKDAYS_LONG, t } from '../i18n';
import { addDays, formatDate, formatTime, weekday, zoned } from './date';
import { isAllDay } from './types';
import type { When } from './types';

const day = (date: string) =>
  `${WEEKDAYS_LONG[weekday(date) - 1]}, ${formatDate(date)}`;

/** A value as read on a clock in `timeZone`. All-day spans have no zone. */
export function formatWhen(when: When, timeZone: string) {
  if (isAllDay(when)) {
    const last = addDays(when.endDate, -1);
    const span =
      last === when.startDate
        ? day(when.startDate)
        : `${day(when.startDate)} – ${day(last)}`;
    return `${span} · ${t('event.allDay')}`;
  }
  const start = zoned(when.start, timeZone);
  const end = zoned(when.end, timeZone);
  const from = formatTime(start.minutes);
  const to = formatTime(end.minutes);
  return start.date === end.date
    ? `${day(start.date)}, ${from}–${to}`
    : `${day(start.date)} ${from} – ${day(end.date)} ${to}`;
}

/** Lower case without Vietnamese diacritics, for typing "binh" to find "Bình". */
export const fold = (text: string) =>
  text
    .normalize('NFD')
    .replace(/\p{Diacritic}/gu, '')
    .toLowerCase()
    .replaceAll('đ', 'd');

/** The browser's zone; some still report Vietnam by its old alias. */
export function localZone() {
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  return !zone || zone === 'Asia/Saigon' ? 'Asia/Ho_Chi_Minh' : zone;
}

export const isEmail = (text: string) => /^[^\s@,;]+@[^\s@,;]+$/.test(text);
