import { defineConfig } from '@playwright/test';
import base from './playwright.config';

export default defineConfig({
  ...base,
  testMatch: [
    'screenshots.e2e.ts',
    'm2-screenshots.e2e.ts',
    'm3-screenshots.e2e.ts',
    'm4-screenshots.e2e.ts',
  ],
  projects: [{ name: 'screenshots', use: base.projects![0]!.use }],
});
