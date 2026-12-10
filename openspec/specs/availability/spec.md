# availability Specification

## Purpose

Owns multi-participant and resource free/busy comparison, `Tìm người` colleague overlays and meeting time suggestions. Excludes exclusive room reservation locking and public booking slot generation.

## Requirements

### Requirement: Common openings
**Đợt:** Beta

Both `/availability` and `/suggestions` SHALL accept optional `resourceIds` alongside `userIds`, and `/suggestions` SHALL fit participants' configured working windows in their local timezones while avoiding busy intervals and conflicting resources.

#### Scenario: Find a meeting across zones

- **WHEN** participants have different working windows, an accepted meeting, busy focus time, an absence or a selected room/device
- **THEN** suggestions fit the intersection after blocking conflicts, allowing adjacent appointments.

#### Scenario: Use a workday adjustment

- **WHEN** an administrator overrides a date as `nghỉ bù` or `làm bù`
- **THEN** suggestions account for that override.

### Requirement: Find people overlays
**Đợt:** Beta

`Tìm người` SHALL overlay up to five selected colleagues using the viewer's calendar permissions, excluding room/resource calendars when resolving colleague access, subtracting known detailed event intervals from `/availability` busy blocks to avoid duplicate rendering, persisting selected colleagues per account on the device, keeping overlay blocks read-only and hidden offline, and listing colleagues with `none` access with a no-access label.

#### Scenario: Compare detailed, busy and no access

- **WHEN** the viewer selects colleagues in day or week view
- **THEN** the overlay uses `/occurrences` for `details` calendars, `/availability` (deduplicated against detailed events) for time-only `Bận` blocks, excludes resource calendars and shows `none`-access colleagues with a no-access label.

#### Scenario: Use other views or offline mode

- **WHEN** the viewer switches to month, agenda or year, or goes offline
- **THEN** month and agenda display detailed overlays, year displays no people overlay and offline mode hides colleague overlays.
