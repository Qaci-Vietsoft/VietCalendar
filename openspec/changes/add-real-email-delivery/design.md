# Design: Real transactional email delivery

## Key Decisions

1. **Transport abstraction (`MailTransport` trait):**
   - `SmtpTransport`: uses `lettre` (or `async-smtp`) with configurable `SMTP_TLS=none|starttls|tls` and optional `SMTP_USER`/`SMTP_PASS`.
     - Local dev: `SMTP_HOST=mailpit`, `SMTP_PORT=1025`, `SMTP_TLS=none` (preserves existing Mailpit CI/E2E tests unchanged).
     - Free Test MVP (no custom domain): `SMTP_HOST=smtp.gmail.com`, `SMTP_PORT=587`, `SMTP_TLS=starttls`, `SMTP_USER=<test-gmail>`, `SMTP_PASS=<app-password>`, `MAIL_FROM="VietCalendar <test-gmail>"`.
   - `HttpTransport` (optional, e.g., Resend API): enabled when `MAIL_TRANSPORT=resend` + `RESEND_API_KEY` + custom domain `MAIL_FROM`.

2. **Non-blocking outbox claiming and bounded retries:**
   - Replace `FOR UPDATE` held across network I/O with a short claim transaction:
     `UPDATE mail_outbox SET status = 'sending', attempts = attempts + 1, next_attempt = now() + interval '60 seconds' WHERE id IN (SELECT ... FOR UPDATE SKIP LOCKED LIMIT 5) RETURNING *`.
   - After transport send:
     - On success: `DELETE` or mark `status = 'sent'`.
     - On 5xx permanent SMTP error (e.g., invalid mailbox) or `attempts >= MAIL_MAX_ATTEMPTS` (default 5): mark `status = 'dead_letter'`, record `last_error` and `dead_at`, emit a structured error log.
     - On 4xx / network timeout: set `status = 'pending'` and `next_attempt = now() + backoff(attempts)` (30s, 2m, 10m, 30m).

3. **Free-tier quota protection:**
   - Track sent count in the last 24 hours; if `MAIL_DAILY_LIMIT` (default 450 in Test MVP) is reached, defer low-priority reminders while still allowing auth verification/reset mail up to an emergency reserve, and log a warning alert.
