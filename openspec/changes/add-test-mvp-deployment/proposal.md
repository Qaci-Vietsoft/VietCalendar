# Change: Add free Test MVP deployment, backups, monitoring and live verification

## Why

The owner decided on 07/12/2026 to run a free Test MVP publicly over HTTPS (partially or fully on the owner's Linux machine with Docker) so features that only work when live — real email, Google OAuth, Web Push, public booking links and PWA installation on phones — can be tested end-to-end before paying for production hosting or a custom domain. Today `/healthz` does not check PostgreSQL, background workers die silently on panic, `docker-compose.yml` has no restart policy or backup scripts, and there is no staging-like HTTPS Compose profile.

## What Changes

- Make `/healthz` actively verify PostgreSQL connectivity (returning `503` when DB is unreachable) and add structured JSON logging plus panic-recovering restart loops for the mail and alarm background workers.
- Add a Test MVP Docker Compose overlay (`docker-compose.test-mvp.yml`) with `SEED_DEMO=0`, `restart: unless-stopped`, memory limits, and documented free HTTPS exposure via Tailscale Funnel (`*.ts.net`, recommended stable origin) with Cloudflare Quick Tunnel (`*.trycloudflare.com`) documented only for one-off demos.
- Add automated nightly `pg_dump` backup script with compression, rotation (14–30 days), optional encrypted offsite copy (e.g., `rclone` to Google Drive / Cloudflare R2 free tier) and a repeatable restore-drill script.
- Add a staging-like verification checklist and smoke test running against the live HTTPS URL plus real-device iOS Safari and Android Chrome PWA installation checks.

## Capabilities

- **Added:** `deployment-operations`

## Impact

- `apps/api-rs`: `http.rs` (`/healthz` DB check), `main.rs` (structured JSON tracing + supervised restart loop for mail/alarm workers).
- `docker-compose.test-mvp.yml`, `.env.test-mvp.example`, `scripts/backup-db.sh`, `scripts/restore-drill.sh`, `docs/deploy-test-mvp.md`.
