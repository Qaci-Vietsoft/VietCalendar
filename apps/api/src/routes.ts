import { readFileSync } from 'node:fs';
import { randomBytes, createHash } from 'node:crypto';
import { parse } from 'yaml';
import { Pool } from 'pg';
import type { FastifyInstance, HTTPMethods, FastifyReply } from 'fastify';
import { almanacDay } from '@vietcalendar/shared/lunar';
import { access, calendars, error, type DB, type S } from './store.js';
import { eventRoute, occurrences } from './events.js';
import { invitation, attendees } from './invitations.js';
import { availability } from './availability.js';
import { startMailer } from './mail.js';
import { startAlarms } from './alarms.js';
import { notifications, tasks } from './tasks.js';
import { exportCalendar, importCalendar } from './ics.js';
import { contacts } from './contacts.js';
import { listResources } from './resources.js';
import { book, manageBooking, publicSchedule, schedules } from './schedules.js';
interface Operation {
  parameters?: {
    in: string;
    name: string;
    required: boolean;
    schema: object;
  }[];
  requestBody?: { content: { 'application/json': { schema: object } } };
  responses: Record<
    string,
    { content?: { 'application/json': { schema: object } } }
  >;
}
const spec = parse(
  readFileSync(
    new URL('../../../docs/api-contract.yaml', import.meta.url),
    'utf8',
  ),
);
const userFields =
  'id,name,email,department_id AS "departmentId",CASE WHEN admin THEN \'admin\' ELSE \'member\' END AS "orgRole"';
