import { expect, test } from 'vitest';
import { buildApp } from '../src/app.js';

test('GET /healthz responds without a database connection', async () => {
  const app = buildApp();
  try {
    const response = await app.inject('/healthz');
    expect(response.statusCode).toBe(200);
    expect(response.json()).toEqual({ ok: true });
  } finally {
    await app.close();
  }
});
