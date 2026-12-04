import { useCallback, useEffect, useRef, useState } from 'react';
import type { Api } from '../api/client';
import type { Notice } from '../lib/types';

const EVERY = 20_000;

/** Shows a system notification when the viewer allowed it. */
async function announce(notice: Notice) {
  if (typeof Notification === 'undefined') return;
  if (Notification.permission !== 'granted') return;
  const options = { icon: '/icon-192.png', tag: notice.id };
  try {
    const worker = await navigator.serviceWorker?.getRegistration();
    if (worker) await worker.showNotification(notice.message, options);
    else new Notification(notice.message, options);
  } catch {
    /* the in-app alert still shows */
  }
}

/**
 * Polls the inbox. Unread items that arrive while the app is open are also
 * raised as alerts until dismissed.
 */
export function useNotices(api: Api) {
  const [notices, setNotices] = useState<Notice[]>([]);
  const [alerts, setAlerts] = useState<Notice[]>([]);
  const seen = useRef<Set<string> | null>(null);

  const load = useCallback(
    () =>
      api.notices().then(
        (list) => {
          setNotices(list);
          if (seen.current) {
            const fresh = list.filter(
              (n) => !n.read && !seen.current!.has(n.id),
            );
            if (fresh.length) {
              setAlerts((a) => [...fresh, ...a].slice(0, 3));
              fresh.forEach((n) => void announce(n));
            }
          }
          seen.current = new Set(list.map((n) => n.id));
        },
        // The inbox is secondary: a failed poll just waits for the next one.
        () => {},
      ),
    [api],
  );

  useEffect(() => {
    void load();
    const timer = setInterval(() => void load(), EVERY);
    const visible = () => {
      if (document.visibilityState === 'visible') void load();
    };
    document.addEventListener('visibilitychange', visible);
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', visible);
    };
  }, [load]);

  const dismiss = useCallback(
    (id: string) => setAlerts((a) => a.filter((n) => n.id !== id)),
    [],
  );
  const read = useCallback(
    (ids: string[]) => {
      setNotices((list) =>
        list.map((n) => (ids.includes(n.id) ? { ...n, read: true } : n)),
      );
      ids.forEach(dismiss);
      return Promise.all(ids.map((id) => api.readNotice(id))).then(
        () => load(),
        () => load(),
      );
    },
    [api, load, dismiss],
  );

  return { notices, alerts, dismiss, read, reload: load };
}
