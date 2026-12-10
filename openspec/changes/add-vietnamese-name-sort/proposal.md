# Change: Sort personal contacts and organization directory by Vietnamese given-name collation

## Why

Currently `GET /contacts` and `GET /directory/people` sort with raw UTF-8 `ORDER BY name`, which groups Vietnamese people by family name (e.g., all "Nguyễn ..." entries together) and misorders Vietnamese diacritics (`Đ` vs `D`, `Â` vs `A`). Wave 1 requires Vietnamese name sorting across personal and organization contacts.

## What Changes

- Implement a deterministic Vietnamese name sort key function (extracting the trailing given name, followed by family and middle names, with Vietnamese alphabetical order for base letters and diacritics).
- Apply Vietnamese given-name-first sorting consistently to `GET /contacts`, `GET /directory/people`, and client-side contact/guest picker lists in the desktop app.
- Support accent-insensitive search matching so typing `"An"` or `"Nguyen"` matches `"Nguyễn Văn Ân"` and `"Nguyễn Văn An"`.

## Capabilities

- **Modified:** `contacts-directory`

## Impact

- `apps/api-rs`: Vietnamese name collation/sort helper and accent-insensitive search in `routes.rs` (contacts and directory queries).
- `crates/vietcal-core` and `apps/desktop`: shared Vietnamese collation of `(givenName, fullName)` for UI consistency.

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw): row 22 (People / Contacts).
- WBS (`WBS & Gantt`): 7.7 (People / Contacts).
- Related ADR: [Desktop ADR](../../../docs/adr/0002-egui-desktop-client.md).

## Non-Goals

No changes to contact schema fields or directory access permissions.
