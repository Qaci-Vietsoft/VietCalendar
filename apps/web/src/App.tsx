import { useEffect, useState } from 'react';
import type { Api } from './api/client';
import { CalendarApp } from './components/CalendarApp';
import { Login } from './components/Login';
import { t } from './i18n';
import type { User } from './lib/types';

export function App(props: {
  api: Api;
  demo?: { email: string; password: string };
}) {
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
