## 1. Schema and OpenAPI contract

- [ ] 1.1 Add migration for `oauth_account`, `google_calendar_link`, `google_event_mapping` and `google_sync_outbox` tables, allowing passwordless (`password_hash IS NULL`) OAuth-only users.
- [ ] 1.2 Add `/auth/google/*` and `/integrations/google/*` endpoints to `docs/api-contract.yaml` and run `pnpm gen`.

## 2. Backend Google Sign-In (`apps/api-rs`)

- [ ] 2.1 Implement `GET /auth/google/start` (PKCE + `HttpOnly` `state` cookie) and `GET /auth/google/callback` (ID token verification, isolated personal org creation for new users, `email_verified_at` auto-set).
- [ ] 2.2 Gracefully disable Google OAuth buttons when `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET` are unset so local Compose and CI remain self-contained.

## 3. Backend two-way Google Calendar sync (`apps/api-rs`)

- [ ] 3.1 Implement AES-256-GCM token encryption (`OAUTH_TOKEN_KEY`), incremental Calendar scope authorization, calendar list/selection and disconnect endpoints.
- [ ] 3.2 Implement initial sync + periodic `syncToken` polling worker (handling `410 Gone` full re-sync and `invalid_grant` → `needs_reauth`) and outbound push queue with etag loop prevention.
- [ ] 3.3 Add Rust tests using a mock Google OAuth/Calendar HTTP server covering sign-in, two-way create/update/delete, `410` syncToken reset, `invalid_grant` `needs_reauth` and disconnect cleanup.

## 4. Web UI (`apps/web`)

- [ ] 4.1 Add "Đăng nhập bằng Google" button on login/register screens (hidden when Google OAuth is disabled).
- [ ] 4.2 Add Google Calendar sync panel in Settings (connect, pick calendars, manual "Đồng bộ ngay", reconnect alert on `needs_reauth`, disconnect).
- [ ] 4.3 Verify end-to-end Google Sign-In and two-way sync live on the Test MVP HTTPS URL with allowlisted test users.
