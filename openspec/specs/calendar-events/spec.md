# calendar-events Specification

## Purpose

Owns calendar view projections, event lifecycles, event kinds, recurrence expansion, occurrence search and iCalendar interchange. Excludes invitation RSVP workflows and exclusive resource locking.

## Requirements

### Requirement: Calendar views
**Đợt:** MVP

The calendar SHALL provide day, week, month and agenda views over selected calendars, with Vietnamese formatting and Monday-start weeks.

#### Scenario: Navigate the calendar

- **WHEN** the user switches views
- **THEN** the corresponding dates are displayed and calendar visibility preferences are retained.

### Requirement: Year view
**Đợt:** Beta

The calendar SHALL provide an overview for the selected year and let a user open a day from that view.

#### Scenario: Open a day from the year view

- **WHEN** the user selects a day in the year view
- **THEN** the calendar opens the selected date and retains calendar visibility preferences.

### Requirement: Timed and all-day events
**Đợt:** MVP

Users with edit access SHALL be able to create, move, resize and delete events of kind `event` using `/events` and `/events/{id}` as applicable.

#### Scenario: Save an all-day span

- **WHEN** an event is saved with a civil start and exclusive end date
- **THEN** the event appears through the day before the end date after reload.

#### Scenario: Expand a timed series across daylight saving

- **WHEN** a weekly meeting crosses an offset change in its event timezone
- **THEN** each valid occurrence retains the scheduled local start and elapsed duration.

### Requirement: Focus time and out-of-office events
**Đợt:** GA

Users with edit access SHALL be able to create, move, resize and delete focus time and out-of-office events using `/events` and `/events/{id}` as applicable. Out-of-office events SHALL always count as busy regardless of the `busy` flag.

#### Scenario: Out-of-office busyness

- **WHEN** an event is saved with `kind` set to `outOfOffice`
- **THEN** availability and conflict checks treat it as busy even if `busy` is false.

### Requirement: Recurrence edit scopes
**Đợt:** MVP

The system SHALL support RRULE recurrence and edits or cancellations of one occurrence, this and following occurrences, or the whole series.

#### Scenario: Reschedule an exception

- **WHEN** one occurrence is moved into the range requested from `/occurrences`
- **THEN** the moved occurrence appears once with its original recurrence identity.

#### Scenario: Split a series

- **WHEN** the user applies an edit to this and following occurrences
- **THEN** earlier occurrences and exceptions remain on the original series.

### Requirement: Occurrence search
**Đợt:** MVP

The system SHALL search calendars where the viewer has at least `details` access over the selected range by title, location and description, omitting `busy`-only calendars completely from `/occurrences?search=...`.

#### Scenario: Search without accents

- **WHEN** the user searches `/occurrences?search=...` with unaccented Vietnamese text
- **THEN** matching accented text from `details`-accessible calendars is found while `busy`-only calendars are omitted completely.

### Requirement: Calendar interchange
**Đợt:** MVP

The system SHALL support its iCalendar subset through `/calendars/{id}/import` and `/calendars/{id}/export`, preserving `VALARM` reminders and `X-VIETCALENDAR-LUNAR`, `X-VIETCALENDAR-KIND` and `X-VIETCALENDAR-TZID` properties, and enforcing import limits of 5 MiB request body size and 500 event components.

#### Scenario: Round-trip supported events

- **WHEN** an authorized user exports timed, date-only or recurring events with exceptions, alarms and `X-VIETCALENDAR-*` properties and imports the file within the 5 MiB / 500-event limits
- **THEN** supported dates, zones, kinds, alarms and exceptions are retained and reimporting existing UIDs skips duplicates.

### Requirement: Google Calendar and Outlook .ics timezone and recurrence compatibility
**Đợt:** MVP

The `.ics` importer SHALL map common Windows timezone identifiers (such as `SE Asia Standard Time` → `Asia/Ho_Chi_Minh`) to IANA zones and preserve `RRULE`, `EXDATE`, and `RECURRENCE-ID` semantics when importing recurring events exported from Google Calendar or Microsoft Outlook.

#### Scenario: Import recurring event with Windows TZID and EXDATE

- **WHEN** a user imports an `.ics` file containing `TZID=SE Asia Standard Time` and a weekly `RRULE` with one `EXDATE`
- **THEN** VietCalendar normalizes the event timezone to `Asia/Ho_Chi_Minh` and preserves the recurrence rule and excluded date.
