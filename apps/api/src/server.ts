import { fileURLToPath } from 'node:url';
import { buildApp } from './app.js';

const webRoot =
  process.env.NODE_ENV === 'production'
    ? fileURLToPath(new URL('../../web/dist/', import.meta.url))
    : undefined;
const app = buildApp(webRoot);

for (const signal of ['SIGINT', 'SIGTERM'] as const) {
  process.once(signal, () => void app.close());
}

await app.listen({
  host: process.env.HOST ?? '127.0.0.1',
  port: Number(process.env.PORT ?? 3000),
});
