## ADDED Requirements

### Requirement: HTTPS origin validation, secure cookies and security headers

The API SHALL validate browser mutating requests (`POST`, `PUT`, `PATCH`, `DELETE`) against the origin of `PUBLIC_URL`, set the `Secure` flag on session cookies whenever `PUBLIC_URL` uses `https://`, and send `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer` and `Content-Security-Policy: frame-ancestors 'none'` on HTTP responses.

#### Scenario: Browser write over HTTPS

- **WHEN** `PUBLIC_URL` is `https://calendar.example.ts.net` and a browser sends a mutating request with `Origin: https://calendar.example.ts.net`
- **THEN** the API accepts the request, issues session cookies with `HttpOnly; SameSite=Lax; Secure` and includes the required security headers.

#### Scenario: Reject mismatched origin

- **WHEN** a browser sends a mutating request with an `Origin` different from `PUBLIC_URL`
- **THEN** the API rejects the request with `403`.

### Requirement: Safe demo seeding default

The API binary and container image SHALL NOT seed demo accounts or demo data unless `SEED_DEMO` is explicitly enabled (`1` or `true`).

#### Scenario: Start container without SEED_DEMO

- **WHEN** the server starts with `SEED_DEMO` unset or `0`
- **THEN** no `admin@vietcalendar.local` account or demo organization fixtures are created.

### Requirement: Public abuse and rate limits

The API SHALL enforce rate limits keyed by client IP and target email on authentication and public booking endpoints (returning `429` with `Retry-After`), SHALL require passwords of at least 8 characters, and SHALL enforce contract bounds on field lengths and event guest counts (`<= 100`).

#### Scenario: Exceed login or booking rate limit

- **WHEN** a client exceeds the configured request threshold on `/auth/login` or `/public/{slug}/bookings`
- **THEN** subsequent requests are rejected with `429` and a `Retry-After` header without triggering bcrypt or outbound mail.

#### Scenario: Reject weak password or oversized guest list

- **WHEN** a caller submits a password shorter than 8 characters to `/auth/register` or more than 100 guests on `/events`
- **THEN** the API rejects the request with `422`.
