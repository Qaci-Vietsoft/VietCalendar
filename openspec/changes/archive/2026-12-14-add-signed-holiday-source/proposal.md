# Change: Load yearly Vietnamese holidays and make-up days from a digitally-signed source

## Why

Vietnamese statutory holidays, compensatory days off, and make-up working Saturdays (including multi-day Tết schedules such as Tết 2027) change every year by government decree. Hardcoding fixed labels or requiring manual admin entry per organization is error-prone and unauthenticated. Wave 1 requires consuming a digitally-signed yearly holiday bundle.

## What Changes

- Define a versioned Vietnamese holiday and make-up day JSON bundle schema (covering fixed holidays, multi-day Tết periods including Tết 2027, compensatory days off, and make-up working days) signed with an Ed25519 detached signature.
- Embed a trusted public key and a verified baseline signed bundle (covering 2026–2027) in the repository for offline use, and allow the server (and desktop cache) to refresh newer signed bundles from a configured HTTPS URL.
- Verify the Ed25519 signature and monotonic `version` / `publishedAt` before activating any fetched bundle; reject tampered, expired, or unsigned payloads without overwriting the last valid bundle.
- Merge verified bundle entries into `/almanac` and availability/working-day calculations while preserving organization-specific `day_adjustment` overrides on top.

## Capabilities

- **Modified:** `lunar-holidays`

## Impact

- `apps/api-rs`: Ed25519 signature verifier (`ed25519-dalek`), signed holiday bundle loader/refresher, merge logic in `lunar.rs` and `availability.rs`.
- `crates/vietcal-core`: bundled verified 2026–2027 holiday data for client/offline almanac display.
- `docs/api-contract.yaml`: holiday bundle metadata endpoint (`GET /holidays/status`) and adjustment source indicator (`official_signed` vs `org_override`).

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw): row 10 (Home — Holidays).
- WBS (`WBS & Gantt`): 7.2 (Home).
- Related ADR: [Desktop ADR](../../../docs/adr/0002-egui-desktop-client.md).

## Non-Goals

Does not replace organization-level day overrides or add two-way external calendar sync.
