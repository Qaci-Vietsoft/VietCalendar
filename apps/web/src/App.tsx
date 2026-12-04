import { useEffect, useState } from 'react';
import type { Api } from './api/client';
import { CalendarApp } from './components/CalendarApp';
import { InvitePage } from './components/InvitePage';
import { Login } from './components/Login';
import { t } from './i18n';
import type { User } from './lib/types';

type Props = {
  api: Api;
  demo?: { email: string; password: string };
};

/** The private invitation link works without signing in. */
export function App(props: Props) {
  const invite = /^\/invites\/([^/]+)\/?$/.exec(window.location.pathname);
  return invite ? (
    <InvitePage api={props.api} token={decodeURIComponent(invite[1]!)} />
  ) : (
    <Signed {...props} />
  );
}

function Signed(props: Props) {
  // undefined while the session is being checked.
  const [user, setUser] = useState<User | null | undefined>(undefined);
  useEffect(() => {
    props.api.me().then(setUser, () => setUser(null));
  }, [props.api]);
  if (user === undefined) return <p className="splash">{t('state.loading')}</p>;
  if (!user)
    return <Login api={props.api} demo={props.demo} onLogin={setUser} />;
  return (
    <CalendarApp
      key={user.id}
      api={props.api}
      user={user}
      onLogout={() => setUser(null)}
    />
  );
}
