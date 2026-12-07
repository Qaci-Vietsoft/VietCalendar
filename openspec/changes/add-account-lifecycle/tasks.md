## 1. Schema and OpenAPI contract

- [ ] 1.1 Add migration for `app_user.email_verified_at`, `app_user.consent_accepted_at`, `app_user.consent_version` and `auth_token` table.
- [ ] 1.2 Add `/auth/verify-email`, `/auth/resend-verification`, `/auth/forgot-password`, `/auth/reset-password`, `/auth/logout-all`, `/me/password`, `/me/export` and `DELETE /me` to `docs/api-contract.yaml` and run `pnpm gen`.

## 2. Backend lifecycle endpoints (`apps/api-rs`)

- [ ] 2.1 Require `consentAccepted: true` on `/auth/register`, record `consent_accepted_at`/`consent_version`, issue a verification token and enqueue verification mail.
- [ ] 2.2 Implement `POST /auth/verify-email`, `POST /auth/resend-verification` and enforce `email_verified_at` gating on guest invites, public schedules and org invites.
- [ ] 2.3 Implement `POST /auth/forgot-password` (non-enumerating), `POST /auth/reset-password` (revoking existing sessions), `POST /me/password`, `POST /auth/logout-all` and periodic expired-session cleanup.
- [ ] 2.4 Implement `GET /me/export` and `DELETE /me` (password confirmation, sole-owner guard, cancellation emails, full personal data cleanup).

## 3. Web UI and legal pages (`apps/web`)

- [ ] 3.1 Add Vietnamese Privacy Policy (`web route /privacy`) and Terms of Service (`web route /terms`) detailing collected data, session-only cookies, third-party processors and Decree 13/2023 rights.
- [ ] 3.2 Add unchecked consent checkbox on registration, email verification banner/handler (`web route /verify-email`), forgot/reset password views (`web route /reset-password`) and Account & Security controls (change password, logout all devices, export data, delete account).
- [ ] 3.3 Add Rust integration tests and Playwright E2E covering register + consent, verify email, forgot/reset password, export and account deletion.
