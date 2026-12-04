import { Client } from 'pg';

export async function withDatabase(run: (client: Client) => Promise<void>) {
  const client = new Client({
    connectionString:
      process.env.DATABASE_URL ??
      'postgresql://vietcalendar:vietcalendar@127.0.0.1:5432/vietcalendar',
    connectionTimeoutMillis: 5000,
  });
  try {
    await client.connect();
    await run(client);
  } finally {
    await client.end();
  }
}
