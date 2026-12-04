import { createHash } from 'node:crypto';
import {
  bounds,
  instanceKey,
  instances,
  validateEvent,
} from '@vietcalendar/shared/time';
import { access, calendars, error, type DB, type S } from './store.js';
import { notifyGuests } from './invitations.js';
import { checkResources, reserve } from './resources.js';
import { invalidateAlarms } from './alarms.js';
type Event = S['EventInput'];
type When = S['When'];
interface Row {
  id: string;
  body: Event;
  stop_key: string | null;
}
async function overrides(db: DB, id: string) {
  const { rows } = await db.query<{
    instance_key: string;
    replacement: Event | null;
  }>('SELECT instance_key,replacement FROM event_exception WHERE event_id=$1', [
    id,
  ]);
  return new Map(rows.map((r) => [r.instance_key, r.replacement]));
}
function original(row: Row, key: string) {
  let match: { when: When; index: number } | undefined;
  const end = Date.parse(key) + 86400000;
  if (!Number.isFinite(end) || (row.stop_key && key >= row.stop_key)) return;
  instances(row.body, end, (when, index) => {
    if (instanceKey(when) === key) {
      match = { when, index };
      return false;
    }
  });
  return match;
}
export async function eventRoute(
  db: DB,
  user: string,
  method: string,
  id: string | undefined,
  body: Event,
  scope?: string,
  key?: string,
) {
  if (method === 'POST' || method === 'PUT') {
    const org = (
      await db.query('SELECT org_id FROM app_user WHERE id=$1', [user])
    ).rows[0].org_id;
    await checkResources(db, org, body.resourceIds);
  }
  const result = await writeEvent(db, user, method, id, body, scope, key);
  if (method !== 'GET')
    for (const touched of new Set([id, result?.id]))
      if (touched) {
        await reserve(db, touched);
        await invalidateAlarms(db, touched);
      }
  return result;
}
async function writeEvent(
  db: DB,
  user: string,
  method: string,
  id: string | undefined,
  body: Event,
  scope?: string,
  key?: string,
) {
  if (method === 'POST' || method === 'PUT') {
    body.guests = Array.from(
      new Map(
        body.guests.map((g) => [
          g.email.toLowerCase(),
          { ...g, email: g.email.toLowerCase() },
        ]),
      ).values(),
    );
    validateEvent(body);
    await access(db, user, body.calendarId, 'edit');
  }
  if (!id) {
    const result = await db.query(
      'INSERT INTO event(calendar_id,organizer_id,body) VALUES($1,$2,$3) RETURNING id',
      [body.calendarId, user, body],
    );
    await notifyGuests(db, result.rows[0].id, body);
    return { ...body, id: result.rows[0].id };
  }
  const row = (
    await db.query<Row>('SELECT id,body,stop_key FROM event WHERE id=$1', [id])
  ).rows[0];
  if (!row) error(404, 'Event unavailable');
  const invited =
    method === 'GET' &&
    (
      await db.query(
        'SELECT 1 FROM attendee a JOIN app_user u USING(email) WHERE a.event_id=$1 AND u.id=$2',
        [id, user],
      )
    ).rowCount;
  if (!invited)
    await access(
      db,
      user,
      row.body.calendarId,
      method === 'GET' ? 'details' : 'edit',
    );
  if (method !== 'GET' && (scope === 'all') !== (key === undefined))
    error(422, 'Invalid edit scope and instance key');
  const selected = key ? original(row, key) : undefined;
  if (key !== undefined && !selected) error(404, 'Occurrence unavailable');
  const exceptions = await overrides(db, id);
  if (method === 'GET') {
    if (!selected) return { ...row.body, id };
    const replacement = exceptions.get(key!);
    if (replacement === null) error(404, 'Cancelled occurrence');
    return { ...(replacement ?? { ...row.body, when: selected.when }), id };
  }
  if (scope === 'this') {
    if (method === 'PUT' && body.calendarId !== row.body.calendarId)
      error(422, 'A single occurrence must stay on its calendar');
    await notifyGuests(
      db,
      id,
      method === 'DELETE'
        ? {
            ...(exceptions.get(key!) ?? row.body),
            when: exceptions.get(key!)?.when ?? selected!.when,
          }
        : body,
      method === 'DELETE',
      key,
    );
    await db.query(
      'INSERT INTO event_exception VALUES($1,$2,$3) ON CONFLICT(event_id,instance_key) DO UPDATE SET replacement=excluded.replacement',
      [id, key, method === 'DELETE' ? null : body],
    );
    return { ...body, id };
  }
  if (scope === 'following' && selected) {
    await notifyGuests(
      db,
      id,
      { ...row.body, when: selected.when },
      true,
      key,
      true,
    );
    await db.query('UPDATE event SET stop_key=$2 WHERE id=$1', [id, key]);
    if (method === 'DELETE') {
      await db.query(
        'DELETE FROM event_exception WHERE event_id=$1 AND instance_key >= $2',
        [id, key],
      );
      return;
    }
    const repeat = body.repeat,
      old = row.body.repeat;
    if (
      repeat &&
      'rrule' in repeat &&
      old &&
      'rrule' in old &&
      old.rrule === repeat.rrule
    ) {
      repeat.rrule = repeat.rrule.replace(
        /COUNT=(\d+)/,
        (_, n) => 'COUNT=' + Math.max(1, Number(n) - selected.index),
      );
    }
    const next: string = (
      await db.query(
        'INSERT INTO event(calendar_id,organizer_id,body,stop_key) SELECT $2,organizer_id,$3,$4 FROM event WHERE id=$1 RETURNING id',
        [id, body.calendarId, body, row.stop_key],
      )
    ).rows[0].id;
    // A split can shift DTSTART. Carry later edits by ordinal in the remainder.
    const pending = new Map<number, Event | null>();
    for (const [oldKey, replacement] of exceptions) {
      if (oldKey < key!) continue;
      const match = original(row, oldKey);
      if (match) pending.set(match.index - selected.index, replacement);
    }
    await db.query(
      'DELETE FROM event_exception WHERE event_id=$1 AND instance_key >= $2',
      [id, key],
    );
    if (pending.size) {
      const moved: [string, Event | null][] = [];
      const last = Math.max(...pending.keys());
      instances(body, Date.parse('9999-12-31'), (when, index) => {
        const newKey = instanceKey(when);
        if (row.stop_key && newKey >= row.stop_key) return false;
        const replacement = pending.get(index);
        if (replacement !== undefined)
          moved.push([
            newKey,
            replacement && { ...replacement, calendarId: body.calendarId },
          ]);
        return index < last;
      });
      for (const [newKey, replacement] of moved)
        await db.query('INSERT INTO event_exception VALUES($1,$2,$3)', [
          next,
          newKey,
          replacement,
        ]);
    }
    await notifyGuests(db, next, body);
    return { ...body, id: next };
  } else if (method === 'DELETE') {
    await notifyGuests(db, id, row.body, true);
    await db.query('DELETE FROM event WHERE id=$1', [id]);
    return;
  } else {
    await notifyGuests(db, id, body);
    await db.query('UPDATE event SET calendar_id=$2,body=$3 WHERE id=$1', [
      id,
      body.calendarId,
      body,
    ]);
  }
  const updated = (await db.query<Row>('SELECT * FROM event WHERE id=$1', [id]))
    .rows[0];
  for (const k of (await overrides(db, id)).keys()) {
    if (!original(updated, k))
      await db.query(
        'DELETE FROM event_exception WHERE event_id=$1 AND instance_key=$2',
        [id, k],
      );
    else
      await db.query(
        "UPDATE event_exception SET replacement=jsonb_set(replacement,'{calendarId}',to_jsonb($3::text)) WHERE event_id=$1 AND instance_key=$2",
        [id, k, body.calendarId],
      );
  }
  return { ...body, id };
}
export async function expand(
  db: DB,
  row: Row,
  end: number,
  add: (event: Event, key: string) => void,
) {
  const exceptions = await overrides(db, row.id);
  instances(row.body, end, (when) => {
    const k = instanceKey(when);
    if (row.stop_key && k >= row.stop_key) return false;
    if (!exceptions.has(k)) add({ ...row.body, when }, k);
  });
  for (const [key, e] of exceptions) if (e) add(e, key);
}
export async function occurrences(
  db: DB,
  user: string,
  ids: string[],
  start: number,
  end: number,
  search?: string,
) {
  if (!(end > start) || end - start > 366 * 86400000)
    error(400, 'Invalid range');
  const out: S['Occurrence'][] = [];
  const roles = new Map(
    (await calendars(db, user)).map((c) => [c.id, c.effectiveRole]),
  );
  for (const calendarId of new Set(ids)) {
    const cal = await access(db, user, calendarId, 'busy');
    const resource: string | undefined = (
      await db.query('SELECT id FROM resource WHERE calendar_id=$1', [
        calendarId,
      ])
    ).rows[0]?.id;
    if (cal.effectiveRole === 'busy' && search) continue;
    const intervals: number[][] = [];
    for (const row of (
      await db.query<
        Row & { answer?: S['Attendee']['answer']; calendar_id: string }
      >(
        `SELECT e.*,a.answer FROM event e LEFT JOIN attendee a ON a.event_id=e.id AND a.email=(SELECT email FROM app_user WHERE id=$2) WHERE calendar_id=$1 OR ($3 AND a.email IS NOT NULL) OR e.id IN (SELECT r.event_id FROM reservation r JOIN resource s ON s.id=r.resource_id WHERE s.calendar_id=$1)`,
        [calendarId, user, cal.primary && cal.ownerId === user],
      )
    ).rows) {
      // Reservations project onto the resource calendar; their details stay
      // limited to viewers of the organizing calendar.
      const projected = resource && row.calendar_id !== calendarId;
      const busy =
        cal.effectiveRole === 'busy' ||
        (projected &&
          !['details', 'edit', 'manage'].includes(
            roles.get(row.calendar_id) ?? 'none',
          ));
      if (busy && search) continue;
      function add(e: Event, key: string) {
        const [a, b] = bounds(e.when);
        if (a >= end || b <= start) return;
        if (projected && !e.resourceIds.includes(resource)) return;
        if (busy) {
          if (e.busy || e.kind === 'outOfOffice')
            intervals.push([Math.max(start, a), Math.min(end, b)]);
          return;
        }
        if (
          search &&
          ![e.title, e.description, e.location].some((v) =>
            v?.toLocaleLowerCase().includes(search.toLocaleLowerCase()),
          )
        )
          return;
        out.push({
          ...(row.answer ? { answer: row.answer } : {}),
          eventId: row.id,
          instanceKey: key,
          calendarId,
          title: e.title,
          kind: e.kind,
          busy: e.busy,
          when: e.when,
        });
      }
      await expand(db, row, end, add);
    }
    const merged: number[][] = [];
    for (const [a, b] of intervals.sort((x, y) => x[0] - y[0])) {
      const last = merged.at(-1);
      if (last && a <= last[1]) last[1] = Math.max(last[1], b);
      else merged.push([a, b]);
    }
    for (const [a, b] of merged) {
      const hash = createHash('sha256')
        .update(JSON.stringify([calendarId, a, b]))
        .digest('hex');
      out.push({
        eventId: hash,
        instanceKey: hash,
        calendarId,
        title: 'Bận',
        kind: 'event',
        busy: true,
        when: {
          start: new Date(a).toISOString(),
          end: new Date(b).toISOString(),
          timezone: 'UTC',
        },
      });
    }
  }
  return out.sort(
    (a, b) =>
      bounds(a.when)[0] - bounds(b.when)[0] ||
      a.instanceKey.localeCompare(b.instanceKey),
  );
}
