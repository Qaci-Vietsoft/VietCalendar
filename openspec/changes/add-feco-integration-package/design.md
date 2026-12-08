# Design: F-Eco Packaging and Staging/Production Hosting

## Manifest & Package Layout

- `integrations/f-eco/f-app.toml` declares `windows/x64` (`VietCalendar.exe`) and `macos/arm64` (`VietCalendar.app/Contents/MacOS/VietCalendar`) targets.
- Minimal scopes: `profile` (`required = true`), `email` (`required = true`), `locale` (`required = false`), each with a concise Vietnamese and English `purpose`.
- Because `source` points to the public GitHub repository, every packed archive includes the original `LICENSE` file and a generated `SOURCE.txt` recording the exact tag/commit SHA.
- Release CI verifies code signatures (Authenticode on Windows, `codesign --verify` + notarization ticket on macOS) before invoking `f-dev publish`.

## Staging & Production Web Hosting

- Two isolated environments (`staging` and `production`), each with its own PostgreSQL instance, `PUBLIC_BASE_URL`, F-Eco OIDC client credentials, webhook signing secret, SMTP credentials, and `AUTH_LOCAL_ENABLED=false`, `SEED_DEMO=0`.
- Both environments expose `/healthz` for readiness checks and serve the built `apps/web` bundle over HTTPS with HSTS and `Secure` session cookies.
