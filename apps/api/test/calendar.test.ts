import { mkdtemp, readFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { beforeAll, afterAll, test, expect } from 'vitest';
import EmbeddedPostgres from 'embedded-postgres';
import type { HTTPMethods } from 'fastify';
import { buildApp } from '../src/app.js';
let pg: EmbeddedPostgres, app: ReturnType<typeof buildApp>, cookie: string;
beforeAll(async () => {
  const databaseDir = await mkdtemp(join(tmpdir(), 'vc-test-'));
  const port = 20000 + Math.floor(Math.random() * 35000);
  pg = new EmbeddedPostgres({
    databaseDir,
    port,
    autoRehydrateSymlinks: true,
    persistent: false,
    onLog: () => {},
  });
  await pg.initialise();
  await pg.start();
  process.env.DATABASE_URL = `postgresql://postgres:password@127.0.0.1:${port}/postgres`;
  const db = pg.getPgClient();
  await db.connect();
  try {
    for (const f of [
      'migrations/002_calendar.sql',
      'migrations/003_group_name.sql',
      'migrations/004_invitations.sql',
      'seed.sql',
      'seed.sql',
    ])
      await db.query(
        await readFile(new URL('../' + f, import.meta.url), 'utf8'),
      );
    await db.query(`
      INSERT INTO organization VALUES ('outside', 'Outside');
      INSERT INTO app_user(id,org_id,name,email,password_hash)
      VALUES ('outside-minh','outside','Minh','minh@outside.test','disabled');
      INSERT INTO org_group(id,org_id,name) VALUES ('outside-group','outside','Đồng nghiệp');
      INSERT INTO group_member VALUES ('colleagues','outside-minh');
    `);
  } finally {
    await db.end();
  }
  app = buildApp();
  const login = await request('POST', '/auth/login', {
    email: 'admin@vietcalendar.local',
    password: 'VietCalendarDemo',
  });
  cookie = login.cookies[0].name + '=' + login.cookies[0].value;
}, 30000);
afterAll(async () => {
  await app?.close();
  await pg?.stop();
});
function request(
  method: HTTPMethods,
  path: string,
  payload?: object,
  session = cookie,
) {
  return app.inject({
    method,
    url: '/api/v1' + path,
    payload,
    headers: session ? { cookie: session } : {},
  });
}
test('moved and cancelled occurrences, following split and complete deletion', async () => {
  const when = (day: number) => ({
    startDate: '2026-01-' + String(day).padStart(2, '0'),
    endDate: '2026-01-' + String(day + 1).padStart(2, '0'),
    timezone: 'Asia/Ho_Chi_Minh',
  });
  const body = {
    when: when(1),
    calendarId: 'admin-personal',
    title: 'Test',
    kind: 'event',
    busy: true,
    guests: [],
    reminders: [],
    resourceIds: [],
    repeat: { rrule: 'FREQ=DAILY;COUNT=6' },
  };
  const created = await request('POST', '/events', body);
  expect(created.statusCode, created.body).toBe(200);
  const path = '/events/' + created.json().id;
  async function edit(day: number, to: number, scope: string) {
    const r = await request(
      'PUT',
      path + '?scope=' + scope + '&instanceKey=' + when(day).startDate,
      { ...body, when: when(to) },
    );
    expect(r.statusCode, r.body).toBe(200);
    return r.json().id;
  }
  await edit(1, 15, 'this');
  await request('DELETE', path + '?scope=this&instanceKey=2026-01-02');
  await edit(5, 18, 'this');
  const split = await edit(4, 8, 'following');
  const list = await request(
    'GET',
    '/occurrences?calendarIds=admin-personal&start=2025-12-31T00:00:00Z&end=2026-01-20T00:00:00Z',
  );
  expect(
    list.json().map((o: { instanceKey: string }) => o.instanceKey),
  ).toEqual([3, 8, 10, 1, 9].map((d) => when(d).startDate));
  expect(
    (await request('GET', path + '?instanceKey=2026-01-01')).json().when,
  ).toEqual(when(15));
  const other = await request('POST', '/auth/login', {
    email: 'minh@vietcalendar.local',
    password: 'VietCalendarDemo',
  });
  const foreign = 'vc_session=' + other.cookies[0].value;
  expect((await request('GET', path, undefined, foreign)).statusCode).toBe(403);
  expect((await request('GET', path, undefined, '')).statusCode).toBe(401);
  expect(
    (await request('DELETE', '/events/' + split + '?scope=all')).statusCode,
  ).toBe(204);
});

test('registration, immediate ACL revocation, preferences and admin adjustments', async () => {
  const member = await request('POST', '/auth/register', {
    name: 'Mai',
    email: 'mai@example.test',
    password: 'local-demo',
  });
  expect(member.statusCode, member.body).toBe(200);
  const account = 'vc_session=' + member.cookies[0].value;
  const personal = (await request('GET', '/calendars', undefined, account))
    .json()
    .find((c: { ownerId: string }) => c.ownerId === member.json().id);
  expect(personal.effectiveRole).toBe('manage');
  const created = await request('POST', '/calendars', {
    name: 'Private',
    orgDefault: 'none',
    color: '#ab3412',
  });
  const path = '/calendars/' + created.json().id;
  expect(
    (
      await request('PUT', path + '/acl', [
        {
          principalType: 'user',
          principalId: member.json().id,
          role: 'manage',
        },
      ])
    ).statusCode,
  ).toBe(204);
  expect(
    (await request('GET', path + '/acl', undefined, account)).statusCode,
  ).toBe(200);
  await request('PUT', path + '/acl', []);
  expect(
    (await request('GET', path + '/acl', undefined, account)).statusCode,
  ).toBe(404);
  const settings = (
    await request('GET', '/me/settings', undefined, account)
  ).json();
  expect(
    (
      await request(
        'PUT',
        '/me/settings',
        { ...settings, showSolarTerms: true, showAuspicious: true },
        account,
      )
    ).statusCode,
  ).toBe(200);
  const change = { date: '2024-02-10', kind: 'dayOff', label: 'Nghỉ bù' };
  expect(
    (await request('POST', '/adjustments', change, account)).statusCode,
  ).toBe(403);
  const record = await request('POST', '/adjustments', change);
  const day = (
    await request(
      'GET',
      '/almanac?start=2024-02-10&end=2024-02-11',
      undefined,
      account,
    )
  ).json()[0];
  expect(day.labels).toEqual(['Tết Nguyên đán', 'Nghỉ bù']);
  expect(day.auspiciousHours).toHaveLength(6);
  expect(
    (await request('DELETE', '/adjustments/' + record.json().id)).statusCode,
  ).toBe(204);
  expect(
    (await request('POST', '/auth/logout', undefined, account)).statusCode,
  ).toBe(204);
  expect((await request('GET', '/me', undefined, account)).statusCode).toBe(
    401,
  );
});

test('sharing directory searches organization people and groups', async () => {
  for (const route of ['/directory/people', '/directory/groups']) {
    expect((await request('GET', route, undefined, '')).statusCode).toBe(401);
  }
  const people = await request('GET', '/directory/people?search=MINH%40');
  expect(people.json()).toEqual([
    {
      id: 'minh',
      name: 'Minh',
      email: 'minh@vietcalendar.local',
      orgRole: 'member',
      departmentId: 'engineering',
    },
  ]);
  const groups = await request(
    'GET',
    '/directory/groups?search=' + encodeURIComponent('nghiệp'),
  );
  expect(groups.json()).toEqual([
    { id: 'colleagues', name: 'Đồng nghiệp', memberIds: ['linh', 'minh'] },
  ]);
  expect(
    (await request('GET', '/directory/groups?search=unmatched')).json(),
  ).toEqual([]);
});

test('accepted invitations contribute anonymous intervals and cross-zone slots fit adjacent boundaries', async () => {
  async function loginAs(id: string) {
    const r = await request('POST', '/auth/login', {
      email: id + '@vietcalendar.local',
      password: 'VietCalendarDemo',
    });
    return 'vc_session=' + r.cookies[0].value;
  }
  const linh = await loginAs('linh'),
    minh = await loginAs('minh');
  const settings = (
    await request('GET', '/me/settings', undefined, linh)
  ).json();
  await request(
    'PUT',
    '/me/settings',
    {
      ...settings,
      workingHours: [{ weekday: 1, start: '20:00', end: '23:00' }],
    },
    linh,
  );
  const at = (hour: number) => '2026-04-06T' + hour + ':00:00.000Z';
  const when = { start: at(14), end: at(15), timezone: 'UTC' };
  const body = {
    when,
    calendarId: 'admin-personal',
    title: 'Private meeting',
    kind: 'focus',
    busy: true,
    guests: [{ email: 'linh@vietcalendar.local' }],
    reminders: [],
    resourceIds: [],
  };
  const created = await request('POST', '/events', body);
  expect(created.statusCode, created.body).toBe(200);
  const path = '/events/' + created.json().id;
  for (const answer of ['maybe', 'yes', 'yes'])
    expect(
      (await request('PUT', path + '/rsvp', { answer, note: 'OK' }, linh))
        .statusCode,
    ).toBe(204);
  expect(
    (await request('PUT', path + '/proposal', when, linh)).statusCode,
  ).toBe(204);
  expect((await request('GET', path + '/attendees')).json()).toEqual([
    { email: body.guests[0].email, answer: 'yes', note: 'OK', proposal: when },
  ]);
  expect(
    (await request('GET', path + '/attendees', undefined, linh)).statusCode,
  ).toBe(403);
  expect((await request('GET', path, undefined, minh)).statusCode).toBe(403);
  const query = '&start=' + at(12) + '&end=' + at(17);
  expect(
    (
      await request(
        'GET',
        '/occurrences?calendarIds=linh-personal' + query,
        undefined,
        linh,
      )
    ).json()[0],
  ).toMatchObject({ eventId: created.json().id, answer: 'yes' });
  const busy = await request(
    'GET',
    '/occurrences?calendarIds=admin-personal' + query,
    undefined,
    minh,
  );
  expect(busy.json()[0]).toMatchObject({ title: 'Bận', kind: 'event' });
  expect(
    (
      await request(
        'GET',
        '/occurrences?calendarIds=admin-personal' + query + '&search=Private',
        undefined,
        minh,
      )
    ).json(),
  ).toEqual([]);
  const input = {
    range: { start: at(12), end: at(17) },
    durationMinutes: 60,
    userIds: ['minh', 'linh'],
    resourceIds: [],
  };
  expect((await request('POST', '/availability', input, minh)).json()).toEqual([
    { subjectId: 'minh', intervals: [] },
    { subjectId: 'linh', intervals: [{ start: at(14), end: at(15) }] },
  ]);
  expect((await request('POST', '/suggestions', input, minh)).json()).toEqual([
    { start: at(13), end: at(14) },
    { start: at(15), end: at(16) },
  ]);
  const absence = await request(
    'POST',
    '/events',
    {
      ...body,
      calendarId: 'linh-personal',
      title: 'Away',
      kind: 'outOfOffice',
      busy: false,
      guests: [],
      when: { start: at(15), end: at(16), timezone: 'UTC' },
    },
    linh,
  );
  expect(absence.statusCode, absence.body).toBe(200);
  expect((await request('POST', '/suggestions', input, minh)).json()).toEqual([
    { start: at(13), end: at(14) },
  ]);
});
