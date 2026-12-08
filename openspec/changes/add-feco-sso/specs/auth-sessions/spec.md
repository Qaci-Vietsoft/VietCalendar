## ADDED Requirements

### Requirement: F-Eco OIDC single sign-on

When F-Eco SSO is configured, users SHALL sign in through F-Eco OIDC (via `POST /auth/feco/exchange` for desktop clients using F-SDK tokens, or `GET /auth/feco/login` and `GET /auth/feco/callback` for web clients). The server MUST validate tokens against the configured F-Eco issuer JWKS, map the pairwise `sub` claim to a unique `app_user.feco_subject`, and provision first-time users into an isolated personal organization.

#### Scenario: First-time F-Eco desktop sign-in

- **WHEN** a desktop client submits a valid F-Eco token to `POST /auth/feco/exchange` for an unseen pairwise `sub`
- **THEN** the server creates an isolated personal organization, provisions the `app_user` with `feco_subject`, creates a primary calendar, and returns a VietCalendar session.

#### Scenario: Disabled local authentication in F-Eco mode

- **WHEN** `AUTH_LOCAL_ENABLED` is `false` and a client attempts password login or local registration
- **THEN** the server rejects the request with `403` and the UI presents only F-Eco sign-in.

### Requirement: F-Eco lifecycle webhooks

The server SHALL expose `POST /webhooks/feco`, verify `F-Eco-Signature` (HMAC-SHA256 within a 5-minute timestamp window), and handle `user.revoked` and `user.deleted` events idempotently.

#### Scenario: Revoke sessions on user.revoked

- **WHEN** a validly signed `user.revoked` webhook arrives for a mapped `sub`
- **THEN** the server terminates all active VietCalendar sessions for that user and returns `200`.

#### Scenario: Reject invalid or stale webhook signature

- **WHEN** `POST /webhooks/feco` receives a mismatched signature or a timestamp skewed by more than 5 minutes
- **THEN** the server rejects the request with `401` without modifying user state.
