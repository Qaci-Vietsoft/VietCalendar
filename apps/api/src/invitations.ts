import { randomBytes } from 'node:crypto';
import { validateEvent } from '@vietcalendar/shared/time';
import { access, error, type DB, type S } from './store.js';

export async function invitation(
  db: DB,
  path: string,
  id: string,
  input: unknown,
  email?: string,
) {
  const publicLink = path.startsWith('/invites/');
  const guest = (
    await db.query(
      `SELECT a.*,e.body,u.email AS organizer FROM attendee a JOIN event e ON e.id=a.event_id JOIN app_user u ON u.id=e.organizer_id WHERE ${publicLink ? "(a.event_id,a.email) IN (SELECT event_id,email FROM invitation_link WHERE digest=digest($1,'sha256'))" : 'event_id=$1 AND a.email=$2'}`,
      publicLink ? [id] : [id, email],
    )
  ).rows[0];
  if (!guest) error(404, 'Invitation unavailable');
  if (path.endsWith('/rsvp') && input) {
    const { answer, note } = input as S['Response'];
    await db.query(
      'UPDATE attendee SET answer=$3,note=$4 WHERE event_id=$1 AND email=$2',
      [guest.event_id, guest.email, answer, note],
    );
    Object.assign(guest, { answer, note });
  } else if (path.endsWith('/proposal')) {
    validateEvent({ ...guest.body, when: input, repeat: undefined });
    await db.query(
      'UPDATE attendee SET proposal=$3 WHERE event_id=$1 AND email=$2',
      [guest.event_id, guest.email, input],
    );
    return;
  }
  return {
    title: guest.body.title,
    when: guest.body.when,
    location: guest.body.location,
    organizer: guest.organizer,
    proposal: guest.proposal ?? undefined,
    answer: guest.answer,
    note: guest.note,
  };
}
export async function attendees(db: DB, id: string, user: string) {
  const event = (
    await db.query('SELECT organizer_id,calendar_id FROM event WHERE id=$1', [
      id,
    ])
  ).rows[0];
  if (!event) error(404, 'Event unavailable');
  if (event.organizer_id !== user)
    await access(db, user, event.calendar_id, 'edit');
  return (
    await db.query(
      "SELECT jsonb_strip_nulls(jsonb_build_object('email',email,'answer',answer,'note',note,'proposal',proposal)) AS attendee FROM attendee WHERE event_id=$1 ORDER BY email",
      [id],
    )
  ).rows.map((r) => r.attendee);
}
export async function notifyGuests(
  db: DB,
  id: string,
  body: S['EventInput'],
  cancel = false,
  key?: string,
  following = false,
) {
  const event = (
    await db.query(
      'UPDATE event SET sequence=sequence+1 FROM app_user u WHERE event.id=$1 AND event.organizer_id=u.id RETURNING uid,sequence,event.body AS old_body,u.email AS organizer',
      [id],
    )
  ).rows[0];
  const previous = (
    await db.query<{ email: string }>(
      'SELECT email FROM attendee WHERE event_id=$1',
      [id],
    )
  ).rows.map((r) => r.email);
  const current = body.guests.map((g) => g.email.toLowerCase());
  if (key && current.slice().sort().join() !== previous.slice().sort().join())
    error(422, 'Change guests for the whole series');
  for (const email of new Set([...previous, ...current])) {
    const removed = cancel || !current.includes(email);
    const token = randomBytes(32).toString('hex');
    // Keep earlier links valid until the recipient is removed. Store a fresh link
    // for updates in a separate digest row so already delivered invitations work.
    if (!removed) {
      await db.query(
        'INSERT INTO attendee(event_id,email) VALUES($1,$2) ON CONFLICT DO NOTHING',
        [id, email],
      );
      await db.query(
        "INSERT INTO invitation_link VALUES(digest($1,'sha256'),$2,$3)",
        [token, id, email],
      );
    } else if (!key)
      await db.query('DELETE FROM attendee WHERE event_id=$1 AND email=$2', [
        id,
        email,
      ]);
    // Discard obsolete undelivered revisions for this recipient and occurrence.
    await db.query(
      "DELETE FROM invitation_outbox WHERE recipient=$1 AND payload->>'uid'=$2 AND (payload->>'key' IS NOT DISTINCT FROM $3 OR $4)",
      [email, event.uid, key ?? null, removed && !key],
    );
    await db.query(
      'INSERT INTO invitation_outbox(recipient,payload) VALUES($1,$2)',
      [
        email,
        {
          uid: event.uid,
          sequence: event.sequence,
          organizer: event.organizer,
          body: removed && !cancel ? event.old_body : body,
          method: removed ? 'CANCEL' : 'REQUEST',
          key,
          following,
          token: removed ? undefined : token,
        },
      ],
    );
  }
}
