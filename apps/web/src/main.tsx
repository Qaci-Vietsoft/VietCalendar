import './styles/app.css';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { createApi } from './api/client';
import { createOffline, indexedStore } from './lib/offline';
import { applyTheme, storedTheme } from './lib/theme';
import { watchInstall } from './lib/install';

// The local demo shows its seeded administrator on the sign-in screen.
const demo = {
  email: 'admin@vietcalendar.local',
  password: 'VietCalendarDemo',
};
const offline = createOffline((request) => fetch(request), indexedStore());
// Paint in the chosen theme before the settings arrive.
applyTheme(storedTheme());
watchInstall();
createRoot(document.getElementById('root')!).render(
  <App api={createApi(offline.fetch)} demo={demo} connection={offline} />,
);

if (import.meta.env.PROD && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register('/sw.js').catch(console.error);
}
