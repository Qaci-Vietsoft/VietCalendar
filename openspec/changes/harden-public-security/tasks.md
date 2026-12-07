## 1. HTTPS origin, cookies and security headers (S5)

- [ ] 1.1 Update `apps/api-rs/src/http.rs` to validate `Origin` against the configured `PUBLIC_URL` origin instead of `http://{Host}`.
- [ ] 1.2 Add the `Secure` attribute to session cookies when `PUBLIC_URL` uses `https://` and ensure `Cache-Control: no-store` is sent on token route errors as well as successes.
- [ ] 1.3 Add `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer` and `Content-Security-Policy: frame-ancestors 'none'` middleware headers.

## 2. Demo seed safety (S4)

- [ ] 2.1 Change `SEED_DEMO` default to `false` in `apps/api-rs/src/main.rs` and `Dockerfile`, keeping `SEED_DEMO: ${SEED_DEMO:-1}` in `docker-compose.yml`.

## 3. Rate limiting, password policy and payload bounds (S3)

- [ ] 3.1 Add `minLength: 8` on registration/reset passwords and `maxLength`/`maxItems` caps in `docs/api-contract.yaml`, regenerate `packages/shared`, and enforce them in `apps/api-rs`.
- [ ] 3.2 Implement IP and email-keyed rate limiting returning `429` with `Retry-After` on `/auth/login`, `/auth/register`, password reset and `/public/{slug}/bookings`.
- [ ] 3.3 Add honeypot field validation on public registration and booking endpoints, plus optional `TURNSTILE_SECRET_KEY` verification when configured.

## 4. Verification

- [ ] 4.1 Add Rust unit/integration tests covering HTTPS `Origin` acceptance/rejection, `Secure` cookie flag, `SEED_DEMO` off-by-default, password length rejection and `429` rate-limit responses.
- [ ] 4.2 Verify `check-review.py` and Compose E2E still pass locally.
