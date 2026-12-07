# availability Specification

## Purpose

Free/busy comparison, allowed calendar overlays and meeting suggestions.

## Requirements

### Requirement: Common openings

Suggestions from `/suggestions` SHALL fit participants' configured working windows in their local timezones and avoid busy intervals.

#### Scenario: Find a meeting across zones

- **WHEN** participants have different working windows, an accepted meeting, busy focus time or an absence
- **THEN** suggestions fit the intersection after blocking conflicts, allowing adjacent appointments.

#### Scenario: Use a workday adjustment

- **WHEN** an administrator overrides a date as nghỉ bù or làm bù
- **THEN** suggestions account for that override.

### Requirement: Find people overlays

Tìm người SHALL overlay up to five selected colleagues and use the viewer's calendar permissions.

#### Scenario: Compare detailed and busy access

- **WHEN** the viewer selects colleagues in day or week view
- **THEN** the overlay uses `/occurrences` for visible details and `/availability` for time-only blocks labelled Bận.

#### Scenario: Use other views

- **WHEN** the viewer switches to month, agenda or year
- **THEN** month and agenda display detailed overlays and year displays no people overlay.
