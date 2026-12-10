# Change: Add F-Eco OIDC SSO, pairwise user mapping, webhooks, and org isolation

## Archive scope

The delta specs describe the delivered PoC. Unchecked items under deferred work or verification in `tasks.md` remain outside the current specification.

## Why

VietCalendar must authenticate users through F-Eco single sign-on (SSO) rather than maintaining standalone public credentials, and must stop placing newly provisioned users into a single shared `demo` organization where strangers can see each other's directory entries and free/busy intervals.

## What Changes

- Add F-Eco OIDC SSO support for desktop by exchanging F-SDK launch-code/PKCE tokens via `POST /auth/feco/exchange`.
- Validate F-Eco ID/access tokens server-side against F-Eco's OIDC JWKS and `/v1/me` using only declared scopes (`profile`, `email`, `locale`).
- Map F-Eco's pairwise `sub` to `app_user.feco_subject` (unique) and provision first-time users into an isolated personal organization rather than a shared `demo` org.
- Add `POST /webhooks/feco` with HMAC-SHA256 `F-Eco-Signature` verification (5-minute replay window) and idempotent handling of `user.revoked` and `user.deleted`.
- Gate local email/password login and self-registration behind `AUTH_LOCAL_ENABLED` (default `false` in F-Eco staging/production; `true` for local dev/CI) and enforce production security defaults (`SEED_DEMO=0`, `Secure` cookies over HTTPS, rate limiting on auth endpoints).

## Capabilities

- **Modified:** `auth-sessions`

## Impact

- `apps/api-rs`: migration adding `app_user.feco_subject`, personal org provisioning, OIDC JWKS verifier, `/auth/feco/*` and `/webhooks/feco` routes, `AUTH_LOCAL_ENABLED` & cookie hardening.
- `docs/api-contract.yaml`: `/auth/feco/exchange`, `/webhooks/feco`.
- `apps/desktop`: "Đăng nhập bằng F-Eco" login screen when `AUTH_LOCAL_ENABLED=false` and session exchange handling.
