/* global self, caches, fetch, URL, __SHELL__ */
// App shell only. Calendar data lives in account-scoped IndexedDB snapshots,
// and API responses, private links included, are never cached here.
const CACHE = 'vietcalendar-__VERSION__';
const SHELL = __SHELL__;

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches
      .open(CACHE)
      .then((cache) => cache.addAll(SHELL))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys.filter((key) => key !== CACHE).map((key) => caches.delete(key)),
        ),
      )
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('fetch', (event) => {
  const { request } = event;
  const url = new URL(request.url);
  if (request.method !== 'GET' || url.origin !== self.location.origin) return;
  if (request.mode === 'navigate')
    event.respondWith(fetch(request).catch(() => caches.match('/')));
  else if (SHELL.includes(url.pathname))
    event.respondWith(
      caches.match(url.pathname).then((hit) => hit ?? fetch(request)),
    );
});

self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  event.waitUntil(
    self.clients
      .matchAll({ type: 'window' })
      .then((open) => open[0]?.focus() ?? self.clients.openWindow('/')),
  );
});
