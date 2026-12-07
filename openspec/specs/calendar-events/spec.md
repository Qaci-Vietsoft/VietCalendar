# calendar-events Specification

## Purpose

Calendar dates, event lifecycles, recurrence and interchange.

## Requirements

### Requirement: Calendar views

The calendar SHALL provide day, week, month, year and agenda views over selected calendars, with Vietnamese formatting and Monday-start weeks.

#### Scenario: Navigate the calendar

- **WHEN** the user switches views or selects a day from the year view
- **THEN** the corresponding dates are displayed and calendar visibility preferences are retained.

### Requirement: Timed and all-day events

Users with edit access SHALL be able to create, move, resize and delete events using `/events` and `/events/{id}` as applicable.

#### Scenario: Save an all-day span

- **WHEN** an event is saved with a civil start and exclusive end date
- **THEN** the event appears through the day before the end date after reload.

#### Scenario: Expand a timed series across daylight saving

- **WHEN** a weekly meeting crosses an offset change in its event timezone
- **THEN** each valid occurrence retains the scheduled local start and elapsed duration.

### Requirement: Recurrence edit scopes

The system SHALL support RRULE recurrence and edits or cancellations of one occurrence, this and following occurrences, or the whole series.

#### Scenario: Reschedule an exception

- **WHEN** one occurrence is moved into the range requested from `/occurrences`
- **THEN** the moved occurrence appears once with its original recurrence identity.

#### Scenario: Split a series

- **WHEN** the user applies an edit to this and following occurrences
- **THEN** earlier occurrences and exceptions remain on the original series.

### Requirement: Occurrence search

The system SHALL search visible calendars over the selected range by title, location and description, subject to access rights.

#### Scenario: Search without accents

- **WHEN** the user searches `/occurrences` with unaccented Vietnamese text
- **THEN** matching accented text is found without revealing private details.

### Requirement: Calendar interchange

The system SHALL support its iCalendar subset through `/calendars/{id}/import` and `/calendars/{id}/export`.

#### Scenario: Round-trip supported events

- **WHEN** an authorized user exports timed, date-only or recurring events with exceptions and imports the file
- **THEN** supported dates, zones and exceptions are retained and reimporting existing UIDs skips duplicates.