const hash = (token: string) => createHash('sha256').update(token).digest();
async function login(db: DB, reply: FastifyReply, user: S['User']) {
  const token = randomBytes(32).toString('hex');
  await db.query('INSERT INTO session(token,user_id) VALUES($1,$2)', [
    hash(token),
    user.id,
  ]);
  reply.header(
    'set-cookie',
    `vc_session=${token}; Path=/; HttpOnly; SameSite=Lax; Max-Age=1209600`,
  );
  if (user.departmentId == null) delete user.departmentId;
  return user;
}
type Query = {
  scope?: string;
  instanceKey?: string;
  calendarIds: string[];
  start: string;
  end: string;
  search?: string;
};
async function dispatch(
  db: DB,
  reply: FastifyReply,
  path: string,
  m: string,
  id: string,
  query: Query,
  input: unknown,
  token: string,
) {
  if (path === '/auth/register' || path === '/auth/login') {
    const { name, email, password } = input as S['Register'];
    if (!email.trim() || !password) error(422, 'Email and password required');
    const args = [email.trim().toLowerCase(), password];
    const digest = "encode(digest($2,'sha256'),'hex')";
    if (path.endsWith('register')) {
      if (!name.trim()) error(422, 'Name required');
      const { rows } = await db.query(
        `INSERT INTO app_user(email,password_hash,name) VALUES($1,crypt(${digest},gen_salt('bf',10)),$3) RETURNING ${userFields}`,
        [...args, name],
      );
      await db.query(
        "INSERT INTO calendar(owner_id,name,color,org_default,is_primary) VALUES($1,'Lịch cá nhân','#226844','busy',true)",
        [rows[0].id],
      );
      return login(db, reply, rows[0]);
    }
    const { rows } = await db.query(
      `SELECT ${userFields} FROM app_user WHERE email=$1 AND password_hash=crypt(${digest},password_hash)`,
      args,
    );
    if (!rows.length) error(401, 'Invalid credentials');
    return login(db, reply, rows[0]);
  }
  if (path.startsWith('/public/')) {
    reply.header('cache-control', 'no-store');
    if (path.endsWith('/bookings'))
      return book(db, id, input as S['BookingInput']);
    return publicSchedule(db, id, path.endsWith('/slots') ? query : undefined);
  }
  if (path.startsWith('/bookings/')) {
    reply.header('cache-control', 'no-store');
    return manageBooking(db, m, id, input as { start: string });
  }
  if (path.startsWith('/invites/')) {
    reply.header('cache-control', 'no-store');
    return invitation(db, path, id, input);
  }
  const user = (
    await db.query(
      `SELECT ${userFields},settings,org_id FROM app_user JOIN session ON user_id=id WHERE token=$1 AND expires>now()`,
      [hash(token)],
    )
  ).rows[0];
  if (!user) error(401, 'Sign in required');
  if (path === '/auth/logout') {
    await db.query('DELETE FROM session WHERE token=$1', [hash(token)]);
    reply.header(
      'set-cookie',
      'vc_session=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0',
    );
    return;
  }
  if (path === '/me') {
    if (user.departmentId == null) delete user.departmentId;
    return user;
  }
  if (path === '/directory/people') {
    const { rows } = await db.query(
      `SELECT ${userFields} FROM app_user
       WHERE org_id = $1 AND (strpos(lower(name), lower($2)) > 0 OR strpos(lower(email), lower($2)) > 0
         OR EXISTS(SELECT FROM department d WHERE d.id = department_id AND strpos(lower(d.name), lower($2)) > 0))
       ORDER BY name,id`,
      [user.org_id, query.search?.trim() ?? ''],
    );
    return rows.map((person) => {
      if (person.departmentId == null) delete person.departmentId;
      return person;
    });
  }
  if (path === '/directory/groups') {
    const { rows } = await db.query(
      `SELECT g.id,g.name,ARRAY(
         SELECT u.id FROM group_member m JOIN app_user u ON u.id=m.user_id
         WHERE m.group_id=g.id AND u.org_id=g.org_id ORDER BY u.id
       ) AS "memberIds" FROM org_group g
       WHERE g.org_id=$1 AND strpos(lower(g.name), lower($2)) > 0 ORDER BY g.name,g.id`,
      [user.org_id, query.search?.trim() ?? ''],
    );
    return rows;
  }
  if (path === '/me/settings') {
    if (m === 'GET') return user.settings;
    const s = input as S['Settings'];
    new Intl.DateTimeFormat(s.locale, { timeZone: s.timezone });
    for (const w of s.workingHours) {
      if (
        ![w.start, w.end].every((t) => /^([01]\d|2[0-3]):[0-5]\d$/.test(t)) ||
        w.end <= w.start
      )
        error(422, 'Invalid working hours');
    }
    await db.query('UPDATE app_user SET settings=$2 WHERE id=$1', [user.id, s]);
    return s;
  }
  if (path === '/calendars/{id}/export') {
    await access(db, user.id, id, 'details');
    reply
      .type('text/calendar; charset=utf-8')
      .header('content-disposition', `attachment; filename="${id}.ics"`);
    return exportCalendar(db, id);
  }
  if (path === '/calendars/{id}/import') {
    await access(db, user.id, id, 'edit');
    return importCalendar(
      db,
      user.id,
      id,
      input as string,
      user.settings.timezone,
    );
  }
  if (path.startsWith('/tasks'))
    return tasks(db, user.id, m, id, input as S['TaskInput']);
  if (path.startsWith('/notifications'))
    return notifications(db, user.id, m, id);
  if (path.startsWith('/calendars')) {
    if (!id && m === 'GET')
      return (await calendars(db, user.id)).filter(
        (c) => c.effectiveRole !== 'none',
      );
    const c = id ? await access(db, user.id, id, 'manage') : undefined;
    if (path.endsWith('/acl')) {
      if (m === 'GET')
        return (
          await db.query(
            'SELECT principal_type AS "principalType",principal_id AS "principalId",role FROM calendar_grant WHERE calendar_id=$1 ORDER BY principal_type,principal_id',
            [id],
          )
        ).rows;
      await db.query('DELETE FROM calendar_grant WHERE calendar_id=$1', [id]);
      for (const g of input as S['Grant'][]) {
        const table = g.principalType === 'user' ? 'app_user' : 'org_group';
        const result = await db.query(
          `INSERT INTO calendar_grant SELECT $1,$2,id,$4 FROM ${table} WHERE id=$3`,
          [id, g.principalType, g.principalId, g.role],
        );
        if (!result.rowCount) error(422, 'Unknown principal');
      }
      return;
    }
    if (m === 'DELETE') {
      if (c!.ownerId !== user.id || c!.primary)
        error(403, 'Calendar protected');
      await db.query('DELETE FROM calendar WHERE id=$1', [id]);
      return;
    }
    const body = input as S['CalendarInput'];
    const args = [body.name, body.color, body.orgDefault];
    if (id)
      await db.query(
        'UPDATE calendar SET name=$1,color=$2,org_default=$3 WHERE id=$4',
        [...args, id],
      );
    else
      id = (
        await db.query(
          'INSERT INTO calendar(name,color,org_default,owner_id) VALUES($1,$2,$3,$4) RETURNING id',
          [...args, user.id],
        )
      ).rows[0].id;
    return (await calendars(db, user.id)).find((c) => c.id === id);
  }
  if (path.startsWith('/contacts'))
    return contacts(
      db,
      user.id,
      m,
      id,
      input as S['ContactInput'],
      query.search,
    );
  if (path === '/resources') return listResources(db, user.org_id);
  if (path.startsWith('/schedules'))
    return schedules(db, user.id, m, id, input as S['ScheduleInput']);
  if (path === '/availability' || path === '/suggestions')
    return availability(
      db,
      user.id,
      user.org_id,
      input as S['AvailabilityInput'],
      path === '/suggestions',
    );
  if (path === '/directory/departments')
    return (
      await db.query(
        'SELECT id,name FROM department WHERE org_id=$1 AND strpos(lower(name),lower($2))>0 ORDER BY name,id',
        [user.org_id, query.search?.trim() ?? ''],
      )
    ).rows;
  if (path.endsWith('/attendees')) return attendees(db, id, user.id);
  if (path.endsWith('/rsvp') || path.endsWith('/proposal'))
    return invitation(db, path, id, input, user.email);
  if (path.startsWith('/events'))
    return eventRoute(
      db,
      user.id,
      m,
      id,
      input as S['EventInput'],
      query.scope,
      query.instanceKey,
    );
  if (path === '/occurrences')
    return occurrences(
      db,
      user.id,
      query.calendarIds,
      Date.parse(query.start),
      Date.parse(query.end),
      query.search,
    );
  if (path === '/almanac') {
    const start = Date.parse(query.start),
      end = Date.parse(query.end);
    if (
      end <= start ||
      end - start > 366 * 86400000 ||
      query.start < '1900-01-01' ||
      query.end > '2100-01-01'
    )
      error(422, 'Unsupported almanac range');
    const changes = new Map(
      (
        await db.query(
          'SELECT date,label FROM day_adjustment WHERE date >= $1 AND date < $2',
          [query.start, query.end],
        )
      ).rows.map((r) => [r.date, r.label]),
    );
    const days = [];
    for (let t = start; t < end; t += 86400000) {
      const day = almanacDay(
        new Date(t).toISOString().slice(0, 10),
        user.settings.showSolarTerms,
        user.settings.showAuspicious,
      );
      if (changes.has(day.date)) day.labels.push(changes.get(day.date));
      days.push(day);
    }
    return days;
  }
  if (m === 'GET')
    return (await db.query('SELECT * FROM day_adjustment ORDER BY date')).rows;
  if (user.orgRole !== 'admin') error(403, 'Administrator required');
  const a = input as S['AdjustmentInput'];
  const result =
    m === 'DELETE'
      ? await db.query('DELETE FROM day_adjustment WHERE id=$1', [id])
      : id
        ? await db.query(
            'UPDATE day_adjustment SET date=$1,kind=$2,label=$3 WHERE id=$4 RETURNING *',
            [a.date, a.kind, a.label, id],
          )
        : await db.query(
            'INSERT INTO day_adjustment(date,kind,label) VALUES($1,$2,$3) RETURNING *',
            [a.date, a.kind, a.label],
          );
  if (!result.rowCount) error(404, 'Adjustment unavailable');
  return result.rows[0];
}
export function registerApi(app: FastifyInstance) {
  const pool = new Pool({
    connectionString:
      process.env.DATABASE_URL ??
      'postgresql://vietcalendar:vietcalendar@127.0.0.1:5432/vietcalendar',
  });
  const stopMailer = startMailer(pool);
  const stopAlarms = startAlarms(pool);
  app.addContentTypeParser(
    'text/calendar',
    { parseAs: 'string', bodyLimit: 5 * 1024 * 1024 },
    (_req, body, done) => done(null, body),
  );
  app.addHook('onClose', async () => {
    await stopAlarms();
    await stopMailer();
    await pool.end();
  });
  app.addSchema({
    $id: 'contract',
    definitions: JSON.parse(
      JSON.stringify(spec.components.schemas).replaceAll(
        '#/components/schemas/',
        'contract#/definitions/',
      ),
    ),
  });
  app.setErrorHandler(
    (err: Error & { code?: string; statusCode?: number }, req, reply) => {
      const status =
        err.statusCode ??
        (err instanceof RangeError
          ? 422
          : err.code === '23505' || err.code === '23P01'
            ? 409
            : 500);
      reply.removeHeader('set-cookie');
      if (status === 500) req.log.error(err);
      reply.code(status).send({
        code: 'HTTP_' + status,
        message:
          status === 500
            ? 'Internal error'
            : err.code === '23505'
              ? 'Already exists'
              : err.code === '23P01'
                ? 'Time already reserved'
                : err.message,
      });
    },
  );
  for (const [path, methods] of Object.entries(
    spec.paths as Record<string, Record<string, Operation>>,
  )) {
    if (
      !/^\/(auth\/\w+|me(\/settings)?|calendars(\/\{id\}(\/(acl|import|export))?)?|events(\/\{id\}(\/(attendees|rsvp|proposal))?)?|availability|suggestions|invites\/\{token\}(\/(proposal|rsvp))?|occurrences|almanac|directory\/(people|groups|departments)|adjustments(\/\{id\})?|contacts(\/\{id\})?|resources|schedules(\/\{id\})?|public\/\{slug\}(\/(slots|bookings))?|bookings\/\{token\}|tasks(\/\{id\})?|notifications(\/\{id\}\/read)?)$/.test(
        path,
      )
    )
      continue;
    for (const [method, op] of Object.entries(methods)) {
      const m = method.toUpperCase() as HTTPMethods;
      const params = (op.parameters ?? []).filter((p) => p.in === 'query');
      const schema = {
        querystring: {
          type: 'object',
          additionalProperties: false,
          properties: Object.fromEntries(params.map((p) => [p.name, p.schema])),
          required: params.filter((p) => p.required).map((p) => p.name),
        },
        body: op.requestBody?.content['application/json']?.schema,
        response: op.responses['200']?.content?.['application/json']
          ? { 200: op.responses['200'].content['application/json'].schema }
          : undefined,
      };
      app.route({
        method: m,
        url: '/api/v1' + path.replace(/\{(?:id|token|slug)\}/, ':id'),
        schema: JSON.parse(
          JSON.stringify(schema).replaceAll(
            '#/components/schemas/',
            'contract#/definitions/',
          ),
        ),
        preValidation: async (req) => {
          const query = req.query as { calendarIds?: string | string[] };
          if (path === '/occurrences' && typeof query.calendarIds === 'string')
            query.calendarIds = [query.calendarIds];
        },
        handler: async (req, reply) => {
          if (
            m !== 'GET' &&
            req.headers.origin &&
            req.headers.origin !== req.protocol + '://' + req.host
          )
            error(403, 'Cross-origin write rejected');
          const db = await pool.connect();
          try {
            await db.query(
              m === 'GET'
                ? 'BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY'
                : 'BEGIN',
            );
            if (m !== 'GET')
              await db.query('SELECT pg_advisory_xact_lock(1341614676)');
            const token =
              req.headers.cookie?.match(
                /(?:^|;\s*)vc_session=([a-f0-9]{64})(?:;|$)/,
              )?.[1] ?? '';
            const data = await dispatch(
              db,
              reply,
              path,
              m,
              (req.params as { id: string }).id,
              req.query as Query,
              req.body,
              token,
            );
            await db.query('COMMIT');
            return op.responses['204'] ? reply.code(204).send() : data;
          } catch (e) {
            await db.query('ROLLBACK');
            throw e;
          } finally {
            db.release();
          }
        },
      });
    }
  }
}
