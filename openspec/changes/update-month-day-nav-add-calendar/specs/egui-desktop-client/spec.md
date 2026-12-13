## ADDED Requirements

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
