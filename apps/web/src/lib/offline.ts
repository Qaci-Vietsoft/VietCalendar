/**
 * Account-scoped snapshots of what the signed-in user has already seen, so a
 * cached week can be reopened without a network. Only successful reads of the
 * current account are kept; signing out or switching account erases them.
 */
export interface Snapshot {
  at: number;
  body: string;
}

export interface SnapshotStore {
  get(key: string): Promise<Snapshot | undefined>;
  set(key: string, value: Snapshot): Promise<void>;
  /** Erases snapshots and the owner. */
  clear(): Promise<void>;
  owner(): Promise<string | undefined>;
  setOwner(id: string): Promise<void>;
}

export interface Connection {
  offline: boolean;
  /** When the oldest data now on screen was fetched. */
  at?: number;
}

const CACHEABLE =
  /^\/api\/v1\/(me(\/settings)?|directory\/people|calendars|occurrences|almanac|resources|tasks|notifications)$/;
const PENDING = 'vietcalendar-logout-pending';
/** Other tabs watch this to reload when the account changes. */
export const ACCOUNT_KEY = 'vietcalendar-account';

function remember(key: string, value: string | null) {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    /* storage can be blocked */
  }
}
const recall = (key: string) => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};

export function createOffline(
  fetcher: (request: Request) => Promise<Response>,
  store: SnapshotStore,
) {
  let state: Connection = { offline: false };
  const listeners = new Set<() => void>();
  const publish = (next: Connection) => {
    if (next.offline === state.offline && next.at === state.at) return;
    state = next;
    listeners.forEach((listener) => listener());
  };
  /** The account this tab is signed in to. */
  let account: string | undefined;
  /** Bumped on every erase, so a late response cannot write old data back. */
  let generation = 0;

  async function erase() {
    generation += 1;
    account = undefined;
    // Storage failing must never block signing out.
    await store.clear().catch(() => {});
  }
  async function adopt(id: string) {
    if ((await store.owner()) !== id) {
      await erase();
      await store.setOwner(id);
    }
    account = id;
    remember(ACCOUNT_KEY, id);
  }
  /** True once the server has confirmed there is no session left. */
  async function endSession(request: Request) {
    const response = await fetcher(request);
    if (!response.ok && response.status !== 401) return false;
    remember(PENDING, null);
    return true;
  }
  async function logout(request: Request) {
    // Marked before other tabs hear of it, so none reuses the old cookie.
    remember(PENDING, '1');
    await erase();
    remember(ACCOUNT_KEY, null);
    // Unconfirmed: the cookie may survive, so end the session later.
    await endSession(request).catch(() => {});
    return new Response(null, { status: 204 });
  }

  /**
   * The server no longer knows the session. `seen` is the account every tab
   * shared when the request left: a newer sign-in is not ours to erase.
   */
  async function expire(seen: string | null, started: number) {
    if (generation !== started || recall(ACCOUNT_KEY) !== seen) return;
    const owner = await store.owner().catch(() => undefined);
    if (account && owner && owner !== account) {
      account = undefined;
      return;
    }
    await erase();
    remember(ACCOUNT_KEY, null);
  }

  async function handle(request: Request): Promise<Response> {
    const url = new URL(request.url);
    const path = url.pathname;
    if (path === '/api/v1/auth/logout') return logout(request);
    if (path === '/api/v1/me' && recall(PENDING)) {
      const done = await endSession(
        new Request(new URL('/api/v1/auth/logout', url), { method: 'POST' }),
      ).catch(() => false);
      if (!done) return new Response('{}', { status: 401 });
    }
    const cacheable =
      request.method === 'GET' &&
      CACHEABLE.test(path) &&
      !url.searchParams.has('search');
    const key = `${path}${url.search}`;
    const started = generation;
    const seen = recall(ACCOUNT_KEY);
    let response: Response;
    try {
      response = await fetcher(request);
    } catch (error) {
      publish({ offline: true, at: state.at });
      const saved = cacheable ? await store.get(key) : undefined;
      if (!saved || !(await store.owner())) throw error;
      if (path === '/api/v1/me')
        account = (JSON.parse(saved.body) as { id: string }).id;
      publish({
        offline: true,
        at: Math.min(saved.at, state.at ?? saved.at),
      });
      return new Response(saved.body, {
        headers: { 'content-type': 'application/json' },
      });
    }
    publish({ offline: false });
    const identity =
      response.ok && /^\/api\/v1\/(me|auth\/(login|register))$/.test(path);
    if (identity) {
      const { id } = (await response.clone().json()) as { id: string };
      if (path.includes('/auth/')) remember(PENDING, null);
      await adopt(id).catch(() => {});
    } else if (
      response.status === 401 &&
      // A wrong password is also a 401 and says nothing about the session.
      !path.startsWith('/api/v1/auth/') &&
      (path === '/api/v1/me' || account)
    )
      await expire(seen, started);
    if (cacheable && response.ok) {
      const body = await response.clone().text();
      const current = identity ? generation : started;
      await store
        .owner()
        .then((owner) => {
          // Another tab may have signed in as someone else meanwhile.
          if (account && owner === account && current === generation)
            return store.set(key, { at: Date.now(), body });
        })
        .catch(() => {});
    }
    return response;
  }

  return {
    fetch: handle,
    current: () => state,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
  };
}
export type Offline = ReturnType<typeof createOffline>;

export function memoryStore(): SnapshotStore {
  const data = new Map<string, Snapshot>();
  let id: string | undefined;
  return {
    get: async (key) => data.get(key),
    set: async (key, value) => void data.set(key, value),
    clear: async () => {
      data.clear();
      id = undefined;
    },
    owner: async () => id,
    setOwner: async (next) => void (id = next),
  };
}

export function indexedStore(): SnapshotStore {
  if (typeof indexedDB === 'undefined') return memoryStore();
  let database: Promise<IDBDatabase> | undefined;
  const open = () =>
    (database ??= new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open('vietcalendar', 1);
      request.onupgradeneeded = () => request.result.createObjectStore('data');
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    }));
  async function run<T>(
    mode: IDBTransactionMode,
    work: (store: IDBObjectStore) => IDBRequest,
  ): Promise<T> {
    const db = await open();
    return new Promise((resolve, reject) => {
      const transaction = db.transaction('data', mode);
      const request = work(transaction.objectStore('data'));
      transaction.oncomplete = () => resolve(request.result as T);
      transaction.onerror = () => reject(transaction.error);
      transaction.onabort = () => reject(transaction.error);
    });
  }
  return {
    get: (key) => run('readonly', (s) => s.get(key)),
    set: (key, value) => run('readwrite', (s) => s.put(value, key)),
    clear: () => run('readwrite', (s) => s.clear()),
    owner: () => run('readonly', (s) => s.get('owner')),
    setOwner: (id) => run('readwrite', (s) => s.put(id, 'owner')),
  };
}
