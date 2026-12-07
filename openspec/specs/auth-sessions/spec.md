# auth-sessions Specification

## Purpose

Local email/password accounts and cookie sessions.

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
