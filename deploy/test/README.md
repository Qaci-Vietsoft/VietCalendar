# VietCalendar MVP Test Deployment

## Architecture

- **Desktop app** (`apps/desktop`): local-first native client, talks to the API over HTTPS.
- **API** (`apps/api-rs`): runs via Docker Compose on the host machine, bound to `127.0.0.1:3400`.
- **Database**: dedicated Supabase free project (Singapore) with Data API disabled; connect via the session-mode pooler on port `5432` with `sslmode=require`. API applies migrations on startup and skips demo data.
- **Public exposure**: Tailscale Funnel forwards HTTPS `443` → `127.0.0.1:3400` and is turned on only while testing:

```sh
tailscale funnel --bg --yes 3400
tailscale funnel status
tailscale funnel --https=443 off
```

## API Stack Commands

Store `DATABASE_URL` (and `PUBLIC_URL` once a Funnel URL is active) in a private env file outside the repo (`chmod 600`), then set `DEPLOY_ENV_FILE` to its absolute path and run from `deploy/test/`:

```sh
docker compose --env-file "$DEPLOY_ENV_FILE" up -d --build --wait
curl --fail http://127.0.0.1:3400/healthz
docker compose --env-file "$DEPLOY_ENV_FILE" down
```

## Config & Secrets

- **Host runtime** (`$DEPLOY_ENV_FILE`): `DATABASE_URL`, `PUBLIC_URL`, and optional SMTP settings.
- **GitHub repository variable**: `VIETCALENDAR_SERVER_URL` (the Funnel HTTPS URL).
- **GitHub repository secrets**: `VIETCAL_GOOGLE_CLIENT_ID`, `VIETCAL_GOOGLE_CLIENT_SECRET`, `VIETCAL_MS_CLIENT_ID` (embedded into the desktop binaries at build time).

## OAuth Setup

- **Google**: OAuth client type **Desktop app** (installed-app credentials intended for native distribution); consent screen in **Testing** mode (max 100 listed test users); calendar read/write scope.
- **Microsoft Entra**: app registration configured as a **public client** with redirect URI `http://localhost`, supporting any tenant + personal accounts, and `Calendars.ReadWrite` permission.

## Releases

Pushing a `v*` tag triggers GitHub Actions to build Windows, macOS, and Linux installers (unsigned for testers on Windows/macOS) and attach them to a GitHub Release.

## Email

No real SMTP is configured yet (`SMTP_DISABLED=1` in test deployment; invites stay in the outbox, or Mailpit in local dev). When enabling SMTP, `apps/api-rs` reads `SMTP_DISABLED`, `SMTP_HOST`, `SMTP_PORT`, `SMTP_SECURITY` (`starttls`, `tls`, or `plain`), `SMTP_FROM`, `SMTP_USER`, `SMTP_PASS`, and `SMTP_MAX_ATTEMPTS`.
