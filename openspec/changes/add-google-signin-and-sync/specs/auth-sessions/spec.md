## ADDED Requirements

### Requirement: Google OAuth sign-in

When Google OAuth credentials are configured, the system SHALL allow users to sign in or register with Google via `/auth/google/start` and `/auth/google/callback` using PKCE and `state` CSRF verification, automatically mark the verified Google email as verified, and provision an isolated personal organization for first-time users.

#### Scenario: First-time Google sign-in

- **WHEN** a new user completes Google OAuth with a verified email
- **THEN** the system creates their account and isolated personal organization, marks `email_verified_at`, and issues a valid session cookie.

#### Scenario: Reject forged OAuth state

- **WHEN** a caller invokes `/auth/google/callback` with a missing or mismatched `state` parameter
- **THEN** the API rejects the callback (`400`/`403`) without creating a session.
