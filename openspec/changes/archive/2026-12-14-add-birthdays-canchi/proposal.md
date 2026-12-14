# Change: Add Can Chi almanac labels, solar/lunar birthdays, short-month rules, and 2026–2030 lunar verification

## Why

Wave 1 requires full Vietnamese traditional calendar fidelity: Can Chi (Thiên Can / Địa Chi) labels, 100% verified UTC+7 lunar accuracy on the 2026–2030 reference set, explicit short-month and leap-month lunar recurrence rules, and built-in solar and lunar birthdays.

## What Changes

- Add Can Chi calculation (Thiên Can + Địa Chi for lunar year, lunar month, and civil day) to `crates/vietcal-core/src/lunar.rs`, exposed in `/almanac`.
- Add an explicit `shortMonth` policy (`clamp_last_day` | `skip`) to lunar recurrence rules (e.g., day 30 in a 29-day lunar month resolves to day 29 when `clamp_last_day` is selected, matching Vietnamese lunar birthday/anniversary practice).
- Add a 2026–2030 Vietnamese UTC+7 lunar reference verification test suite (new moons, leap months, Tết, solar terms, and Can Chi) executed in Rust CI.
- Add optional solar or lunar birthday fields (`birthday`, `birthdayCalendar: 'solar' | 'lunar'`, `birthdayLeapMonth`) on personal contacts and project them into a toggleable read-only "Sinh nhật" calendar overlay with optional reminders.

## Capabilities

- **Modified:** `lunar-holidays`, `contacts-directory`

## Impact

- `crates/vietcal-core`: `lunar.rs` (Can Chi + 2026–2030 UTC+7 reference tests), `time.rs` (`shortMonth` lunar recurrence rule).
- `apps/api-rs`: migration adding birthday fields to `contact`, contact CRUD validation, and `"birthdays"` overlay projection in `/occurrences`.
- `docs/api-contract.yaml`: almanac Can Chi fields, `LunarRule.shortMonth`, contact birthday fields.
- `apps/desktop`: Can Chi display in day header/almanac tooltip, contact birthday editor, and "Sinh nhật" toggle in sidebar.

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw): rows 9 (Lunar calendar) and 21 (Google — Birthdays).
- WBS (`WBS & Gantt`): 7.3 (Lunar calendar) and 7.6 (Google).
- Related ADR: [Desktop ADR](../../../docs/adr/0002-egui-desktop-client.md).

## Non-Goals

No personal task management (owned by VietNotion) and no signed holiday bundle (separate change).
