import { registerApi } from './routes.js';
import fastifyStatic from '@fastify/static';
import Fastify from 'fastify';

export function buildApp(webRoot?: string) {
  const app = Fastify({
    ajv: { customOptions: { removeAdditional: false, coerceTypes: false } },
  });
  app.register(async (api) => registerApi(api));

  app.get('/healthz', async () => ({ ok: true }));

  if (webRoot) {
    app.register(fastifyStatic, { root: webRoot });
    // Client routes (invitations, bookings, public pages) load the SPA shell.
    app.setNotFoundHandler((req, reply) =>
      req.method === 'GET' && !req.url.startsWith('/api/')
        ? reply.header('cache-control', 'no-store').sendFile('index.html')
        : reply.code(404).send({ code: 'HTTP_404', message: 'Not found' }),
    );
  }

  return app;
}
