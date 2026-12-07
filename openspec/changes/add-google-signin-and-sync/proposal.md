# Change: Add Google OAuth sign-in and two-way Google Calendar sync

## Why

Per the 07/12/2026 decision, Google Sign-In and two-way Google Calendar sync are part of the MVP so Vietnamese users can adopt VietCalendar alongside their existing Google Calendar without manual double-entry. In the free Test MVP (no custom domain yet), Google OAuth runs in **Testing mode** (up to 100 allowlisted test users, no Google verification required) with incremental `syncToken` polling; when upgraded to a verified Production domain later, the same integration scales without redesign.

## What Changes

- **Google Sign-In (OIDC / OAuth 2.0):** Add `GET /auth/google/start` and `GET /auth/google/callback` (using PKCE + `state` CSRF cookie) to sign in or register users with verified Google emails (`email_verified = true`), creating an isolated personal workspace on first sign-in and linking by verified email when appropriate.
- **Two-way Google Calendar Sync:** Allow authenticated users to connect their Google account with `https://www.googleapis.com/auth/calendar.events` scope (`POST /integrations/google/connect`), select Google calendars to link, perform initial full import + incremental two-way synchronization (`syncToken` polling every 1–5 minutes for free Test MVP; optional push webhook when a verified custom domain is configured), and disconnect cleanly (`DELETE /integrations/google`).
- **Testing-mode token expiry UX:** Surface clear Vietnamese reconnect status (`needsReauth`) whenever Google's 7-day Testing-mode refresh-token expiry returns `invalid_grant`, without losing sync mappings.

## Capabilities

- **Added:** `google-calendar-sync`
- **Modified:** `auth-sessions`

## Impact

- `apps/api-rs`: migration for `oauth_account`, `google_calendar_link`, `google_event_mapping` (with encrypted token storage using `OAUTH_TOKEN_KEY`); OAuth/PKCE handlers and background two-way sync worker.
- `docs/api-contract.yaml` and `packages/shared`: `/auth/google/start`, `/auth/google/callback`, `/integrations/google` (`GET`, `DELETE`), `/integrations/google/calendars`, `/integrations/google/sync`.
- `apps/web`: "Đăng nhập bằng Google" button on login/register, Google Calendar integration tab in Settings (connect, choose calendars, sync status, reconnect banner on `needsReauth`, disconnect).
