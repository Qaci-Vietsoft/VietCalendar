import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [react()],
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
  },
});
