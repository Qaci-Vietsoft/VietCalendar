import { useEffect, useState, useSyncExternalStore } from 'react';
import type { Api } from './api/client';
import { CalendarApp } from './components/CalendarApp';
import { BookingPage } from './components/BookingPage';
import { InvitePage } from './components/InvitePage';
import { ManageBookingPage } from './components/ManageBookingPage';
import { Login } from './components/Login';
import { t } from './i18n';
import { ACCOUNT_KEY } from './lib/offline';
import type { Offline } from './lib/offline';
import type { User } from './lib/types';

type Props = {
  api: Api;
  demo?: { email: string; password: string };
  connection?: Pick<Offline, 'current' | 'subscribe'>;
};

const ONLINE = { offline: false };
const never = () => () => {};

const PAGES = [
  [/^\/invites\/([^/]+)\/?$/, InvitePage],
  [/^\/bookings\/([^/]+)\/?$/, ManageBookingPage],
  [/^\/book\/([^/]+)\/?$/, BookingPage],
] as const;

/** Private links and public booking pages work without signing in. */
export function App(props: Props) {
  for (const [pattern, Page] of PAGES) {
    const match = pattern.exec(window.location.pathname);
    if (match)
      return <Page api={props.api} token={decodeURIComponent(match[1]!)} />;
  }
  return <Signed {...props} />;
}

function Signed(props: Props) {
  // undefined while the session is being checked.
  const [user, setUser] = useState<User | null | undefined>(undefined);
  useEffect(() => {
    props.api.me().then(setUser, () => setUser(null));
  }, [props.api]);
  const connection = useSyncExternalStore(
    props.connection?.subscribe ?? never,
    props.connection?.current ?? (() => ONLINE),
  );
  // Another tab switching account must not leave this one showing the old one.
  useEffect(() => {
    const changed = (e: StorageEvent) => {
      if (e.key === ACCOUNT_KEY && e.newValue !== (user?.id ?? null))
        window.location.reload();
    };
    window.addEventListener('storage', changed);
    return () => window.removeEventListener('storage', changed);
  }, [user?.id]);
  if (user === undefined) return <p className="splash">{t('state.loading')}</p>;
  if (!user)
    return <Login api={props.api} demo={props.demo} onLogin={setUser} />;
  return (
    <CalendarApp
      key={user.id}
      api={props.api}
      user={user}
      connection={connection}
      onLogout={() => setUser(null)}
    />
  );
}
