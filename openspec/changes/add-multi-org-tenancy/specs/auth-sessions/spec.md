## MODIFIED Requirements

### Requirement: Register and sign in

The system SHALL accept email/password registration and sign-in through `/auth/register` and `/auth/login`, provision a dedicated personal organization (`is_personal = true`) with a `none`-default primary calendar on registration, and issue a cookie session bound to the user's active organization on success.

#### Scenario: Register a local account

- **WHEN** a new user completes registration
- **THEN** the account has an isolated personal organization and primary calendar with `org_default = 'none'`, and can open the signed-in app without seeing any other user's data.
