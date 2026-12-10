/* global URL, process, fetch, console */
import { readFile } from 'node:fs/promises';
import { randomUUID } from 'node:crypto';
import Ajv2020 from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';
import { parse } from 'yaml';

const spec = parse(
  await readFile(new URL('../docs/api-contract.yaml', import.meta.url), 'utf8'),
);
const ajv = new Ajv2020({ strict: false, allErrors: true });
addFormats(ajv);
ajv.addSchema({ $id: 'contract', components: spec.components });
const base = process.env.E2E_BASE_URL ?? 'http://127.0.0.1:3000';
let cookie = '';
let failures = 0;
let replaying = false;
const successes = new Map();
const undocumented = new Set();
async function check(method, path, url = path, body, expected = 200) {
  if (expected < 300 && !replaying)
    successes.set(`${method} ${path}`, [method, path, url, body]);
  const res = await fetch(base + '/api/v1' + url, {
    method: method.toUpperCase(),
    headers: {
      ...(cookie ? { cookie } : {}),
      ...(body === undefined ? {} : { 'content-type': 'application/json' }),
    },
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  });
  if (res.headers.get('set-cookie'))
    cookie = res.headers.get('set-cookie').split(';')[0];
  const text = await res.text();
  const op = spec.paths[path][method];
  let response = op.responses[String(res.status)] ?? op.responses.default;
  if (res.status >= 400 && !op.responses[String(res.status)])
    undocumented.add(`${method.toUpperCase()} ${path} ${res.status}`);
  if (response?.$ref)
    response = spec.components.responses[response.$ref.split('/').at(-1)];
  const schema = response?.content?.['application/json']?.schema;
  const errors = [];
  if (res.status !== expected)
    errors.push(`expected ${expected}, got ${res.status}`);
  if (schema) {
    const validate = ajv.compile({
      ...schema,
      $id: `urn:check:${randomUUID()}`,
      components: spec.components,
    });
    let json;
    try {
      json = JSON.parse(text);
    } catch {
      errors.push('invalid JSON');
    }
    if (json !== undefined && !validate(json))
      errors.push(JSON.stringify(validate.errors));
  } else if (text) errors.push(`unexpected body: ${text}`);
  console.log(
    `${errors.length ? 'FAIL' : 'PASS'} ${method.toUpperCase()} ${path} ${res.status} ${errors.join('; ')}`,
  );
  if (errors.length) failures++;
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}
const password = 'VietCalendarDemo';
const account = () => ({
  name: 'Contract QA',
  email: `contract-${randomUUID()}@example.test`,
  password,
});
const signInAs = async (id) => {
  cookie = '';
  return check('post', '/auth/login', '/auth/login', {
    email: `${id}@vietcalendar.local`,
    password,
  });
};
const expect = (ok, label) => {
  console.log(`${ok ? 'PASS' : 'FAIL'} ${label}`);
  if (!ok) failures++;
};

await check('get', '/me', '/me', undefined, 401);
// OpenSpec Scenario (auth-sessions): Đăng ký tài khoản cục bộ
const owner = account();
await check('post', '/auth/register', '/auth/register', owner);
const ownerCookie = cookie;
await check('post', '/auth/register', '/auth/register', owner, 409);
await check('post', '/auth/register', '/auth/register', { name: 'x' }, 400);
await check(
  'post',
  '/auth/login',
  '/auth/login',
  { email: owner.email, password: 'wrong' },
  401,
);
cookie = ownerCookie;
await check('get', '/me');
// OpenSpec Scenario (auth-sessions): Lưu thiết lập tài khoản
const settings = await check('get', '/me/settings');
await check('put', '/me/settings', '/me/settings', settings);
await check('get', '/directory/people', '/directory/people?search=linh');
await check('get', '/directory/groups');
// OpenSpec Scenario (calendar-sharing): Bảo vệ lịch chính và lịch tài nguyên
const mine = await check('get', '/calendars');
const input = { name: 'Contract QA', color: '#123456', orgDefault: 'none' };
const cal = await check('post', '/calendars', '/calendars', input);
await check('put', '/calendars/{id}', `/calendars/${cal.id}`, {
  ...input,
  name: 'Contract QA updated',
});
const acl = `/calendars/${cal.id}/acl`;
const grant = (principalType, principalId, role) => ({
  principalType,
  principalId,
  role,
});
await check(
  'put',
  '/calendars/{id}/acl',
  acl,
  [grant('user', 'admin', 'details'), grant('group', 'colleagues', 'busy')],
  204,
);
await check('get', '/calendars/{id}/acl', acl);
await check(
  'put',
  '/calendars/{id}/acl',
  acl,
  [grant('user', 'nobody', 'busy')],
  422,
);
await check(
  'delete',
  '/calendars/{id}',
  `/calendars/${mine[0].id}`,
  undefined,
  403,
);

