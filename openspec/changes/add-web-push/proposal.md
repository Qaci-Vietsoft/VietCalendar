# Change: Add Web Push notifications (VAPID) for event and task reminders

## Why

In-app notifications only alert users while a VietCalendar tab is open, and email reminders are slow for 10-minute meeting alerts. Web Push with self-generated VAPID keys is 100% free, requires no third-party paid service, works on desktop browsers, Android Chrome and iOS Safari 16.4+ PWAs (installed to Home Screen), and is in MVP-3 scope per the 07/12/2026 decision.

## What Changes

- Add VAPID key configuration (`VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY`, `VAPID_SUBJECT`) and endpoint `GET /push/vapid-public-key`.
- Add per-device push subscription management (`POST /push/subscriptions`, `DELETE /push/subscriptions/{id}`, `POST /push/test`) scoped to the authenticated user.
- Extend the alarm worker (`apps/api-rs/src/alarms.rs`) to deliver due event and task reminders via Web Push alongside in-app/email channels, automatically pruning expired (`404`/`410`) push endpoints.
- Extend the PWA Service Worker (`apps/web`) to handle `push` and `notificationclick` events (opening the relevant event or task) and add a notification permission & test toggle in Settings (with Vietnamese iOS Home Screen install guidance when needed).

## Capabilities

- **Modified:** `tasks-notifications`, `pwa-offline`

## Impact

- `apps/api-rs`: migration for `push_subscription` table; Web Push VAPID sender; `alarms.rs` push dispatch; routes in `routes.rs`.
- `docs/api-contract.yaml` and `packages/shared`: `/push/vapid-public-key`, `/push/subscriptions`, `/push/subscriptions/{id}`, `/push/test`.
- `apps/web`: Service Worker `push` / `notificationclick` listeners, Push permission & device toggle in Settings.
