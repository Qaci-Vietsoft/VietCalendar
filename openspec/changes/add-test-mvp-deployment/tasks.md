## 1. Backend health, logging and worker supervision (`apps/api-rs`)

- [ ] 1.1 Update `/healthz` in `apps/api-rs/src/http.rs` to verify PostgreSQL connectivity with a 2-second timeout and return `503` on failure.
- [ ] 1.2 Emit structured JSON logs when `LOG_FORMAT=json` and wrap mail/alarm background workers in a panic-catching restart loop in `apps/api-rs/src/main.rs`.

## 2. Test MVP Compose profile and tunnel runbook

- [ ] 2.1 Add `docker-compose.test-mvp.yml` and `.env.test-mvp.example` configuring `SEED_DEMO=0`, `restart: unless-stopped`, `PUBLIC_URL`, real SMTP env vars and loopback-only port bindings.
- [ ] 2.2 Document Tailscale Funnel (`*.ts.net`) setup, migration-before-switchover steps and UptimeRobot/Sentry free monitoring setup in `docs/deploy-test-mvp.md`.

## 3. Backups and restore drill

- [ ] 3.1 Add `scripts/backup-db.sh` (nightly `pg_dump` with retention and optional offsite sync) and `scripts/restore-drill.sh` (temporary container restore verification).
- [ ] 3.2 Run `scripts/backup-db.sh` and `scripts/restore-drill.sh` end-to-end and verify clean restore.

## 4. Live smoke and mobile PWA verification

- [ ] 4.1 Run automated smoke/E2E checks against the staging-like HTTPS profile (verifying `/healthz`, `Secure` cookies, HTTPS `Origin`, registration and booking).
- [ ] 4.2 Record real-device PWA installation and offline verification results on iOS Safari and Android Chrome.
