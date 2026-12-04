import { readdir, readFile } from 'node:fs/promises';
import { withDatabase } from './connection.js';

const migrations = new URL('../../migrations/', import.meta.url);

await withDatabase(async (client) => {
  const names = (await readdir(migrations))
    .filter((name) => name.endsWith('.sql'))
    .sort();

  await client.query('BEGIN');
  try {
    // Serialize migration runs, including the first creation of the tracking table.
    await client.query('SELECT pg_advisory_xact_lock(1341614675)');
    await client.query(
      'CREATE TABLE IF NOT EXISTS schema_migrations (name text PRIMARY KEY)',
    );
    const { rows } = await client.query<{ name: string }>(
      'SELECT name FROM schema_migrations',
    );
    const applied = new Set(rows.map(({ name }) => name));

    for (const name of names) {
      if (applied.has(name)) continue;
      const sql = await readFile(new URL(name, migrations), 'utf8');
      await client.query(sql);
      await client.query('INSERT INTO schema_migrations (name) VALUES ($1)', [
        name,
      ]);
    }
    await client.query('COMMIT');
  } catch (error) {
    await client.query('ROLLBACK');
    throw error;
  }
});
