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
      'migrations/005_resources_schedules.sql',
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

async function session(id: string) {
  const r = await request('POST', '/auth/login', {
    email: id + '@vietcalendar.local',
    password: 'VietCalendarDemo',
  });
  return 'vc_session=' + r.cookies[0].value;
}
const meeting = (calendarId: string, start: string, end: string) => ({
  calendarId,
  title: 'Room ' + start,
  kind: 'event',
  busy: true,
  guests: [],
  reminders: [],
  resourceIds: ['room-sen'],
  when: { start, end, timezone: 'UTC' },
});

test('concurrent room reservations and failed series edits keep reservations', async () => {
  const linh = await session('linh'),
    minh = await session('minh');
  const resources = (
    await request('GET', '/resources', undefined, minh)
  ).json();
  expect(resources).toContainEqual({
    id: 'room-sen',
    calendarId: 'room-sen-calendar',
    name: 'Phòng Sen',
    kind: 'room',
    capacity: 8,
    floor: '3',
    equipment: ['tv', 'whiteboard', 'video'],
  });
  const at = (h: number) =>
    `2026-06-01T${String(h).padStart(2, '0')}:00:00.000Z`;
  const race = await Promise.all([
    request('POST', '/events', meeting('admin-personal', at(8), at(9))),
    request('POST', '/events', meeting('linh-personal', at(8), at(9)), linh),
  ]);
  expect(race.map((r) => r.statusCode).sort(), race[0].body).toEqual([
    200, 409,
  ]);
  const winner = race.find((r) => r.statusCode === 200)!.json();
  // Adjacent reservations are allowed.
  expect(
    (await request('POST', '/events', meeting('admin-personal', at(9), at(10))))
      .statusCode,
  ).toBe(200);
  const series = {
    ...meeting('linh-personal', at(12), at(13)),
    repeat: { rrule: 'FREQ=DAILY;COUNT=3' },
  };
  const created = await request('POST', '/events', series, linh);
  expect(created.statusCode, created.body).toBe(200);
  const blocker = meeting(
    'admin-personal',
    '2026-06-03T15:00:00.000Z',
    '2026-06-03T16:00:00.000Z',
  );
  expect((await request('POST', '/events', blocker)).statusCode).toBe(200);
  const moved = await request(
    'PUT',
    '/events/' + created.json().id + '?scope=all',
    {
      ...series,
      when: {
        ...series.when,
        start: '2026-06-01T15:00:00.000Z',
        end: '2026-06-01T16:00:00.000Z',
      },
    },
    linh,
  );
  expect(moved.statusCode).toBe(409);
  const input = {
    range: { start: at(0), end: '2026-06-04T00:00:00.000Z' },
    durationMinutes: 60,
    userIds: [],
    resourceIds: ['room-sen'],
  };
  expect((await request('POST', '/availability', input, minh)).json()).toEqual([
    {
      subjectId: 'room-sen',
      intervals: [
        { start: at(8), end: at(10) },
        { start: at(12), end: at(13) },
        { start: '2026-06-02T12:00:00.000Z', end: '2026-06-02T13:00:00.000Z' },
        { start: '2026-06-03T12:00:00.000Z', end: '2026-06-03T13:00:00.000Z' },
        { start: '2026-06-03T15:00:00.000Z', end: '2026-06-03T16:00:00.000Z' },
      ],
    },
  ]);
  const unbounded = await request('POST', '/events', {
    ...meeting(
      'admin-personal',
      '2026-07-01T00:00:00Z',
      '2026-07-01T01:00:00Z',
    ),
    repeat: { rrule: 'FREQ=WEEKLY' },
  });
  expect(unbounded.statusCode).toBe(422);
  const view = await request(
    'GET',
    `/occurrences?calendarIds=room-sen-calendar&start=${at(0)}&end=${at(23)}`,
    undefined,
    minh,
  );
  expect(view.json().map((o: { title: string }) => o.title)).toEqual([
    'Bận',
    'Bận',
  ]);
  expect(
    (
      await request(
        'DELETE',
        '/events/' + winner.id + '?scope=all',
        undefined,
        winner.calendarId === 'linh-personal' ? linh : cookie,
      )
    ).statusCode,
  ).toBe(204);
  expect(
    (
      await request(
        'POST',
        '/events',
        meeting('linh-personal', at(8), at(9)),
        linh,
      )
    ).statusCode,
  ).toBe(200);
});

