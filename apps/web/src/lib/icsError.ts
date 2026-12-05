import { t } from '../i18n';
import type { MessageKey } from '../i18n';

const REASONS: [RegExp, MessageKey][] = [
  [/^Not an iCalendar file/, 'ics.err.notCalendar'],
  [/^(Malformed line|Unbalanced|Unterminated|Nested VEVENT)/, 'ics.err.broken'],
  [
    /^(Invalid (date|date-time|duration)|Missing DTSTART|DTEND)/,
    'ics.err.date',
  ],
  [/^(Invalid|Unsupported)( multiple)? (RRULE|lunar)/, 'ics.err.repeat'],
  [/^(Exception|Recurrence override|Unsupported RANGE)/, 'ics.err.exception'],
  [/^Duplicate UID/, 'ics.err.duplicate'],
  [/^End must follow start/, 'event.badRange'],
];

/** The server explains refused imports in English, sometimes after a UID. */
export function icsReason(message: string) {
  const named = /^(\S+): (.*)$/.exec(message);
  const uid = named && !/^Malformed/.test(message) ? named[1] : undefined;
  const text = uid ? named![2]! : message;
  const found = REASONS.find(([pattern]) => pattern.test(text));
  const reason = t(found?.[1] ?? 'ics.err.other');
  return uid ? t('ics.err.in', { reason, uid }) : reason;
}
