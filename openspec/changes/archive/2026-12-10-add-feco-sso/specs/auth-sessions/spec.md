## ADDED Requirements

### Requirement: F-Eco OIDC single sign-on
**Đợt:** MVP

When F-Eco SSO is configured, users SHALL sign in through F-Eco OIDC by exchanging desktop F-SDK tokens via `POST /auth/feco/exchange`. The server MUST verify signed access tokens with the configured issuer JWKS or validate opaque access tokens through configured introspection, map the issuer and pairwise subject to a unique user, and provision first-time users into an isolated personal organization.

#### Scenario: First-time F-Eco desktop sign-in

- **WHEN** a desktop client submits a valid F-Eco token to `POST /auth/feco/exchange` for an unseen pairwise `sub`
- **THEN** the server creates an isolated personal organization, provisions the `app_user` with `feco_subject`, creates a primary calendar, and returns a VietCalendar session.

#### Scenario: Disabled local authentication in F-Eco mode

- **WHEN** `AUTH_LOCAL_ENABLED` is `false` and a client attempts password login or local registration
- **THEN** the server rejects the request with `403`.