test('public bookings race, respect buffers and cap, and keep the old slot on failed reschedule', async () => {
  const linh = await session('linh');
  const schedule = {
    title: 'Hỏi đáp',
    slug: 'hoi-dap',
    calendarId: 'linh-personal',
    timezone: 'Asia/Ho_Chi_Minh',
    windows: [{ weekday: 1, start: '09:00', end: '11:00' }],
    durationMinutes: 30,
    bufferBefore: 15,
    bufferAfter: 15,
    maxPerDay: 2,
    enabled: true,
  };
  const created = await request('POST', '/schedules', schedule, linh);
  expect(created.statusCode, created.body).toBe(200);
  expect((await request('POST', '/schedules', schedule, linh)).statusCode).toBe(
    409,
  );
  expect((await request('GET', '/schedules', undefined, linh)).json()).toEqual([
    { ...schedule, id: created.json().id },
  ]);
  expect(
    (await request('GET', '/public/hoi-dap', undefined, '')).json(),
  ).toEqual({
    title: 'Hỏi đáp',
    timezone: 'Asia/Ho_Chi_Minh',
    durationMinutes: 30,
  });
  const local = (hm: string) =>
    new Date(`2027-03-15T${hm}:00+07:00`).toISOString();
  const slots = async () =>
    (
      await request(
        'GET',
        `/public/hoi-dap/slots?start=${local('00:00')}&end=${local('23:59')}`,
        undefined,
        '',
      )
    )
      .json()
      .map((r: { start: string }) => r.start);
  expect(await slots()).toEqual(
    ['09:00', '09:15', '09:30', '09:45', '10:00', '10:15', '10:30'].map(local),
  );
  const guest = (name: string, start: string) => ({
    name,
    email: name + '@guest.test',
    start,
  });
  const race = await Promise.all(
    ['an', 'binh'].map((n) =>
      request('POST', '/public/hoi-dap/bookings', guest(n, local('09:00')), ''),
    ),
  );
  expect(race.map((r) => r.statusCode).sort()).toEqual([200, 409]);
  const first = race.find((r) => r.statusCode === 200)!.json();
  expect(first).toMatchObject({
    title: 'Hỏi đáp',
    status: 'confirmed',
    slug: 'hoi-dap',
  });
  const token = (b: { manageUrl: string }) =>
    '/bookings/' + b.manageUrl.split('/bookings/')[1];
  expect(await slots()).toEqual(
    ['09:45', '10:00', '10:15', '10:30'].map(local),
  );
  const second = await request(
    'POST',
    '/public/hoi-dap/bookings',
    guest('chi', local('10:30')),
    '',
  );
  expect(second.statusCode, second.body).toBe(200);
  expect(await slots()).toEqual([]);
  expect(
    (
      await request(
        'POST',
        '/public/hoi-dap/bookings',
        guest('dung', local('10:00')),
        '',
      )
    ).statusCode,
  ).toBe(409);
  const failed = await request(
    'PUT',
    token(first),
    { start: local('10:15') },
    '',
  );
  expect(failed.statusCode).toBe(409);
  const managed = (await request('GET', token(first), undefined, '')).json();
  expect(managed.when.start).toBe(local('09:00'));
  expect(managed.slug).toBe('hoi-dap');
  const host = await request(
    'GET',
    `/occurrences?calendarIds=linh-personal&start=${local('00:00')}&end=${local('23:59')}`,
    undefined,
    linh,
  );
  expect(
    host.json().map((o: { when: { start: string } }) => o.when.start),
  ).toEqual([local('09:00'), local('10:30')]);
  expect(
    (await request('DELETE', token(second.json()), undefined, '')).statusCode,
  ).toBe(204);
  expect(await slots()).toEqual(
    ['09:45', '10:00', '10:15', '10:30'].map(local),
  );
  const moved = await request(
    'PUT',
    token(first),
    { start: local('10:30') },
    '',
  );
  expect(moved.statusCode, moved.body).toBe(200);
  expect(await slots()).toEqual(
    ['09:00', '09:15', '09:30', '09:45'].map(local),
  );
  expect(
    (await request('GET', token(second.json()), undefined, '')).json().status,
  ).toBe('cancelled');
  expect(
    (await request('GET', '/bookings/' + 'a'.repeat(64), undefined, ''))
      .statusCode,
  ).toBe(404);
});

test('personal contacts stay private and group guests collapse duplicates', async () => {
  const linh = await session('linh');
  const contact = await request('POST', '/contacts', {
    name: 'Bác Tư',
    email: 'BacTu@Example.test',
  });
  expect(contact.json()).toMatchObject({
    name: 'Bác Tư',
    email: 'bactu@example.test',
  });
  expect(
    (
      await request('POST', '/contacts', {
        name: 'Dup',
        email: 'bactu@example.test',
      })
    ).statusCode,
  ).toBe(409);
  expect((await request('GET', '/contacts?search=tư')).json()).toEqual([
    contact.json(),
  ]);
  expect(
    (await request('GET', '/contacts?search=bactu', undefined, linh)).json(),
  ).toEqual([]);
  const path = '/contacts/' + contact.json().id;
  expect(
    (await request('PUT', path, { name: 'X', email: 'x@example.test' }, linh))
      .statusCode,
  ).toBe(404);
  expect((await request('DELETE', path, undefined, linh)).statusCode).toBe(404);
  const people = (
    await request('GET', '/directory/people?search=vận hành')
  ).json();
  expect(people.map((p: { id: string }) => p.id).sort()).toEqual([
    'admin',
    'linh',
  ]);
  const group = (
    await request('GET', '/directory/groups?search=đồng')
  ).json()[0];
  const everyone = (await request('GET', '/directory/people')).json();
  const emails = group.memberIds.map(
    (id: string) => everyone.find((p: { id: string }) => p.id === id).email,
  );
  const event = await request('POST', '/events', {
    ...meeting(
      'admin-personal',
      '2026-08-01T01:00:00Z',
      '2026-08-01T02:00:00Z',
    ),
    resourceIds: [],
    guests: [
      ...emails,
      'LINH@vietcalendar.local',
      'bactu@example.test',
      'BacTu@example.test',
    ].map((email) => ({ email })),
  });
  expect(event.statusCode, event.body).toBe(200);
  expect(
    (await request('GET', '/events/' + event.json().id + '/attendees'))
      .json()
      .map((a: { email: string }) => a.email),
  ).toEqual([
    'bactu@example.test',
    'linh@vietcalendar.local',
    'minh@vietcalendar.local',
  ]);
  expect((await request('DELETE', path)).statusCode).toBe(204);
});
