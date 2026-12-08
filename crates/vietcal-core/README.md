# `vietcal-core`

Pure Rust domain library shared by the VietCalendar backend (`apps/api-rs`) and native `egui` desktop client (`apps/desktop`). See [ADR 0002](../../docs/adr/0002-egui-desktop-client.md) for the full architecture.

## Extraction Plan (Milestone D1)

1. Introduce a DB-free `vietcal_core::Error` enum replacing `apps/api-rs/src/db::Error` in pure calendar modules.
2. Move `apps/api-rs/src/{lunar,rrule,time,ics}.rs` and `apps/api-rs/data/ephemeris.json` into `crates/vietcal-core`.
3. Add `apps/api-rs` to the root `Cargo.toml` workspace members, depend on `vietcal-core`, and update `Dockerfile` to build from the workspace root.
4. Add Wave-1 domain extensions here once (`Can Chi`, short/leap-month lunar recurrence rules, Ed25519 signed holiday bundle verification, Vietnamese given-name-first collation) so both server and offline desktop stay in lockstep.
