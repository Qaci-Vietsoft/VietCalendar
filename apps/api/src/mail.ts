import nodemailer from 'nodemailer';
import type { Pool } from 'pg';
import type { S } from './store.js';
type Message = {
  body: S['EventInput'];
  uid: string;
  organizer: string;
  sequence: number;
  method: 'REQUEST' | 'CANCEL';
  key?: string;
  following?: boolean;
  token?: string;
  manage?: string;
};
export const escapeText = (value: string) =>
  value
    .replaceAll('\\', '\\\\')
    .replace(/\r\n|\r|\n/g, '\\n')
    .replace(/[,;]/g, '\\$&');
export type Reminder = {
  subject: string;
  text: string;
  eventId: string;
  instanceKey: string;
  startAt: string;
  minutes: number;
  userId: string;
};
export const stamp = (s: string) =>
  new Date(s)
    .toISOString()
    .replace(/[-:]/g, '')
    .replace(/\.\d{3}/, '');
export function folded(line: string) {
  const parts = [''];
  for (const ch of line) {
    if (Buffer.byteLength(parts.at(-1)! + ch) > 75) parts.push(' ');
    parts[parts.length - 1] += ch;
  }
  return parts.join('\r\n');
}
function calendar(m: Message, email: string) {
  const w = m.body.when;
  const lines = [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//VietCalendar//EN',
    'METHOD:' + m.method,
    'BEGIN:VEVENT',
    'UID:' + m.uid,
    'SEQUENCE:' + m.sequence,
    'DTSTAMP:' + stamp(new Date().toISOString()),
    'ORGANIZER:mailto:' + m.organizer,
    'ATTENDEE:mailto:' + email,
  ];
  if ('start' in w)
    lines.push('DTSTART:' + stamp(w.start), 'DTEND:' + stamp(w.end));
  else
    lines.push(
      'DTSTART;VALUE=DATE:' + w.startDate.replaceAll('-', ''),
      'DTEND;VALUE=DATE:' + w.endDate.replaceAll('-', ''),
    );
  if (m.key) {
    const range = m.following ? ';RANGE=THISANDFUTURE' : '';
    const recurrence = m.key.includes('T')
      ? ':' + stamp(m.key)
      : ';VALUE=DATE:' + m.key.replaceAll('-', '');
    lines.push('RECURRENCE-ID' + range + recurrence);
  } else if (m.body.repeat && 'rrule' in m.body.repeat)
    lines.push('RRULE:' + m.body.repeat.rrule);
  if (m.method === 'CANCEL') lines.push('STATUS:CANCELLED');
  for (const [field, value] of [
    ['SUMMARY', m.body.title],
    ['LOCATION', m.body.location],
    ['DESCRIPTION', m.body.description],
  ]) {
    if (value) lines.push(field + ':' + escapeText(value));
  }
  lines.push('END:VEVENT', 'END:VCALENDAR', '');
  return lines.map(folded).join('\r\n');
}
export const publicUrl = (path: string) =>
  new URL(path, process.env.PUBLIC_URL ?? 'http://localhost:3000').href;
export function startMailer(pool: Pool) {
  const smtp = nodemailer.createTransport({
    host: process.env.SMTP_HOST ?? '127.0.0.1',
    port: Number(process.env.SMTP_PORT ?? 1025),
    secure: false,
    connectionTimeout: 5000,
    socketTimeout: 10000,
  });
  let pending: Promise<void> | undefined;
  async function deliver() {
    const db = await pool.connect();
    try {
      await db.query('BEGIN');
      const row = (
        await db.query(
          'SELECT * FROM invitation_outbox WHERE next_attempt<=now() ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED',
        )
      ).rows[0];
      if (row) {
        const m: Message = row.payload;
        const reminder: Reminder | undefined = row.payload.reminder;
        try {
          if (reminder)
            await smtp.sendMail({
              from: 'VietCalendar <no-reply@vietcalendar.local>',
              to: row.recipient,
              subject: reminder.subject,
              text: reminder.text,
            });
          else {
            const url = m.token
              ? publicUrl('/invites/' + m.token)
              : m.manage
                ? publicUrl('/bookings/' + m.manage)
                : '';
            await smtp.sendMail({
              from: m.organizer,
              to: row.recipient,
              subject: m.body.title,
              text: [m.method, m.body.title, url].filter(Boolean).join('\n'),
              icalEvent: {
                method: m.method,
                content: calendar(m, row.recipient),
                filename: 'event.ics',
              },
            });
          }
        } catch {
          await db.query(
            "UPDATE invitation_outbox SET attempts=attempts+1,next_attempt=now()+interval '5 seconds'*least(attempts+1,60) WHERE id=$1",
            [row.id],
          );
          await db.query('COMMIT');
          return;
        }
        await db.query('DELETE FROM invitation_outbox WHERE id=$1', [row.id]);
      }
      await db.query('COMMIT');
    } catch (e) {
      await db.query('ROLLBACK');
      throw e;
    } finally {
      db.release();
    }
  }
  const timer = setInterval(() => {
    pending ??= deliver()
      .catch((e) => console.error('Outbox unavailable', e.message))
      .finally(() => {
        pending = undefined;
      });
  }, 500);
  timer.unref();
  return async () => {
    clearInterval(timer);
    await pending;
    smtp.close();
  };
}
