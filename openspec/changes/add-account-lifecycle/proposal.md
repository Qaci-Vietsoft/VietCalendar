# Change: Add account lifecycle, email verification, password reset, data export and Decree 13/2023 compliance

## Why

Public users cannot safely use VietCalendar without email verification (preventing fake accounts and protecting free email quotas), password recovery (preventing permanent lockout), password change and multi-device session revocation, self-service account deletion, personal data export, and Vietnamese Privacy Policy / Terms with explicit consent required by Vietnam Decree 13/2023/NĐ-CP.

## What Changes

- Add email verification on registration (`POST /auth/verify-email`, `POST /auth/resend-verification`) and gate outbound email-producing features (sending invitations, publishing booking pages, inviting org members) until the user's email is verified.
- Add forgot-password and one-time expiring reset token flow (`POST /auth/forgot-password`, `POST /auth/reset-password`, web route `/reset-password`) that revokes existing sessions on reset.
- Add change-password (`POST /me/password`), "Sign out of all devices" (`POST /auth/logout-all`) and periodic cleanup of expired sessions.
- Add self-service permanent account deletion (`DELETE /me` with password confirmation) that cancels organized events/bookings with cancellation mail, handles leaving or transferring team organizations, and deletes the user's personal organization and data.
- Add full personal data export (`GET /me/export`) downloading calendars (`.ics`), contacts, tasks, notifications and settings in a ZIP/JSON bundle.
- Add public Vietnamese Privacy Policy (`web route /privacy`) and Terms of Service (`web route /terms`), plus an unchecked explicit consent checkbox on registration storing `consent_accepted_at` and `consent_version`.

## Capabilities

- **Modified:** `auth-sessions`

## Impact

- `apps/api-rs`: migration adding `email_verified_at`, `consent_accepted_at`, `consent_version` on `app_user` and `auth_token` table (`verify_email`, `reset_password`); routes in `routes.rs`; background expired-session pruning.
- `docs/api-contract.yaml` and `packages/shared`: new `/auth/verify-email`, `/auth/resend-verification`, `/auth/forgot-password`, `/auth/reset-password`, `/auth/logout-all`, `/me/password`, `/me/export`, `DELETE /me`.
- `apps/web`: registration consent checkbox, email verification banner/page, forgot/reset password pages, Account & Security settings actions, static/rendered Vietnamese `/privacy` and `/terms` pages.
