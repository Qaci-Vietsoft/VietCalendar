# Design: Web Push notifications (VAPID)

## Key Decisions

1. **Zero-cost VAPID architecture:**
   - Generate a P-256 VAPID key pair once and pass via `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY`, `VAPID_SUBJECT` (`mailto:...`).
   - Send encrypted RFC 8291 payloads directly from `apps/api-rs` using `web-push` crate to browser push services (FCM, Mozilla autopush, Apple Web Push).
   - If VAPID env vars are unset (e.g., local HTTP dev), gracefully disable push (`GET /push/vapid-public-key` returns `enabled: false`) without breaking local Compose or CI.

2. **Subscription lifecycle and cleanup:**
   - Store `push_subscription(id, user_id, endpoint UNIQUE, p256dh, auth, user_agent, created_at, last_used_at)`.
   - On logout (`POST /auth/logout`), the web client unsubscribes or calls `DELETE /push/subscriptions/{id}` so another user signing in on the same browser does not receive the previous account's reminders.
   - When a push service responds `404` or `410 Gone`, the backend deletes the stale subscription row immediately.

3. **iOS Safari PWA ergonomics:**
   - iOS Safari exposes `Notification` / `PushManager` only when running in standalone Home Screen mode (`display-mode: standalone`). The Settings UI detects iOS non-standalone mode and displays a short Vietnamese instruction to tap Share → "Thêm vào Màn hình chính".
