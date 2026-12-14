# Change: Add native OS desktop notifications, production email reminders

## Why

Currently VietCalendar only shows in-app notices while a window is open and sends email to local Mailpit without TLS or authentication. Wave 1 requires reliable device notifications (firing on time even when minimized or offline) and real email reminders.

## What Changes

- Add native OS desktop notifications directly in the Rust `egui` client (`apps/desktop`), backed by a background `tokio` upcoming-alarm scheduler reading from the local SQLite cache so reminders fire on time even when offline or minimized.
- Upgrade `apps/api-rs/src/mail.rs` to support production SMTP with STARTTLS/TLS, username/password authentication, configurable `SMTP_FROM`, exponential backoff, and bounded retries (fixing infinite retry on permanent SMTP errors).
- Add user notification preferences (desktop OS alert toggle, test notification button, and per-event selection of the email channel) in Settings.

## Capabilities

- **Modified:** `tasks-notifications`

## Impact

- `apps/desktop`: Rust native OS notification adapter, local `tokio` alarm scheduler reading from SQLite cache, click-to-focus event deep link.
- `apps/api-rs`: `mail.rs` TLS/Auth SMTP transport & retry cap; occurrence reminder metadata in `docs/api-contract.yaml`.
- `apps/desktop`: Settings notification controls and native OS notification permissions.

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw): row 7 (Home — Reminders / Notifications).
- WBS (`WBS & Gantt`): 7.2 (Home).
- Related ADR: [Desktop ADR](../../../docs/adr/0002-egui-desktop-client.md).

## Non-Goals

F-Eco notification delivery, stranger invitation approval, and bundled mail delivery infrastructure are out of scope.
