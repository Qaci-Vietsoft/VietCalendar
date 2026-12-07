## ADDED Requirements

### Requirement: Database-aware healthcheck and resilient workers

`GET /healthz` SHALL verify live PostgreSQL connectivity before returning `200 {"ok":true}` (returning `503` when the database is unavailable), and background mail and alarm workers SHALL recover and restart with structured error logs if a task panics or loses database connectivity.

#### Scenario: Database unavailable during healthcheck

- **WHEN** PostgreSQL is unreachable and a caller requests `GET /healthz`
- **THEN** the API responds with HTTP `503` instead of `200`.

### Requirement: Test MVP deployment profile and backup restore drill

The repository SHALL provide a Test MVP deployment Compose overlay (`SEED_DEMO=0`, `restart: unless-stopped`, HTTPS `PUBLIC_URL` over a stable tunnel origin) together with automated nightly PostgreSQL backup and restore-drill scripts that verify backups can be restored cleanly.

#### Scenario: Verify nightly backup via restore drill

- **WHEN** the operator runs `scripts/backup-db.sh` followed by `scripts/restore-drill.sh`
- **THEN** a fresh temporary PostgreSQL 17 instance restores the dump without error and passes schema and row-count checks.
