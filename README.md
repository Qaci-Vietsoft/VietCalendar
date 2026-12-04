# VietCalendar

Lịch cho người Việt (PoC, chạy local, web PWA).

## Docker Compose

```sh
docker compose up --build
```

Open [VietCalendar](http://localhost:3000), [API health](http://localhost:3000/healthz), or [Mailpit](http://localhost:8025). The app waits for PostgreSQL, runs migrations and the repeatable seed, then serves the web build and API on port 3000. PostgreSQL data persists in the `postgres_data` named volume.

Demo accounts use the password `VietCalendarDemo`. Sign in as `admin@vietcalendar.local`, `linh@vietcalendar.local`, or `minh@vietcalendar.local` (New York).

## Local development

Use Node.js 22.13 or newer and Corepack. Stop the Compose app if it is running before starting the development API on the same port.

```sh
corepack enable
pnpm install --frozen-lockfile
docker compose up -d --wait postgres mailpit
pnpm dev
```

Open [Vite](http://localhost:5173). It proxies `/healthz` and `/api/v1` to Fastify. Development uses the Compose PostgreSQL database by default and runs migrations and seed before starting both watchers. Set `DATABASE_URL` to use a different database.

| Host port | Service                                        |
| --------- | ---------------------------------------------- |
| 3000      | Fastify API and, in Compose, the built web app |
| 5173      | Vite development server                        |
| 5432      | PostgreSQL                                     |
| 1025      | Mailpit SMTP                                   |
| 8025      | Mailpit web UI                                 |

All published ports bind to loopback. Inside Compose, connect to SMTP at `mailpit:1025`.

The built app (not the Vite dev server) installs as a PWA. A service worker keeps the app shell and the browser keeps read-only snapshots of what the signed-in account has viewed; signing out or switching account erases them.

## Workspace checks

Run `pnpm gen` after changing `docs/api-contract.yaml` and commit the resulting files under `packages/shared/src/generated/`. CI checks for drift. Run `pnpm lint`, `pnpm test`, and `pnpm build` from the workspace root.

With the Compose app running, `pnpm --filter @vietcalendar/web e2e` runs the browser tests (they read invitation links from Mailpit; set `MAILPIT_URL` if it is not on port 8025) (first run `pnpm --filter @vietcalendar/web exec playwright install chromium`; set `E2E_BASE_URL` to target another server). `pnpm --filter @vietcalendar/web screenshots` refreshes `apps/web/screenshots/`.

Add ordered SQL migrations under `apps/api/migrations/`. Keep applied migrations immutable and write repeatable demo data in `apps/api/seed.sql`.
