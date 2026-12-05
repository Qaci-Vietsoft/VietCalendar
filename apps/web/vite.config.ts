import react from '@vitejs/plugin-react';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';

/** Emits the service worker with the built files it has to keep. */
const serviceWorker = (): Plugin => ({
  name: 'service-worker',
  apply: 'build',
  generateBundle(_, bundle) {
    const shell = [
      '/',
      '/manifest.webmanifest',
      '/icon-192.png',
      '/icon-512.png',
      // Every browser that runs a service worker reads woff2.
      ...Object.keys(bundle)
        .filter((f) => f !== 'index.html' && !f.endsWith('.woff'))
        .map((f) => `/${f}`),
    ];
    const version = createHash('sha256')
      .update(shell.join())
      .digest('hex')
      .slice(0, 12);
    this.emitFile({
      type: 'asset',
      fileName: 'sw.js',
      source: readFileSync(new URL('src/sw.js', import.meta.url), 'utf8')
        .replace('__VERSION__', version)
        .replace(
          'const SHELL = __SHELL__',
          `const SHELL = ${JSON.stringify(shell)}`,
        ),
    });
  },
});

export default defineConfig({
  plugins: [react(), serviceWorker()],
  build: {
    rollupOptions: {
      // The shared index re-exports recurrence and lunar code. Without side
      // effects it stays out of the first load and arrives when first needed.
      treeshake: {
        moduleSideEffects: (id) => !id.includes('/packages/shared/'),
      },
    },
  },
  server: {
    host: '127.0.0.1',
    strictPort: true,
    proxy: {
      // Keep the Host header: the API rejects writes whose Origin differs.
      '/healthz': { target: 'http://127.0.0.1:3000', changeOrigin: false },
      '/api/v1': { target: 'http://127.0.0.1:3000', changeOrigin: false },
    },
  },
  test: {
    include: ['test/**/*.test.{ts,tsx}'],
    setupFiles: ['test/setup.ts'],
  },
});
