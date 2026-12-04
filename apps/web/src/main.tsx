import '@fontsource/be-vietnam-pro/vietnamese-400.css';
import '@fontsource/be-vietnam-pro/latin-400.css';
import '@fontsource/be-vietnam-pro/vietnamese-500.css';
import '@fontsource/be-vietnam-pro/latin-500.css';
import '@fontsource/be-vietnam-pro/vietnamese-600.css';
import '@fontsource/be-vietnam-pro/latin-600.css';
import '@fontsource/be-vietnam-pro/vietnamese-700.css';
import '@fontsource/be-vietnam-pro/latin-700.css';
import './styles/app.css';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { createApi } from './api/client';

// The local demo shows its seeded administrator on the sign-in screen.
const demo = {
  email: 'admin@vietcalendar.local',
  password: 'VietCalendarDemo',
};
createRoot(document.getElementById('root')!).render(
  <App api={createApi()} demo={demo} />,
);

if (import.meta.env.PROD && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register('/sw.js').catch(console.error);
}
