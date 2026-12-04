import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { URL } from 'node:url';
import openapiTS, { astToString } from 'openapi-typescript';
import { parse } from 'yaml';

const contract = new URL('../../../docs/api-contract.yaml', import.meta.url);
const output = new URL('../src/generated/', import.meta.url);
const spec = parse(await readFile(contract, 'utf8'));
const heading =
  '// Generated from docs/api-contract.yaml. Run pnpm gen to update.\n';
const baseUrl = JSON.stringify(spec.servers[0].url);

await mkdir(output, { recursive: true });
await writeFile(
  new URL('schema.ts', output),
  heading + astToString(await openapiTS(spec)),
);
await writeFile(
  new URL('client.ts', output),
  heading +
    `import createClient from 'openapi-fetch';
import type { ClientOptions } from 'openapi-fetch';
import type { paths } from './schema.js';

export function createApiClient(options: ClientOptions = {}) {
  return createClient<paths>({ baseUrl: ${baseUrl}, ...options });
}
`,
);
