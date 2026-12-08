## 1. Production SMTP email reminders (`apps/api-rs`)

- [ ] 1.1 Extend `apps/api-rs/src/mail.rs` with TLS/STARTTLS, SMTP authentication (`SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASS`, `SMTP_FROM`), exponential backoff, and max retry limit (`outbox` dead-letter state).
- [ ] 1.2 Add unit tests verifying bounded retries and permanent-error handling.

## 2. Native desktop notifications (`apps/desktop`)

- [ ] 2.1 Implement the Rust native OS notification adapter and background `tokio` alarm scheduler in `apps/desktop` for upcoming cached occurrences (refreshing on sync and surviving offline periods).
- [ ] 2.2 Handle notification click to focus the VietCalendar window and open the target event occurrence.

## 3. F-Eco notification integration and Settings UI

- [ ] 3.1 Add configurable F-Eco notification delivery adapter in `apps/api-rs/src/alarms.rs` (gracefully disabled when unconfigured).
- [ ] 3.2 Expose notification channel preferences (`desktopNotifications`, `emailReminders`) in `docs/api-contract.yaml` and `apps/web/src/components/SettingsDialog.tsx`.
