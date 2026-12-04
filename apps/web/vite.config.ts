import react from '@vitejs/plugin-react';
import { fileURLToPath, URL } from 'node:url';
import { defineConfig } from 'vitest/config';

const shared = (path: string) =>
  fileURLToPath(new URL(`../../packages/shared/src/${path}`, import.meta.url));

export default defineConfig({
  plugins: [react()],
  resolve: {
    // The browser needs only the generated client. The package index also
    // re-exports server-side lunar/time code that Rollup cannot bundle.
    alias: [
      {
        find: /^@vietcalendar\/shared$/,
        replacement: shared('generated/client.ts'),
      },
    ],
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
    // Component tests run before the workspace build, so read shared sources.
    alias: [
      {
        find: /^@vietcalendar\/shared\/(lunar|time)$/,
        replacement: shared('$1/index.ts'),
      },
    ],
  },
});
