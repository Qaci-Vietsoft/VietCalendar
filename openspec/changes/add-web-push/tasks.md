## 1. Schema and OpenAPI contract

- [ ] 1.1 Add migration creating `push_subscription` table indexed by `user_id` and unique on `endpoint`.
- [ ] 1.2 Add `/push/vapid-public-key`, `/push/subscriptions`, `/push/subscriptions/{id}` and `/push/test` to `docs/api-contract.yaml` and run `pnpm gen`.

## 2. Backend VAPID sender and alarm integration (`apps/api-rs`)

- [ ] 2.1 Implement VAPID config loading (gracefully disabled when unset) and push subscription CRUD + test-notification endpoints.
- [ ] 2.2 Integrate Web Push delivery into `apps/api-rs/src/alarms.rs` for due event and task reminders, deleting subscriptions that return `404`/`410`.
- [ ] 2.3 Add Rust tests covering subscription CRUD, user isolation, disabled-VAPID fallback and `410` stale subscription pruning.

## 3. PWA Service Worker and Settings UI (`apps/web`)

- [ ] 3.1 Update the PWA Service Worker to display Vietnamese push notifications on `push` events and focus/open the target event or task URL on `notificationclick`.
- [ ] 3.2 Add "Thông báo đẩy (Web Push)" toggle, test button and iOS Home Screen guidance in Settings, and unsubscribe on logout.
- [ ] 3.3 Verify live Web Push delivery on desktop browser, Android Chrome and installed iOS Safari PWA on the Test MVP HTTPS URL.
