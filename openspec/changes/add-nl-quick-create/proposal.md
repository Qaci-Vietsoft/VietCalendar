# Change: Add offline Vietnamese natural-language quick-create

## Why

CAL-01.1 is an MVP feature. A short Vietnamese description can prefill a calendar event, reducing manual date, time, and recurrence entry.

## What Changes

- Parse accented and unaccented Vietnamese locally using deterministic date and time rules.
- Support relative days, weekdays, numeric dates, time ranges, weekly weekday lists, locations, and dates in the Vietnamese lunar calendar.
- Open an editable preview in the desktop event editor. Save only when the user confirms the preview.

## Capabilities

- **Modified:** `egui-desktop-client`

## Impact

- `crates/vietcal-core`: Vietnamese phrase parser and calendar conversion.
- `apps/desktop`: phrase input in Quick Create, editable preview, and Vietnamese inline help.

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw): CAL-01.1, row 4 (Home — Vietnamese natural-language quick-create), MVP.
- WBS (`WBS & Gantt`): 7.2 (Home).
- Related ADR: [Desktop ADR](../../../docs/adr/0002-egui-desktop-client.md).

## Non-Goals

AI providers, remote parsing, scheduling suggestions, and automatically saving unreviewed drafts are outside this change.
