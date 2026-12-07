# Change: Add real transactional email delivery with TLS, auth and retry bounds

## Why

The current mailer in `apps/api-rs/src/mail.rs` only speaks unauthenticated plaintext SMTP to local Mailpit, holds an outbox row lock during network I/O (S14), and retries permanent failures forever. Real email delivery is required for account verification, password reset, organization invites, meeting invitations and public bookings — and must work for free without a custom domain in the Test MVP (e.g., Gmail SMTP + App Password) while cleanly supporting Resend/Brevo when a custom domain is added later.

## What Changes

- Support configurable mail transports via environment variables: `smtp` (with `STARTTLS`/SMTPS TLS and username/password auth, compatible with Gmail SMTP App Password and local Mailpit when TLS/auth are disabled) and `http` (for Resend/Brevo HTTP API when a custom domain is available).
- Claim outbox rows with an explicit lease (`next_attempt` / `locked_until`) before network I/O so slow SMTP servers never block concurrent calendar writes (fixing the mail portion of S14).
- Add exponential backoff, a maximum retry count (`max_attempts`, e.g. 5), permanent-vs-transient error classification and a `dead_letter` status so bad addresses stop retrying instead of looping forever.
- Enforce a configurable daily outbound quota guard (e.g. `MAIL_DAILY_LIMIT=450` for Gmail's 500/day ceiling) with clear structured logging.

## Capabilities

- **Added:** `email-delivery`
- **Modified:** `invitations-rsvp`, `tasks-notifications`

## Impact

- `apps/api-rs`: `mail.rs` (TLS/Auth SMTP + HTTP transport abstraction, outbox claim/lease, backoff, dead-letter, daily quota), new migration adding `status`, `attempts`, `last_error`, `dead_at` columns to `mail_outbox`.
- `docker-compose.yml` / deployment `.env.example`: `MAIL_TRANSPORT`, `SMTP_TLS`, `SMTP_USER`, `SMTP_PASS`, `MAIL_FROM`, `MAIL_REPLY_TO`, `MAIL_DAILY_LIMIT`.
