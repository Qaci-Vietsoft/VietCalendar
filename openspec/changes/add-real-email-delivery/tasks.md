## 1. Outbox schema migration

- [ ] 1.1 Add migration adding `status` (`pending`, `sending`, `sent`, `dead_letter`), `attempts`, `last_error`, `sent_at` and `dead_at` columns plus partial index on `mail_outbox(next_attempt) WHERE status = 'pending'`.

## 2. Mail transport and worker (`apps/api-rs/src/mail.rs`)

- [ ] 2.1 Implement `SMTP_TLS` (`none`, `starttls`, `tls`), `SMTP_USER`/`SMTP_PASS` authentication and `MAIL_FROM` configuration while keeping Mailpit plaintext mode working for local Compose.
- [ ] 2.2 Add optional Resend HTTP transport selected by `MAIL_TRANSPORT=resend`.
- [ ] 2.3 Refactor outbox polling to claim batches (up to 5 messages) in a short transaction before network I/O so SMTP latency never blocks calendar writes.
- [ ] 2.4 Classify permanent vs. transient failures, apply exponential backoff, transition exhausted/permanent failures to `dead_letter`, and enforce `MAIL_DAILY_LIMIT` with priority for auth emails.

## 3. Verification

- [ ] 3.1 Add Rust tests for outbox claim/backoff/dead-letter transitions and permanent SMTP 5xx handling.
- [ ] 3.2 Verify existing `apps/api-rs/scripts/check-mail.py` passes against Mailpit and document live Gmail SMTP smoke-test steps in `.env.example`.
