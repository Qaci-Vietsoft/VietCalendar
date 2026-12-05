# Rust API handoff

VietCalendar now runs its HTTP API and serves the built PWA from an Axum process. The server registers every API operation and validates request bodies and query strings from the existing OpenAPI document. The React app and generated client use the same routes, payloads and session cookie.

The migration runner uses the existing `schema_migrations` table, advisory lock and migration filenames. The SQL and seed moved byte-for-byte into `apps/api-rs` after the Compose verification passed. Demo credentials still use the original PostgreSQL bcrypt implementation with the SHA-256 password prehash. A separate advisory lock serializes API writes and alarm processing, and PostgreSQL exclusion constraints enforce room and schedule reservation overlap. Read transactions use a repeatable snapshot. The SMTP sender locks outbox rows with `FOR UPDATE SKIP LOCKED` and preserves the retry schedule.

Recurrence expansion uses the supported RRULE parts on the event's local calendar. It skips DST gaps without decrementing occurrence counts, keeps elapsed duration for timed events and keeps civil duration for all-day events. The lunar conversion uses civil new-moon and solar-term tables generated with the same Astronomy Engine release as the TypeScript implementation. The Rust and TypeScript test suites use common leap-month and recurrence fixtures in `packages/shared/test/calendar-fixtures.json`. Regenerate the ephemeris with `node apps/api-rs/scripts/generate-ephemeris.mjs` after installing the workspace dependencies.

## Local verification

```sh
cargo fmt --manifest-path apps/api-rs/Cargo.toml --check
cargo clippy --manifest-path apps/api-rs/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path apps/api-rs/Cargo.toml --locked
pnpm qa:openapi
pnpm lint
pnpm test
pnpm build

export APP_PORT=3021 POSTGRES_PORT=5421 SMTP_PORT=1026 MAILPIT_PORT=8026
export PUBLIC_URL=http://127.0.0.1:3021
export E2E_BASE_URL="$PUBLIC_URL" MAILPIT_URL=http://127.0.0.1:8026
docker compose -p vietcalendar-rust up -d --build --wait
pnpm qa:contract
python3 apps/api-rs/scripts/check-mail.py
pnpm --filter @vietcalendar/web exec playwright install --with-deps chromium webkit
pnpm --filter @vietcalendar/web e2e
```

`PUBLIC_URL` determines links sent in email and returned for public bookings. The development Vite proxy still targets port 3000. For isolated full-stack verification use the Compose port overrides above. The new runtime image contains the Rust server, static web files and curl for the Compose health check.

The OpenAPI file was used as written. JSON Schema error messages now come from the Rust validator and can differ in wording from Fastify's messages. The status codes and `{code,message}` fields are preserved for the tested requests.

## Verification results

- Rust unit tests, rustfmt and Clippy passed on Rust 1.95. TypeScript lint, build and tests passed.
- The Compose-based OpenAPI contract check and Mailpit invitation, booking and alarm checks passed. The full Playwright suite passed all 29 tests across desktop Chromium, phone Chromium and iPhone WebKit.
- A temporary HTTP adapter ran nine legacy API integration scenarios against Rust with an existing migration history. Those scenarios passed, including concurrent booking and reservation requests, failed-move rollback, and ICS exception round-trips. The separate Mailpit and Playwright checks exercised the live alarm worker.
