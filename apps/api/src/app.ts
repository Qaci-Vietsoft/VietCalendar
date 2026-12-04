import fastifyStatic from '@fastify/static';
import Fastify from 'fastify';

export function buildApp(webRoot?: string) {
  const app = Fastify();

  app.get('/healthz', async () => ({ ok: true }));

  if (webRoot) {
    app.register(fastifyStatic, { root: webRoot });
  }

  return app;
}
