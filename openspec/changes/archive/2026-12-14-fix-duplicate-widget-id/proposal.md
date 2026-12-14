# Change: Fix duplicate egui widget IDs on overlapping calendar chips

## Why

In `apps/desktop/src/views/time_grid.rs` and `apps/desktop/src/views/month.rs`, interactive event chips keyed their egui `Id` only on `instance_key` (and column/slot). When multiple events share the same `instance_key` on the same day—such as a meeting projected onto both a personal calendar and a room calendar at the same timestamp, or multiple all-day events/birthdays on the same date—egui raises a duplicate widget ID clash (`First use / Second use of widget ID`) in debug builds and corrupts AccessKit node identities.

## What Changes

- Include `calendar_id`, `event_id`, `instance_key`, and `day` (plus `row`/`slot` where applicable) in egui widget IDs for all-day chips, timed chips, colleague overlay chips in `apps/desktop/src/views/time_grid.rs`, and day-cell chips in `apps/desktop/src/views/month.rs`.
- Add a UI regression test in `apps/desktop/tests/ui_tests.rs` reproducing overlapping all-day and timed occurrences with identical `instance_key` values and verifying unique widget/AccessKit identities.

## Capabilities

- No behavioral spec changes (`skip_specs: true`; minor bug fix preserving existing specifications).

## Impact

- `apps/desktop/src/views/time_grid.rs`
- `apps/desktop/src/views/month.rs`
- `apps/desktop/tests/ui_tests.rs`

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab VietCalendar: row 22 (Desktop UI / egui client).
- WBS (`WBS & Gantt`): 7.7 (Desktop client).
- Related ADR: [Desktop ADR](../../../docs/adr/0002-egui-desktop-client.md).

## Non-Goals

No API, schema, or behavioral specification changes.
