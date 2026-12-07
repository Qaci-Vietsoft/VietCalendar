# Change: Harden public HTTPS security, rate limits and demo seed defaults

## Why

Findings S3, S4 and S5 in `docs/review/api-rs.md` block exposing VietCalendar to the public internet: HTTPS browser writes currently return `403` because `Origin` is only matched against `http://{Host}`, session cookies lack `Secure`, `SEED_DEMO` defaults to seeding `admin@vietcalendar.local` with a public password, and unauthenticated auth/booking/mail paths have no rate limits or payload bounds (which would quickly exhaust free email quotas or allow brute-force attacks).

## What Changes

- Fix **S5**: validate mutating request `Origin` against the origin of `PUBLIC_URL`, set the `Secure` attribute on session cookies whenever `PUBLIC_URL` uses `https://`, and send baseline HTTP security headers (`X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Content-Security-Policy: frame-ancestors 'none'`).
- Fix **S4**: default `SEED_DEMO=0` in `apps/api-rs` and `Dockerfile`, keeping `SEED_DEMO=1` only in local `docker-compose.yml`.
- Fix **S3**: add IP and account rate limiting on `/auth/register`, `/auth/login`, password reset, `/public/{slug}/bookings` and outbound mail sending; enforce minimum password length of 8 characters; add contract `maxLength`/`maxItems` caps (guest list size, text fields) and lightweight bot protection (honeypot/min-submit-time for free Test MVP, optional Cloudflare Turnstile hook for custom domains).

## Capabilities

- **Added:** `public-security`
- **Modified:** `booking-pages`

## Impact

- `apps/api-rs`: `http.rs` (Origin check, security headers, rate-limit middleware), `routes.rs` (cookie `Secure` flag, password length validation), `main.rs` (`SEED_DEMO` default), `schedules.rs` (booking abuse limits).
- `Dockerfile` and `docker-compose.yml`: `SEED_DEMO=0` default in image, `SEED_DEMO=1` in local dev Compose.
- `docs/api-contract.yaml` and `packages/shared`: password `minLength: 8`, string `maxLength` and `guests` `maxItems` constraints.
