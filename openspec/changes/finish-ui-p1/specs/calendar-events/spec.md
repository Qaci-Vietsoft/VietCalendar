## MODIFIED Requirements

### Requirement: Occurrence search

The system SHALL search calendars where the viewer has at least `details` access by title, location and description — both within a selected date range and across full calendar history with pagination when no date range is provided — omitting `busy`-only calendars completely from `/occurrences?search=...`.

#### Scenario: Search without accents

- **WHEN** the user searches `/occurrences?search=...` with unaccented Vietnamese text
- **THEN** matching accented text from `details`-accessible calendars is found while `busy`-only calendars are omitted completely.

#### Scenario: Search across full history

- **WHEN** the user submits a search query without restricting to the currently viewed week
- **THEN** matching past and future events across `details`-accessible calendars are returned with pagination.

## ADDED Requirements

### Requirement: Online meeting link

Events SHALL support an optional `meetingUrl` field validated as an `http://` or `https://` URL, preserved on create/update/export, and rendered as a one-click `Tham gia` action in the event detail popover.

#### Scenario: Save and open an online meeting link

- **WHEN** a user saves an event with a valid `https://` `meetingUrl` and opens its popover
- **THEN** the popover displays a one-click `Tham gia` link, while non-HTTP(S) schemes such as `javascript:` are rejected with `422`.
