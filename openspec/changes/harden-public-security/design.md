# Design: Public security hardening (S3, S4, S5)

## Key Decisions

1. **HTTPS `Origin` and `Secure` cookie (S5):**
   - Parse `PUBLIC_URL` once at startup into `(scheme, host, port)` origin.
   - For state-changing requests (`POST`, `PUT`, `PATCH`, `DELETE`), require `Origin` (or `Referer` fallback when `Origin` is absent on same-origin navigations) to match `PUBLIC_URL`'s origin.
   - Emit `Set-Cookie: vc_session=...; HttpOnly; SameSite=Lax; Path=/` plus `; Secure` whenever `PUBLIC_URL` starts with `https://`.
   - Attach `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Content-Security-Policy: frame-ancestors 'none'` on all responses, and `Cache-Control: no-store` on all auth and bearer-token responses (including error responses).

2. **Safe `SEED_DEMO` default (S4):**
   - Change `main.rs` to seed demo fixtures only when `SEED_DEMO=1` or `SEED_DEMO=true` is explicitly set; omit `ENV SEED_DEMO=1` from `Dockerfile` so production/Test-MVP containers never create `admin@vietcalendar.local`.

3. **In-process token-bucket rate limiter + optional Turnstile (S3):**
   - Because Test MVP runs as a single Rust instance, use an in-memory keyed token-bucket/GCRA limiter (no Redis dependency) keyed by client IP (respecting trusted reverse-proxy headers only when `TRUST_PROXY=1`) and by normalized email where applicable:
     - `/auth/login`: 10/min per IP, 5/min per email.
     - `/auth/register` & password reset: 5/hour per IP.
     - `/public/{slug}/bookings`: 10/hour per IP, 3/hour per visitor email.
   - Return `429 Too Many Requests` with `Retry-After` header.
   - Add a hidden honeypot field on public booking/register forms for zero-cost Test MVP bot mitigation, plus optional `TURNSTILE_SECRET_KEY` verification when a Cloudflare domain is configured.

4. **Contract input bounds (S3):**
   - Require `password` length `>= 8` and `<= 128`.
   - Cap `guests` per event at `100`, titles/names at `200` chars, descriptions at `10000` chars.
