## 1. Schema and OpenAPI contract

- [ ] 1.1 Add migration adding unique `feco_subject` column on `app_user`, webhook delivery idempotency table, and personal-org flag on `organization`.
- [ ] 1.2 Add `/auth/feco/login`, `/auth/feco/callback`, `/auth/feco/exchange`, and `/webhooks/feco` to `docs/api-contract.yaml` and run `pnpm gen`.

## 2. Backend SSO, webhooks, and hardening (`apps/api-rs`)

- [x] 2.1 Implement OIDC discovery/JWKS verification and `/v1/me` profile fetch for F-Eco tokens.
- [x] 2.2 Provision new F-Eco users into isolated personal organizations and issue VietCalendar sessions.
- [ ] 2.3 Implement `POST /webhooks/feco` with `F-Eco-Signature` HMAC-SHA256 verification and idempotent `user.revoked` / `user.deleted` handlers.
- [ ] 2.4 Gate local password endpoints behind `AUTH_LOCAL_ENABLED`, add auth rate limiting, and enforce `Secure` cookies over HTTPS.
- [ ] 2.5 Add Rust tests covering token exchange, pairwise `sub` isolation, personal-org provisioning, webhook signature/replay checks, and disabled local auth.

The desktop exchange also delivers the identity and personal-organization migration, the exchange contract and generated types, the local-auth switch, HTTPS cookie handling, and mock-issuer coverage for exchange, provisioning and disabled local auth. The remaining checkboxes include web redirects, webhooks, and broader auth rate limiting.

## 3. Web login UI (`apps/web`)

- [ ] 3.1 Add "Đăng nhập bằng F-Eco" button and error banners in `Login.tsx`; hide email/password form when `AUTH_LOCAL_ENABLED=false`.
- [ ] 3.2 Verify desktop and web SSO flows against a local F-Eco dev server.
