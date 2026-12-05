# Rust API handoff

VietCalendar now runs its HTTP API and serves the built PWA from an Axum process. The server registers every API operation and validates request bodies and query strings from the existing OpenAPI document. The React app and generated client use the same routes, payloads and session cookie.

The migration runner uses the existing `schema_migrations` table and migration advisory lock. Demo credentials use PostgreSQL bcrypt with the SHA-256 password prehash. Login and registration run password work outside write transactions with four concurrent password queries per instance. A separate advisory lock serializes calendar and booking writes. PostgreSQL exclusion constraints enforce room and schedule reservation overlap. Read transactions use a repeatable snapshot.

Alarm expansion runs before the write lock. Each event commits its deduplicated deliveries independently after checking the event revision and owner timezone. The outbox claims messages in short transactions with `FOR UPDATE SKIP LOCKED`. If a sender crashes after SMTP accepts a message, the lease permits retry and SMTP can deliver a duplicate. An edit can supersede a queued message while its SMTP delivery is in flight. ICS parsing and validation run before the write lock, with calendar access checked again before the bulk insert.

Recurrence expansion uses the supported RRULE parts on the event's local calendar. It skips DST gaps without decrementing occurrence counts, keeps elapsed duration for timed events and keeps civil duration for all-day events. The lunar conversion uses civil new-moon and solar-term tables generated with the same Astronomy Engine release as the TypeScript implementation. The Rust and TypeScript test suites use common leap-month and recurrence fixtures in `packages/shared/test/calendar-fixtures.json`. Regenerate the ephemeris with `node apps/api-rs/scripts/generate-ephemeris.mjs` after installing the workspace dependencies.

## Rust API review fixes

- B1 and B2 cap reminders at 40,320 whole minutes and suggestion durations at 1–1,440 whole minutes. Migration 007 normalizes valid legacy reminder offsets and removes unsupported offsets.
- S1 and S2 move bcrypt out of the write lock and link managed directory members in the organizer's organization automatically. Managed affiliation comes from an administrator role, department assignment or managed group membership. Open registration grants none of these. Other signed-in recipients claim each event when submitting an RSVP or proposed time through its emailed link.
- S6 and S7 enforce the host's calendar access for public bookings and visitor reschedules. Host moves and deletions update the booking and notify the visitor. Visitor reschedules update reservations, alarms and guest invitations through the event write path.
- S8 through S10 preserve the cutoff on truncated series, synchronize guest lists on replacements, and remove empty series when a cut starts at the first occurrence.
- S11 through S13 protect resource calendars, enqueue guest and visitor cancellations before calendar deletion, and preserve timezone and exception data in recurring invitation attachments. Lunar invitations explain the recurrence in the email.
- S14 and S15 cap ICS imports at 500 event components and series at 500 exceptions. Recurrence windows cover 1900–2099. Expansion skips prior dates where count semantics allow and stops with a validation error when it exhausts a shared scan or occurrence budget.
- QA M1 B4 and B6 declare login 401, almanac 422 and the API document license.
- Final QA F4 matches occurrence titles, descriptions and locations regardless of accents, case and Vietnamese đ/Đ.

Deferred for local demo use are S3 abuse and rate limits, S4 production demo seed defaults, S5 HTTPS Origin and Secure cookies, and S16 broader refactoring and typing. Set `SEED_DEMO=0` to disable seeding for a fresh database. Both the API process and Compose default to seeding.

## Local verification

```sh
cargo fmt --manifest-path apps/api-rs/Cargo.toml --check
cargo clippy --manifest-path apps/api-rs/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path apps/api-rs/Cargo.toml --locked
pnpm qa:openapi
pnpm lint
pnpm test
pnpm build

export APP_PORT=3071 POSTGRES_PORT=5471 SMTP_PORT=1071 MAILPIT_PORT=8071
export PUBLIC_URL=http://127.0.0.1:3071 COMPOSE_PROJECT_NAME=vietcalendar-review-final
export E2E_BASE_URL="$PUBLIC_URL" MAILPIT_URL=http://127.0.0.1:8071
docker compose up -d --build --wait
pnpm qa:contract
python3 apps/api-rs/scripts/check-mail.py
python3 apps/api-rs/scripts/check-review.py
pnpm --filter @vietcalendar/web exec playwright install --with-deps chromium webkit
pnpm --filter @vietcalendar/web e2e
```

`PUBLIC_URL` determines links sent in email and returned for public bookings. The development Vite proxy still targets port 3000. For isolated full-stack verification use the Compose port overrides above. The new runtime image contains the Rust server, static web files and curl for the Compose health check.

JSON Schema error messages come from the Rust validator and can differ in wording from Fastify's messages. The API uses the `{code,message}` error response format.

The review branch passed all six Rust tests, the Compose contract and backend regression scripts, and all 40 Playwright tests across desktop Chromium, phone Chromium and iPhone WebKit. The invitation Playwright test uses a seeded colleague to exercise immediate access. The two M2 screenshot tests passed with fresh guests who claim the mailed link during setup.

## Original Rust cutover verification

- Rust unit tests, rustfmt and Clippy passed on Rust 1.95. TypeScript lint, build and tests passed.
- The Compose-based OpenAPI contract check and Mailpit invitation, booking and alarm checks passed. The full Playwright suite passed all 29 tests across desktop Chromium, phone Chromium and iPhone WebKit.
- A temporary HTTP adapter ran nine legacy API integration scenarios against Rust with an existing migration history. Those scenarios passed, including concurrent booking and reservation requests, failed-move rollback, and ICS exception round-trips. The separate Mailpit and Playwright checks exercised the live alarm worker.