const event = {
  calendarId: cal.id,
  title: 'Contract event',
  description: 'Optional fields',
  location: 'Hà Nội',
  when: {
    start: '2026-03-07T09:00:00-05:00',
    end: '2026-03-07T10:00:00-05:00',
    timezone: 'America/New_York',
  },
  kind: 'event',
  busy: true,
  guests: [{ email: 'guest@example.test', name: 'Guest' }],
  resourceIds: [],
  reminders: [{ channel: 'inApp', minutesBefore: 10 }],
  repeat: { rrule: 'FREQ=DAILY;COUNT=3' },
};
const range = `/occurrences?calendarIds=${cal.id}&start=2026-03-07T00:00:00Z&end=2026-03-11T00:00:00Z`;
const created = await check('post', '/events', '/events', event);
await check('get', '/events/{id}', `/events/${created.id}`);
await check('put', '/events/{id}', `/events/${created.id}?scope=all`, {
  ...event,
  title: 'Changed',
});
const list = await check('get', '/occurrences', range);
expect(list.length === 3, 'series expands to three occurrences');
const key = (i) => encodeURIComponent(list[i].instanceKey);
const one = await check(
  'get',
  '/events/{id}',
  `/events/${created.id}?instanceKey=${key(1)}`,
);
await check(
  'put',
  '/events/{id}',
  `/events/${created.id}?scope=this&instanceKey=${key(1)}`,
  { ...one, id: undefined, title: 'Only this' },
);
await check(
  'delete',
  '/events/{id}',
  `/events/${created.id}?scope=following&instanceKey=${key(2)}`,
  undefined,
  204,
);
await check(
  'delete',
  '/events/{id}',
  `/events/${created.id}?scope=this`,
  undefined,
  422,
);
await check('post', '/events', '/events', { ...event, extra: true }, 400);
await check(
  'post',
  '/events',
  '/events',
  { ...event, when: { ...event.when, timezone: 'Mars/Base' } },
  422,
);
// OpenSpec Scenario (calendar-events): Lưu sự kiện cả ngày
const allDay = await check('post', '/events', '/events', {
  ...event,
  title: 'Giỗ',
  when: {
    startDate: '2026-12-18',
    endDate: '2026-12-19',
    timezone: 'Asia/Ho_Chi_Minh',
  },
  repeat: { frequency: 'yearly', day: 10, month: 11, leapMonth: 'both' },
});
await check('get', '/events/{id}', `/events/${allDay.id}`);
await check(
  'get',
  '/occurrences',
  `/occurrences?calendarIds=${cal.id}&start=2026-12-01T00:00:00Z&end=2027-01-01T00:00:00Z&search=Gi`,
);
await check(
  'get',
  '/occurrences',
  '/occurrences?start=2026-03-07T00:00:00Z&end=2026-03-08T00:00:00Z',
  undefined,
  400,
);
await check(
  'get',
  '/occurrences',
  `/occurrences?calendarIds=${cal.id}&start=2026-03-08T00:00:00Z&end=2026-03-07T00:00:00Z`,
  undefined,
  400,
);
await check('get', '/almanac', '/almanac?start=2025-07-25&end=2025-07-26');
await check(
  'get',
  '/almanac',
  '/almanac?start=2025-07-26&end=2025-07-25',
  undefined,
  422,
);
await check('get', '/adjustments');
const adjustment = {
  date: '2028-04-03',
  kind: 'workingDay',
  label: 'Contract QA',
};
await check('post', '/adjustments', '/adjustments', adjustment, 403);

