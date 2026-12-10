# auth-sessions Specification

## Purpose

Owns local email/password registration, F-Eco identity exchange, cookie and bearer sessions, and persisted user account settings. Excludes calendar sharing permissions and device-local UI state.

## Requirements

### Requirement: Register and sign in
**Đợt:** MVP

The system SHALL accept email/password registration and sign-in through `/auth/register` and `/auth/login` and issue a cookie session on success.

#### Scenario: Register a local account

- **WHEN** a new user completes registration
- **THEN** the account has a personal calendar and can open the signed-in app.

### Requirement: End a session
**Đợt:** MVP

Logout via `/auth/logout` SHALL end access to authenticated account data.

#### Scenario: Log out

- **WHEN** the user signs out and subsequently requests `/me` without a valid session
- **THEN** the request is rejected as unauthenticated.

### Requirement: Account settings
**Đợt:** MVP

Authenticated users SHALL be able to read and update persisted preferences (`timezone`, `locale`, `theme`, `showSolarTerms`, `showAuspicious`, `workingHours`, `hiddenCalendarIds`) through `GET` and `PUT` `/me/settings`.

#### Scenario: Persist account preferences

- **WHEN** a user updates settings via `PUT /me/settings` and reloads or signs in again
- **THEN** `GET /me/settings` returns the updated timezone, almanac flags, theme, working hours and hidden calendars.

### Requirement: F-Eco OIDC single sign-on
**Đợt:** MVP

When F-Eco SSO is configured, users SHALL sign in through F-Eco OIDC by exchanging desktop F-SDK tokens via `POST /auth/feco/exchange`. The server MUST verify signed access tokens with the configured issuer JWKS or validate opaque access tokens through configured introspection, map the issuer and pairwise subject to a unique user, and provision first-time users into an isolated personal organization.

#### Scenario: First-time F-Eco desktop sign-in

- **WHEN** a desktop client submits a valid F-Eco token to `POST /auth/feco/exchange` for an unseen pairwise `sub`
- **THEN** the server creates an isolated personal organization, provisions the `app_user` with `feco_subject`, creates a primary calendar, and returns a VietCalendar session.

#### Scenario: Disabled local authentication in F-Eco mode

- **WHEN** `AUTH_LOCAL_ENABLED` is `false` and a client attempts password login or local registration
- **THEN** the server rejects the request with `403`.
