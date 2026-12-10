# resources-rooms Specification

## Purpose

Owns organization room and equipment discovery, exclusive reservation enforcement and projected resource calendar views. Excludes personal calendars and public appointment booking schedules.

## Requirements

### Requirement: Resource discovery
**Đợt:** Beta

The resource picker SHALL list rooms and equipment from `/resources`, with floor, capacity and equipment filters and a way to show their calendars.

#### Scenario: Narrow the resource list

- **WHEN** a meeting organizer applies floor, capacity or equipment filters
- **THEN** the picker displays matching resources for selection.

### Requirement: Exclusive reservations
**Đợt:** Beta

Event writes SHALL enforce exclusive reservations for rooms and equipment over half-open `[start, end)` intervals (permitting back-to-back bookings), SHALL reject recurring resource reservations whose occurrences extend beyond 366 days from the first occurrence (`422`), and SHALL project reservations onto the resource calendar while masking projected events as `Bận` (and excluding them from text search) when the viewer lacks `details` access to the source calendar.

#### Scenario: Competing vs. adjacent reservations

- **WHEN** two writes attempt to reserve the same resource for overlapping times
- **THEN** one succeeds and the other reports a conflict, whereas a reservation starting exactly when another ends is permitted.

#### Scenario: Reject long recurring resource series

- **WHEN** a user saves a recurring event reserving a resource with occurrences more than 366 days after the first occurrence
- **THEN** the API rejects the write with `422` (`Resource series must end within 366 days`).

#### Scenario: Failed recurring edit

- **WHEN** an edited occurrence conflicts with a resource reservation
- **THEN** previous reservations are retained.

#### Scenario: Projected resource calendar privacy

- **WHEN** a viewer opens a resource calendar containing a reservation from a source calendar where the viewer lacks `details` access
- **THEN** the projected interval renders as `Bận` and is excluded from `/occurrences?search=...`.
