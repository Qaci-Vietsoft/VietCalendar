# Design: Free Test MVP deployment and operations

## Key Decisions

1. **Recommended free HTTPS exposure — Tailscale Funnel (`*.ts.net`):**
   - `tailscale funnel --bg 3000` exposes the local Docker app on a **permanent, deterministic HTTPS URL** with automatic Let's Encrypt TLS at $0/month.
   - Unlike Cloudflare Quick Tunnel (`*.trycloudflare.com`, which randomizes the hostname on every restart and breaks OAuth redirect URIs, Web Push subscriptions, PWA origin and shared booking/ICS links), a stable `*.ts.net` origin lets all MVP-2 and MVP-3 live features work reliably across container rebuilds.
   - App container binds only to `127.0.0.1:3000`; Postgres binds only to `127.0.0.1:5432` (never exposed to LAN/WAN).

2. **Database & nightly backup:**
   - Run PostgreSQL 17 locally in Docker with a named volume, `pgcrypto` and `btree_gist`.
   - `scripts/backup-db.sh` runs via host `cron`/`systemd timer` nightly: `pg_dump --format=custom` → `gzip` → local retention (14 daily + 4 weekly), with optional `age`/`gpg` encryption and `rclone copy` to a free offsite remote.
   - `scripts/restore-drill.sh` restores the latest dump into a temporary Postgres container and runs a schema/row sanity query so backups are proven restorable.

3. **Observability & resilience:**
   - `/healthz` executes `SELECT 1` with a 2-second timeout; returns `200 {"ok":true}` or `503 {"ok":false}`.
   - Background workers (`mail::run`, `alarms::run`) run inside supervised loops that log panics/errors as structured JSON and restart after a short backoff.
   - Optional free Sentry DSN (`SENTRY_DSN`) for error capture and free UptimeRobot monitor pinging `https://<origin>/healthz`.
