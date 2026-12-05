import { beforeEach, expect, test, vi } from 'vitest';
import { createOffline, memoryStore } from '../src/lib/offline';

const URL_ = 'http://localhost/api/v1';
let online = true;
let user = 'u1';
let calls: string[] = [];
const flags = new Map<string, string>();

beforeEach(() => {
  online = true;
  user = 'u1';
  calls = [];
  flags.clear();
  vi.stubGlobal('localStorage', {
    getItem: (k: string) => flags.get(k) ?? null,
    setItem: (k: string, v: string) => void flags.set(k, v),
    removeItem: (k: string) => void flags.delete(k),
  });
});

function setup() {
  const store = memoryStore();
  const offline = createOffline(async (request) => {
    if (!online) throw new TypeError('offline');
    const path = new URL(request.url).pathname;
    calls.push(`${request.method} ${path}`);
    if (path.endsWith('logout')) return new Response(null, { status: 204 });
    return Response.json({ id: user, path, for: user });
  }, store);
  const get = (path: string) => offline.fetch(new Request(`${URL_}${path}`));
  const post = (path: string) =>
    offline.fetch(new Request(`${URL_}${path}`, { method: 'POST' }));
  return { offline, store, get, post };
}
const WEEK = '/occurrences?start=a&end=b&calendarIds=c';

test('reopens what was seen, with the time it was saved', async () => {
  const { offline, get, post } = setup();
  await get('/me');
  await get(WEEK);
  online = false;
  expect((await (await get('/me')).json()).id).toBe('u1');
  expect((await (await get(WEEK)).json()).for).toBe('u1');
  expect(offline.current().offline).toBe(true);
  expect(offline.current().at).toBeGreaterThan(0);
  // Unseen ranges, searches and writes still fail.
  await expect(get('/occurrences?start=z')).rejects.toThrow();
  await expect(post('/events')).rejects.toThrow();
});

test('private links and searches are never stored', async () => {
  const { store, get } = setup();
  await get('/me');
  for (const path of [
    '/invites/secret',
    '/bookings/secret',
    `${WEEK}&search=x`,
  ])
    await get(path);
  for (const path of [
    '/invites/secret',
    '/bookings/secret',
    `${WEEK}&search=x`,
  ])
    expect(await store.get(`/api/v1${path}`)).toBeUndefined();
});

test('another account never sees the previous snapshots', async () => {
  const { get, post } = setup();
  await get('/me');
  await get(WEEK);
  user = 'u2';
  await post('/auth/login');
  online = false;
  await expect(get(WEEK)).rejects.toThrow();
});

test('signing out offline erases data and ends the session later', async () => {
  const { store, get, post } = setup();
  await get('/me');
  await get(WEEK);
  online = false;
  expect((await post('/auth/logout')).status).toBe(204);
  expect(await store.owner()).toBeUndefined();
  // Still offline: the app is told to show the sign-in screen.
  expect((await get('/me')).status).toBe(401);
  online = true;
  calls = [];
  await get('/me');
  expect(calls).toEqual(['POST /api/v1/auth/logout', 'GET /api/v1/me']);
});

/** A server whose session and logout can be broken, over one shared store. */
function server() {
  const store = memoryStore();
  const state = { status: 200, logout: 204, calls: [] as string[] };
  const tab = () => {
    const offline = createOffline(async (request) => {
      if (!online) throw new TypeError('offline');
      const path = new URL(request.url).pathname;
      state.calls.push(path);
      if (path.endsWith('logout'))
        return new Response(null, { status: state.logout });
      if (path.endsWith('login') && state.status !== 200)
        return new Response('{}', { status: 401 });
      return state.status === 200
        ? Response.json({ id: user })
        : new Response('{}', { status: state.status });
    }, store);
    return (path: string, method = 'GET') =>
      offline.fetch(new Request(`${URL_}${path}`, { method }));
  };
  return { store, state, tab };
}

test('a fresh tab told the session ended erases the saved account', async () => {
  const { store, state, tab } = server();
  await tab()('/me');
  await tab()(WEEK);
  state.status = 401;
  expect((await tab()('/me')).status).toBe(401);
  expect(await store.owner()).toBeUndefined();
  expect(flags.has('vietcalendar-account')).toBe(false);
  online = false;
  await expect(tab()('/me')).rejects.toThrow();
  await expect(tab()(WEEK)).rejects.toThrow();
});

test('a wrong password or a superseded tab erases nothing', async () => {
  const { store, state, tab } = server();
  const first = tab();
  await first('/me');
  state.status = 401;
  await first('/auth/login', 'POST');
  expect(await store.owner()).toBe('u1');
  state.status = 200;
  user = 'u2';
  await tab()('/auth/login', 'POST');
  state.status = 401;
  await first(WEEK);
  expect(await store.owner()).toBe('u2');
});

test('a logout the server refuses stays pending', async () => {
  const { state, tab } = server();
  const get = tab();
  await get('/me');
  state.logout = 503;
  expect((await get('/auth/logout', 'POST')).status).toBe(204);
  expect((await get('/me')).status).toBe(401);
  expect((await tab()('/me')).status).toBe(401);
  state.logout = 204;
  state.calls = [];
  await get('/me');
  expect(state.calls).toEqual(['/api/v1/auth/logout', '/api/v1/me']);
});
