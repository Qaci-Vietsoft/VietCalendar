import { useState } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import type { User } from '../lib/types';

export function Login(props: {
  api: Api;
  /** Seeded account of the local demo. */
  demo?: { email: string; password: string };
  onLogin: (user: User) => void;
}) {
  const [register, setRegister] = useState(false);
  const [name, setName] = useState('');
  const [email, setEmail] = useState(props.demo?.email ?? '');
  const [password, setPassword] = useState(props.demo?.password ?? '');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  return (
    <main className="login">
      <div className="login-art">
        <div className="brand">
          <img src="/icon-192.png" alt="" /> {t('app.name')}
        </div>
        <p>{t('app.tagline')}</p>
      </div>
      <form
        className="login-card"
        onSubmit={(e) => {
          e.preventDefault();
          setBusy(true);
          setError('');
          const request = register
            ? props.api.register(name, email, password)
            : props.api.login(email, password);
          request.then(props.onLogin, (err: ApiError) => {
            setError(err.status === 401 ? t('auth.failed') : err.message);
            setBusy(false);
          });
        }}
      >
        <h1>{t(register ? 'auth.register' : 'auth.login')}</h1>
        {register && (
          <label className="field">
            <span>{t('auth.name')}</span>
            <input
              required
              autoComplete="name"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </label>
        )}
        <label className="field">
          <span>{t('auth.email')}</span>
          <input
            type="email"
            required
            autoComplete="username"
            value={email}
            onChange={(e) => setEmail(e.target.value)}
          />
        </label>
        <label className="field">
          <span>{t('auth.password')}</span>
          <input
            type="password"
            required
            autoComplete={register ? 'new-password' : 'current-password'}
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
        </label>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <button type="submit" className="primary" disabled={busy}>
          {t(register ? 'auth.register' : 'auth.login')}
        </button>
        <button
          type="button"
          className="link"
          onClick={() => setRegister(!register)}
        >
          {t(register ? 'auth.toLogin' : 'auth.toRegister')}
        </button>
        {props.demo && !register && (
          <p className="muted">{t('auth.demo', props.demo)}</p>
        )}
      </form>
    </main>
  );
}
