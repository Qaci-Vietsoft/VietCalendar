# auth-sessions Specification

## Purpose

Owns local email/password registration, cookie session authentication and persisted user account settings. Excludes calendar sharing permissions and device-local UI state.

## Requirements

### Requirement: Register and sign in

The system SHALL accept email/password registration and sign-in through `/auth/register` and `/auth/login` and issue a cookie session on success.

#### Scenario: Register a local account

- **WHEN** a new user completes registration
- **THEN** the account has a personal calendar and can open the signed-in app.

### Requirement: End a session

Logout via `/auth/logout` SHALL end access to authenticated account data.

#### Scenario: Log out

- **WHEN** the user signs out and subsequently requests `/me` without a valid session
- **THEN** the request is rejected as unauthenticated.

### Requirement: Account settings

Authenticated users SHALL be able to read and update persisted preferences (`timezone`, `locale`, `theme`, `showSolarTerms`, `showAuspicious`, `workingHours`, `hiddenCalendarIds`) through `GET` and `PUT` `/me/settings`.

#### Scenario: Persist account preferences

- **WHEN** a user updates settings via `PUT /me/settings` and reloads or signs in again
- **THEN** `GET /me/settings` returns the updated timezone, almanac flags, theme, working hours and hidden calendars.
