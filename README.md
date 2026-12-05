# VietCalendar

Lịch cho người Việt (PoC, chạy local, web PWA).

## Docker Compose

```sh
docker compose up --build
```

Open [VietCalendar](http://localhost:3000), [API health](http://localhost:3000/healthz), or [Mailpit](http://localhost:8025). The app waits for PostgreSQL, runs migrations and the repeatable seed, then serves the web build and API on port 3000. PostgreSQL data persists in the `postgres_data` named volume.

Demo accounts use the password `VietCalendarDemo`. Sign in as `admin@vietcalendar.local`, `linh@vietcalendar.local`, or `minh@vietcalendar.local` (New York).

## Local development

Use Node.js 22.13 or newer, Corepack, and Rust 1.95 or newer. Stop the Compose app if it is running before starting the development API on the same port.

```sh
corepack enable
pnpm install --frozen-lockfile
docker compose up -d --wait postgres mailpit
cargo run --locked --manifest-path apps/api-rs/Cargo.toml
```

Run `pnpm dev` in a second terminal and open [Vite](http://localhost:5173). Vite proxies `/healthz` and `/api/v1` to Axum on port 3000. The server runs migrations and the demo seed before accepting requests. Set `DATABASE_URL` to use a different PostgreSQL database or `SEED_DEMO=0` to skip demo data.

| Host port | Service                                     |
| --------- | ------------------------------------------- |
| 3000      | Axum API and, in Compose, the built web app |
| 5173      | Vite development server                     |
| 5432      | PostgreSQL                                  |
| 1025      | Mailpit SMTP                                |
| 8025      | Mailpit web UI                              |

All published ports bind to loopback. Inside Compose, connect to SMTP at `mailpit:1025`. Use `APP_PORT`, `POSTGRES_PORT`, `SMTP_PORT`, and `MAILPIT_PORT` to override host mappings. Set `PUBLIC_URL` to the browser-facing origin when changing the app port so email links open the right server.

The built app (not the Vite dev server) installs as a PWA. A service worker keeps the app shell and the browser keeps read-only snapshots of what the signed-in account has viewed; signing out or switching account erases them.

## Workspace checks

Run `pnpm gen` after changing `docs/api-contract.yaml` and commit the resulting files under `packages/shared/src/generated/`. CI checks for drift. Run `pnpm lint`, `pnpm test`, and `pnpm build` from the workspace root.

Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked` from `apps/api-rs`.

With the Compose app running, install the browser engines with `pnpm --filter @vietcalendar/web exec playwright install --with-deps chromium webkit`, then run `pnpm qa:contract` and `pnpm --filter @vietcalendar/web e2e`. Set `E2E_BASE_URL` and `MAILPIT_URL` to test alternate ports. `pnpm --filter @vietcalendar/web screenshots` refreshes `apps/web/screenshots/`.

Add ordered SQL migrations under `apps/api-rs/migrations/` and register them in `apps/api-rs/src/db.rs`. Keep applied migrations immutable and write repeatable demo data in `apps/api-rs/seed.sql`.
