import { readFile } from 'node:fs/promises';
import { withDatabase } from './connection.js';

const sql = await readFile(new URL('../../seed.sql', import.meta.url), 'utf8');

await withDatabase(async (client) => {
  await client.query('BEGIN');
  try {
    await client.query(sql);
    await client.query('COMMIT');
  } catch (error) {
    await client.query('ROLLBACK');
    throw error;
  }
});
