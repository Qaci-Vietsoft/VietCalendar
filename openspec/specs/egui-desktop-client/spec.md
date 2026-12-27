# egui-desktop-client Specification

## Purpose

Defines the native calendar client, secure sign-in from F-Launcher or the system browser, and local calendar access, edits and revision history while offline.

## Requirements

### Requirement: Native Rust + egui desktop launch, UI v2 parity, and credential storage
**Đợt:** MVP

The native Rust egui/eframe app SHALL support Windows, macOS and Linux, preserve UI v2 views and Vietnamese fonts, and open a device calendar without credentials. F-SDK authentication SHALL use FECO_LAUNCH_CODE or user-initiated browser PKCE. Refresh tokens MUST stay in the OS keychain. SQLite data SHALL respect FECO_APP_DATA_DIR. Updates SHALL use F-Launcher TUF exclusively.

#### Scenario: Launch from F-Launcher with launch code

- **WHEN** F-Launcher starts VietCalendar with `FECO_LAUNCH_CODE` and `FECO_APP_DATA_DIR` set
- **THEN** the `egui` desktop client exchanges the launch code via F-SDK, stores the refresh token in the OS keychain, opens the user's calendar session with Vietnamese fonts loaded, and stores cache files only under `FECO_APP_DATA_DIR`.

#### Scenario: No built-in updater

- **WHEN** the desktop binary is built for F-Eco distribution
- **THEN** the binary contains no self-update client or update endpoints and performs no out-of-band self-update checks.

### Requirement: Desktop offline mutations and local version history
**Đợt:** MVP

When running in the native desktop client without network connectivity, users SHALL be able to view cached ranges (with local recurrence expansion), commit device edits directly, retain the existing offline edit and replay behavior for authorized F-Eco calendars, and inspect or restore prior local revisions of an event.

#### Scenario: Create and edit offline then reconnect

- **WHEN** a desktop user creates or edits an authorized F-Eco event while offline and later regains connectivity
- **THEN** the local cache reflects the change immediately, records a local version snapshot, and replays the queued mutation to the authenticated F-Eco server on reconnect.

#### Scenario: Restore a prior local version

- **WHEN** a user opens an event's local version history in the desktop app and restores an earlier snapshot
- **THEN** the event fields revert to the selected snapshot and a new revision entry is recorded.

### Requirement: Month day opens Day view
**Đợt:** MVP

The Month view SHALL open the Day view for a date when the user clicks that day's cell outside any event chip. Clicking an event chip MUST open that event instead.

#### Scenario: Click a day in the Month view

- **GIVEN** the Month view is shown
- **WHEN** the user clicks an empty area of a day cell
- **THEN** the Day view opens with that date as the anchor date.

#### Scenario: Click an event in the Month view

- **GIVEN** a day cell contains an event
- **WHEN** the user clicks the event
- **THEN** the event popover opens and the view stays Month.

### Requirement: Prominent add-calendar buttons and provider logos
**Đợt:** MVP

The sidebar SHALL show a full-width secondary button "+ Thêm lịch" under the "Lịch của tôi" list that opens the add-calendar chooser, and "+ Thêm người" under "Lịch người khác". External accounts SHALL show their provider mark (Google, Microsoft, Apple, or a generic link icon) in the chooser, sign-in buttons, provider dialogs and account header rows.

#### Scenario: Add a calendar from the sidebar

- **WHEN** the user clicks "+ Thêm lịch"
- **THEN** the chooser lists Google, Microsoft (Outlook), Apple (iCloud) and Khác, each with its logo.

### Requirement: Event lookup never raises a false not-found error
**Đợt:** MVP

Opening an event that is present in the calendar grid SHALL show it, including events synced from Google or Microsoft. If an event no longer exists after a sync, the app MUST drop it from the grid and reload without showing an error. The error banner's "Thử lại" action SHALL clear the error and reload the visible range.

#### Scenario: Open a synced event

- **GIVEN** an event pulled from a provider that has no local edit history
- **WHEN** the user opens it
- **THEN** its details are shown and no "Không tìm thấy sự kiện" message appears.

#### Scenario: Event removed by a remote sync

- **GIVEN** an event in view is deleted remotely
- **WHEN** the user opens it before the grid refreshes
- **THEN** the event disappears from the grid and no error is shown.

#### Scenario: Retry after an error

- **GIVEN** an error banner with "Thử lại"
- **WHEN** the user presses "Thử lại"
- **THEN** the banner is cleared and the visible range is reloaded.

### Requirement: Offline Vietnamese natural-language quick-create
**Đợt:** MVP

The desktop Quick Create UI SHALL parse accented and unaccented Vietnamese locally, without a network call, and SHALL present the proposed event fields in an editable preview before allowing the user to save.

#### Scenario: Parse a weekday, afternoon time, and room

- **WHEN** the user enters `họp nhóm 3 giờ chiều thứ Năm phòng 204`
- **THEN** the preview contains the title `họp nhóm`, the next applicable Thursday at 15:00, and the location `phòng 204`

#### Scenario: Parse a time range next week

- **WHEN** the user enters `Họp nhóm thứ 5 tuần sau 9h30 đến 11h`
- **THEN** the preview contains the title `Họp nhóm` and a 09:30–11:00 event next Thursday in the user's timezone

#### Scenario: Parse a Vietnamese lunar date

- **WHEN** the user enters `sinh nhật mẹ 15/8 âm lịch`
- **THEN** the preview contains the next occurrence of the 15th day of the regular eighth lunar month and an editable yearly lunar recurrence

#### Scenario: Parse weekly weekdays without accents while offline

- **GIVEN** the desktop has no server connection
- **WHEN** the user enters `hoc tieng Anh 7h toi thu 2,4,6`
- **THEN** the preview contains a 19:00 event with a weekly recurrence on Monday, Wednesday, and Friday

#### Scenario: Correct an invalid draft before saving

- **WHEN** the user enters an invalid date or time in the phrase
- **THEN** the UI keeps the input available and displays a Vietnamese error

#### Scenario: Save a reviewed draft

- **GIVEN** the preview contains a parsed event
- **WHEN** the user edits a field and chooses Save
- **THEN** VietCalendar creates the event with the edited fields through the usual event save flow

### Requirement: Sidebar mini month calendar
**Đợt:** MVP

The left sidebar SHALL display a compact mini month calendar between the "Tạo sự kiện" button and "Lịch của tôi", showing the month title with previous/next month controls, a 7-column `T2..CN` grid, today highlighted, the currently viewed date range highlighted, and compact lunar days when lunar display is enabled. Clicking a date in the mini calendar SHALL navigate the main calendar view to that date while preserving the active view mode.

#### Scenario: Navigate via sidebar mini calendar

- **GIVEN** the user is viewing the calendar in Month, Week, or Day view
- **WHEN** the user browses months with `‹` / `›` in the sidebar mini calendar and clicks a date
- **THEN** the main calendar navigates to that date without changing the active view mode, and the mini calendar highlights today and the currently viewed range.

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
