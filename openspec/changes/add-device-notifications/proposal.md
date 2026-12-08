# Change: Add native OS desktop notifications, production email reminders, and F-Eco notification integration

## Why

Currently VietCalendar only shows in-app notices while a window is open and sends email to local Mailpit without TLS or authentication. Wave 1 requires reliable device notifications (firing on time even when minimized or offline), real email reminders, and integration with F-Eco notifications.

## What Changes

- Add native OS desktop notifications via the Tauri notification plugin in `apps/desktop`, backed by a local upcoming-alarm scheduler synced from the server so reminders fire on time even when offline or minimized.
- Upgrade `apps/api-rs/src/mail.rs` to support production SMTP with STARTTLS/TLS, username/password authentication, configurable `SMTP_FROM`, exponential backoff, and bounded retries (fixing infinite retry on permanent SMTP errors).
- Add a server-side notification dispatcher interface to forward eligible calendar alerts (invites, reminders) to F-Eco's notification channel when configured.
- Add user notification preferences (desktop OS alert toggle, email reminder toggle, test notification button) in Settings.

## Capabilities

- **Modified:** `tasks-notifications`

## Impact

- `apps/desktop`: Tauri notification plugin, local alarm timer reading from SQLite cache, click-to-focus event deep link.
- `apps/api-rs`: `mail.rs` TLS/Auth SMTP transport & retry cap; `alarms.rs` F-Eco notification hook; settings schema in `docs/api-contract.yaml`.
- `apps/web`: Settings notification controls and permission request prompt.
