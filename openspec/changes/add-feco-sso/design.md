# Design: F-Eco SSO and Multi-Org Isolation

## Token Validation & Identity Mapping

1. **Desktop flow:** The native Rust + `egui` desktop client (`apps/desktop`) obtains an F-Eco token pair via F-SDK (`FECO_LAUNCH_CODE` when launched by F-Launcher, or loopback PKCE browser login otherwise) and sends the ID/access token to `POST /api/v1/auth/feco/exchange`.
2. **Web flow:** `GET /api/v1/auth/feco/login` redirects to F-Eco OIDC Authorization Code + PKCE with signed `state`/`nonce`/`code_verifier` cookie; `GET /api/v1/auth/feco/callback` exchanges the code server-side.
3. **Verification:** `apps/api-rs` caches F-Eco OIDC discovery/JWKS keys, verifies `iss`, `aud`, `exp`, and signature, and fetches `/v1/me` for `name`, `email`, and optional `locale`.
4. **Provisioning:** Look up `app_user` by `feco_subject`. If absent, create a new personal `organization` (so directory and free/busy are isolated from other users), create the `app_user` row with `feco_subject`, and create their primary calendar.

## Webhooks

- `POST /api/v1/webhooks/feco` verifies `F-Eco-Signature: t=<unix>,v1=<hex>` using `HMAC-SHA256(FECO_WEBHOOK_SECRET, "<t>.<body>")` and rejects timestamps older than 300 seconds.
- `user.revoked` deletes all active `session` rows for `feco_subject`.
- `user.deleted` deletes sessions and removes or anonymizes personal records owned by `feco_subject` idempotently.

## Local Auth & Security Defaults

- `AUTH_LOCAL_ENABLED=false` hides password login/registration routes (returning `403`) and never prompts for an F-Eco password.
- When serving over HTTPS (`PUBLIC_BASE_URL` starts with `https://`), session cookies set `Secure; HttpOnly; SameSite=Lax`.
