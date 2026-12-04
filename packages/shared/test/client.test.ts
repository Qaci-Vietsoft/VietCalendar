import { expect, test } from 'vitest';
import { createApiClient } from '../src/index.js';

test('the generated client uses the contract path', async () => {
  const client = createApiClient({
    baseUrl: 'http://localhost/api/v1',
    fetch: async (request) => {
      expect(request.url).toBe('http://localhost/api/v1/me');
      return Response.json({});
    },
  });

  const result = await client.GET('/me');
  expect(result.response.ok).toBe(true);
});
