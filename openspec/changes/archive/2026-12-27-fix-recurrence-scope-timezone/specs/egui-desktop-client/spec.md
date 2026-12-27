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

#### Scenario: Undo the first change to a synced event

- **GIVEN** an event pulled from a linked account and never changed on the device
- **WHEN** the user deletes it and chooses undo
- **THEN** the event is restored.

### Requirement: Offline changes to a server series
**Đợt:** MVP

While offline, a change to an F-Eco series SHALL keep each occurrence on its own date, moved only by the difference the user made. A further change that the queue could not apply after an earlier one MUST be refused with a message instead of being queued.

#### Scenario: Retitle all occurrences offline

- **WHEN** the user changes only the title of "all events" while offline
- **THEN** every occurrence keeps its date and shows the new title.

#### Scenario: Second change after a queued series change

- **GIVEN** a queued "all events" change to a series
- **WHEN** the user changes the same series again while offline
- **THEN** nothing is queued and the user is told to reconnect first.

#### Scenario: Change an event that was never opened

- **GIVEN** an event whose definition was never read on this device
- **WHEN** the user edits it offline and later reconnects
- **THEN** only the changed fields are applied, to that one occurrence if it repeats.

#### Scenario: Delete an event that was never opened

- **WHEN** the user tries to delete such an event
- **THEN** nothing is deleted and the user is told to reconnect.

### Requirement: Device calendar export
**Đợt:** MVP

The desktop app SHALL export a device calendar as an `.ics` file with its repeat rules, exceptions, reminders and time zones.

#### Scenario: Export a series with an exception

- **WHEN** the user exports a calendar holding a series with one edited occurrence
- **THEN** the file holds the series and the edited occurrence with its recurrence identity.
