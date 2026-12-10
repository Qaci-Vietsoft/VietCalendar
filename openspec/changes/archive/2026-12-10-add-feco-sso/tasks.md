## Delivered in the PoC

- [x] Add issuer and pairwise subject mapping, provision an isolated organization and primary calendar, and document `POST /auth/feco/exchange`.
- [x] Validate signed F-Eco tokens using OIDC discovery and JWKS, support introspection for configured opaque tokens, and fetch the user's verified profile.
- [x] Exchange F-SDK credentials for a VietCalendar session and support optional linking to a signed-in local account.
- [x] Gate local password endpoints with `AUTH_LOCAL_ENABLED` and set Secure cookies for HTTPS.
- [x] Cover exchange, account mapping and disabled local auth with mock-issuer and PostgreSQL integration tests.

## Deferred work

- Implement signed and idempotent `user.revoked` and `user.deleted` lifecycle webhooks, with schema and signature/replay tests.
- Add broader auth rate limiting.
- Verify both F-Launcher launch-code and standalone PKCE sign-in against a local F-Eco test deployment.
