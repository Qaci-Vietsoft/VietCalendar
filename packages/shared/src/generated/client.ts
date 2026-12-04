// Generated from docs/api-contract.yaml. Run pnpm gen to update.
import createClient from 'openapi-fetch';
import type { ClientOptions } from 'openapi-fetch';
import type { paths } from './schema.js';

export function createApiClient(options: ClientOptions = {}) {
  return createClient<paths>({ baseUrl: "/api/v1", ...options });
}
