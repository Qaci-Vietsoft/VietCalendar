import type { Pool } from 'pg';
import { bounds } from '@vietcalendar/shared/time';
import { expand } from './events.js';
import type { Reminder } from './mail.js';
import type { DB, S } from './store.js';

function describe(e: S['EventInput'], start: number, zone: string) {
  const timed = 'start' in e.when;
  const when = new Intl.DateTimeFormat('vi-VN', {
    timeZone: timed ? zone : e.when.timezone,
    dateStyle: 'full',
    ...(timed ? { timeStyle: 'short' } : {}),
  }).format(new Date(start));
  return `Nhắc lịch: ${e.title} – ${when}`;
}
/**
 * Deliver every reminder whose fire time has passed while its occurrence is
 * still running. Alarms are derived from the current event state, so moved or
 * deleted occurrences never fire their old reminder, and the alarm_sent key
 * makes each reminder appear once per channel.
 */
export async function runAlarms(db: DB, now = Date.now()) {
  const rows = (
    await db.query<{
      id: string;
      body: S['EventInput'];
      stop_key: string | null;
      owner_id: string;
      email: string;
      zone: string;
      most: number;
    }>(
      `SELECT e.id,e.body,e.stop_key,c.owner_id,u.email,u.settings->>'timezone' AS zone,
        greatest((SELECT max((r->>'minutesBefore')::int) FROM jsonb_array_elements(e.body->'reminders') r),
          (SELECT max((r->>'minutesBefore')::int) FROM event_exception x CROSS JOIN jsonb_array_elements(x.replacement->'reminders') r WHERE x.event_id=e.id)) AS most
       FROM event e JOIN calendar c ON c.id=e.calendar_id JOIN app_user u ON u.id=c.owner_id`,
    )
  ).rows.filter((r) => r.most != null);
  for (const row of rows) {
    const due: [S['EventInput'], string, number, S['Reminder']][] = [];
    await expand(db, row, now + row.most * 60000 + 1, (e, key) => {
      const [a, b] = bounds(e.when);
      for (const r of e.reminders)
        if (a - r.minutesBefore * 60000 <= now && now < b)
          due.push([e, key, a, r]);
    });
    for (const [e, key, start, r] of due) {
      const fresh = await db.query(
        'INSERT INTO alarm_sent VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING',
        [
          row.id,
          key,
          new Date(start),
          r.minutesBefore,
          r.channel,
          row.owner_id,
        ],
      );
      if (!fresh.rowCount) continue;
      const message = describe(e, start, row.zone);
      if (r.channel === 'inApp')
        await db.query(
          'INSERT INTO notification(user_id,message,event_id) VALUES($1,$2,$3)',
          [row.owner_id, message, row.id],
        );
      else
        await db.query(
          'INSERT INTO invitation_outbox(recipient,payload) VALUES($1,$2)',
          [
            row.email,
            {
              reminder: {
                subject: message,
                text: message,
                eventId: row.id,
                instanceKey: key,
                startAt: new Date(start).toISOString(),
                minutes: r.minutesBefore,
                userId: row.owner_id,
              } satisfies Reminder,
            },
          ],
        );
    }
  }
  await db.query(
    `WITH due AS (UPDATE task SET reminded=reminder WHERE NOT done AND reminder<=$1 AND reminded IS DISTINCT FROM reminder RETURNING owner_id,title)
     INSERT INTO notification(user_id,message) SELECT owner_id,'Nhắc việc: '||title FROM due`,
    [new Date(now)],
  );
}
/**
 * Withdraw undelivered email reminders of a changed event so the next pass
 * recomputes them from the new revision.
 */
export async function invalidateAlarms(db: DB, eventId: string) {
  await db.query(
    `WITH gone AS (DELETE FROM invitation_outbox WHERE payload->'reminder'->>'eventId'=$1 RETURNING payload->'reminder' AS r)
     DELETE FROM alarm_sent a USING gone WHERE a.event_id=$1 AND a.channel='email' AND a.instance_key=gone.r->>'instanceKey'
       AND a.start_at=(gone.r->>'startAt')::timestamptz AND a.minutes_before=(gone.r->>'minutes')::int AND a.user_id=gone.r->>'userId'`,
    [eventId],
  );
}
export function startAlarms(pool: Pool) {
  let pending: Promise<void> | undefined;
  async function tick() {
    const db = await pool.connect();
    try {
      await db.query('BEGIN');
      await db.query('SELECT pg_advisory_xact_lock(1341614676)');
      await runAlarms(db);
      await db.query('COMMIT');
    } catch (e) {
      await db.query('ROLLBACK');
      throw e;
    } finally {
      db.release();
    }
  }
  const timer = setInterval(() => {
    pending ??= tick()
      .catch((e) => console.error('Alarms unavailable', e.message))
      .finally(() => {
        pending = undefined;
      });
  }, 15000);
  timer.unref();
  return async () => {
    clearInterval(timer);
    await pending;
  };
}