// Unrelated account: nothing of the calendar is readable.
cookie = '';
await check('post', '/auth/register', '/auth/register', account());
for (const [path, url] of [
  ['/calendars/{id}/acl', acl],
  ['/events/{id}', `/events/${allDay.id}`],
  ['/occurrences', range],
])
  await check('get', path, url, undefined, 404);

// OpenSpec Scenario (calendar-sharing): Thử sửa khi chỉ có quyền đọc
// Person grant (details): reads, cannot write or manage.
await signInAs('admin');
await check('get', '/events/{id}', `/events/${allDay.id}`);
await check(
  'put',
  '/events/{id}',
  `/events/${allDay.id}?scope=all`,
  { ...event, title: 'Nope' },
  403,
);
await check('get', '/calendars/{id}/acl', acl, undefined, 403);

// OpenSpec Scenario (calendar-sharing): Hiển thị khi chỉ có quyền rảnh/bận
// Group grant (busy): intervals only.
await signInAs('linh');
const busy = await check('get', '/occurrences', range);
expect(
  busy.length > 0 && busy.every((o) => o.title === 'Bận'),
  'busy viewer sees only intervals',
);
await check('get', '/events/{id}', `/events/${allDay.id}`, undefined, 403);

await signInAs('admin');
// OpenSpec Scenario (lunar-holidays): Ghi ngày nghỉ bù hoặc làm bù
const record = await check('post', '/adjustments', '/adjustments', adjustment);
await check('put', '/adjustments/{id}', `/adjustments/${record.id}`, {
  ...adjustment,
  label: 'Contract updated',
});
await check(
  'delete',
  '/adjustments/{id}',
  `/adjustments/${record.id}`,
  undefined,
  204,
);
await check(
  'delete',
  '/adjustments/{id}',
  `/adjustments/${record.id}`,
  undefined,
  404,
);

cookie = ownerCookie;
await check(
  'delete',
  '/events/{id}',
  `/events/${allDay.id}?scope=all`,
  undefined,
  204,
);
await check(
  'delete',
  '/calendars/{id}',
  `/calendars/${cal.id}`,
  undefined,
  204,
);
// OpenSpec Scenario (auth-sessions): Đăng xuất
await check('post', '/auth/logout', '/auth/logout', undefined, 204);

// Every session-protected operation rejects an anonymous caller.
replaying = true;
for (const [method, path, url, payload] of [...successes.values()]) {
  if (path === '/auth/register' || path === '/auth/login') continue;
  cookie = '';
  await check(method, path, url, payload, 401);
}

// This contract run exercises the M1 operations.
const implemented =
  /^\/(auth\/\w+|me(\/settings)?|calendars(\/\{id\}(\/acl)?)?|events(\/\{id\})?|occurrences|almanac|directory\/(people|groups)|adjustments(\/\{id\})?)$/;
const operations = Object.entries(spec.paths)
  .filter(([path]) => implemented.test(path))
  .flatMap(([path, item]) =>
    Object.keys(item).map((method) => `${method} ${path}`),
  );
const missed = operations.filter((o) => !successes.has(o));
expect(
  !missed.length,
  `${operations.length - missed.length}/${operations.length} M1 operations validated ${missed.join(', ')}`,
);
for (const o of [...undocumented].sort())
  console.log(`NOTE status only covered by "default": ${o}`);
if (failures) {
  console.log(`${failures} contract check(s) failed`);
  process.exitCode = 1;
}
