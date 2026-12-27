## ADDED Requirements

### Requirement: Event form uses the selected time zone
**Đợt:** MVP

The date and time in the desktop event form SHALL be civil values in the event's selected time zone. The calendar grid SHALL show the same instant in the computer's time zone.

#### Scenario: Create a Tokyo event on a computer in Vietnam

- **WHEN** the user saves 10:00 with `Asia/Tokyo` selected
- **THEN** the grid shows 08:00, and the reopened form shows 10:00 with `Asia/Tokyo`.

#### Scenario: Cross midnight after conversion

- **WHEN** the user saves 01:00 to 02:00 in `Asia/Tokyo`
- **THEN** the grid shows 23:00 to 00:00 on the previous day only.

#### Scenario: Daylight saving

- **WHEN** a weekly event at 09:00 `America/New_York` continues past a clock change
- **THEN** every occurrence opens in the form at 09:00.

### Requirement: Undo restores a repeating series
**Đợt:** MVP

On device and linked calendars, undo after an edit or a delete SHALL restore the series as it was, including its exceptions, without adding another event.

#### Scenario: Undo a delete of one occurrence

- **WHEN** the user deletes one occurrence and chooses undo
- **THEN** the occurrence returns and every day has exactly one occurrence.

#### Scenario: Undo an edit of this and following occurrences

- **WHEN** the user edits "this and following" and chooses undo
- **THEN** the original series is restored and the split series is removed.

### Requirement: Device calendar export
**Đợt:** MVP

The desktop app SHALL export a device calendar as an `.ics` file with its repeat rules, exceptions, reminders and time zones.

#### Scenario: Export a series with an exception

- **WHEN** the user exports a calendar holding a series with one edited occurrence
- **THEN** the file holds the series and the edited occurrence with its recurrence identity.
