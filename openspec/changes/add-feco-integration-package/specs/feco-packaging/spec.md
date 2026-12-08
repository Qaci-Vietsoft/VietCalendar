## ADDED Requirements

### Requirement: Validated F-Eco manifest and signed release package

VietCalendar SHALL maintain a valid `f-app.toml` manifest declaring only required F-Eco scopes (`profile`, `email`, optional `locale`) with user-facing purposes, and release packaging MUST include the repository `LICENSE` and `SOURCE.txt`, verify OS code signatures (Authenticode on Windows, Developer ID on macOS), and pass `f-dev validate` and `f-dev pack` without errors.

#### Scenario: Validate manifest and archive contents

- **WHEN** release packaging runs `f-dev validate` and `f-dev pack` for a tagged release
- **THEN** validation succeeds with zero errors and each platform archive contains the signed entry binary, `LICENSE`, and `SOURCE.txt`.

### Requirement: Isolated staging and production web hosting

VietCalendar SHALL provide separate staging and production hosting configurations for the Rust API and web build, each with isolated PostgreSQL storage, HTTPS termination, `SEED_DEMO=0`, `AUTH_LOCAL_ENABLED=false`, and `/healthz` readiness checks.

#### Scenario: Production environment blocks demo seed and local auth

- **WHEN** the server starts with the production environment profile
- **THEN** demo accounts are not seeded, local password auth is disabled, and `/healthz` returns `{"ok":true}`.
