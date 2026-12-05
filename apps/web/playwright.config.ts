import { defineConfig, devices } from '@playwright/test';

// Runs against the real app (`docker compose up --build --wait`), or any
// server named by E2E_BASE_URL. PLAYWRIGHT_CHANNEL=chrome uses a local Chrome.
const channel = process.env.PLAYWRIGHT_CHANNEL;
const baseURL = process.env.E2E_BASE_URL ?? 'http://127.0.0.1:3000';

export default defineConfig({
  testDir: 'e2e',
  testMatch: [
    'smoke.e2e.ts',
    'm1.e2e.ts',
    'sharing.e2e.ts',
    'invites.e2e.ts',
    'booking.e2e.ts',
    'offline.e2e.ts',
    'm4.e2e.ts',
    'ux.e2e.ts',
    'final-qa.e2e.ts',
    'v2.e2e.ts',
  ],
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  use: {
    baseURL,
    // The first-run tour would sit over every test; its own test clears this.
    storageState: {
      cookies: [],
      origins: [
        {
          origin: new URL(baseURL).origin,
          localStorage: [{ name: 'vietcalendar-tour', value: '"off"' }],
        },
      ],
    },
    locale: 'vi-VN',
    timezoneId: 'Asia/Ho_Chi_Minh',
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
    // Only the offline test wants the app's service worker.
    serviceWorkers: 'block',
  },
  projects: [
    {
      name: 'desktop',
      use: { ...devices['Desktop Chrome'], channel },
      grepInvert: /@touch|@mobile/,
    },
    {
      name: 'phone',
      use: { ...devices['Pixel 7'], channel },
      grep: /@touch|@mobile/,
    },
    {
      // WebKit, the engine behind iOS Safari.
      name: 'iphone',
      use: { ...devices['iPhone 13'] },
      grep: /@mobile/,
    },
  ],
});
