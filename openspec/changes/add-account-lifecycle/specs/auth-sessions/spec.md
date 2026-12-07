## ADDED Requirements

### Requirement: Email verification

The system SHALL send an expiring verification link on registration via `/auth/register` and `/auth/resend-verification`, mark the account verified upon `POST /auth/verify-email` (or web route `/verify-email`), and reject outbound-mail features (sending guest invitations, publishing booking pages and issuing organization invitations) with `403` until the email is verified.

#### Scenario: Verify email before sending external invitations

- **WHEN** an unverified user tries to invite an external guest or publish a booking page
- **THEN** the API rejects the request with `403` until the user completes verification via `/auth/verify-email`.

### Requirement: Password reset and change

The system SHALL provide a non-enumerating password reset request via `POST /auth/forgot-password`, single-use 30-minute reset confirmation via `POST /auth/reset-password` (revoking all active sessions), and authenticated password change via `POST /me/password`.

#### Scenario: Reset a forgotten password

- **WHEN** a user requests a reset via `POST /auth/forgot-password` and submits the emailed token with a new password (`>= 8` characters) to `POST /auth/reset-password`
- **THEN** the password is updated, prior sessions are invalidated and the token cannot be reused.

### Requirement: Session management

Authenticated users SHALL be able to revoke all active sessions across devices via `POST /auth/logout-all`, and the server SHALL periodically delete expired rows from `session`.

#### Scenario: Sign out of all devices

- **WHEN** a user with two active sessions calls `POST /auth/logout-all`
- **THEN** both sessions are invalidated on subsequent authenticated requests.

### Requirement: Account deletion and personal data export

Authenticated users SHALL be able to export their personal calendars, contacts, tasks and settings via `GET /me/export` and permanently delete their account via `DELETE /me` after re-authenticating, which SHALL enqueue cancellation mail for active organized events and confirmed bookings and block deletion (`422`) only if the user is the sole `owner` of a non-personal organization with other members.

#### Scenario: Export data and delete account

- **WHEN** a user downloads `GET /me/export` and then submits `DELETE /me` with their current password
- **THEN** the export contains their personal data, cancellation mail is queued for active bookings/events, and subsequent logins or `/me` requests fail.

### Requirement: Privacy policy and Decree 13/2023 consent

The application SHALL expose public Vietnamese Privacy Policy (`web route /privacy`) and Terms of Service (`web route /terms`) pages, require explicit unchecked consent on `/auth/register` (`422` if omitted), and persist `consent_accepted_at` and `consent_version` on the user record.

#### Scenario: Require explicit consent on registration

- **WHEN** a caller submits `/auth/register` without `consentAccepted: true`
- **THEN** the API rejects registration with `422` and creates no account.
