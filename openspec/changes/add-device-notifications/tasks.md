## 1. Production SMTP email reminders (`apps/api-rs`)

- [x] 1.1 Extend `apps/api-rs/src/mail.rs` with TLS/STARTTLS, SMTP authentication (`SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASS`, `SMTP_FROM`), exponential backoff, and max retry limit (`outbox` dead-letter state).
- [x] 1.2 Add unit tests verifying bounded retries and permanent-error handling.

## 2. Native desktop notifications (`apps/desktop`)

- [x] 2.1 Implement the Rust native OS notification adapter and background `tokio` alarm scheduler in `apps/desktop` for upcoming cached occurrences (refreshing on sync and surviving offline periods).
- [x] 2.2 Handle notification click to focus the VietCalendar window and open the target event occurrence.

## 3. Notification controls and help

- [x] 3.1 Keep the desktop Settings toggle and test notification, and expose email as a per-event reminder channel.
- [x] 3.2 Document desktop reminder setup and SMTP configuration.
