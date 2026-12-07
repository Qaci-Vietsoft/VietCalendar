# web-ui Specification

## Purpose

Owns responsive desktop and mobile shell layout, quick calendar interactions, keyboard shortcuts, themes and in-app Vietnamese help. Excludes backend API validation and offline snapshot storage.

## Requirements

### Requirement: Responsive layout

The application SHALL provide a desktop sidebar and a mobile drawer, with mobile event panels presented as bottom sheets.

#### Scenario: Open on a phone

- **WHEN** a user without a saved view opens the app on a phone
- **THEN** the agenda is selected and the drawer provides navigation and help.

### Requirement: Quick calendar edits

The time grid SHALL support quick creation from a clicked or dragged range with type tabs (`Sự kiện`, `Việc cần làm`, `Lịch hẹn`), non-modal anchored event popovers (`Chi tiết sự kiện`), moving or resizing editable blocks in 15-minute increments, and `Hoàn tác` undo for deleted or drag-moved events.

#### Scenario: Create from a range

- **WHEN** the user drags across an empty time range
- **THEN** the draft previews the range and opens an anchored quick-create form with `Sự kiện`, `Việc cần làm` and `Lịch hẹn` tabs and access to the full editor.

#### Scenario: Inspect and undo quick edits

- **WHEN** the user clicks an event to open the anchored `Chi tiết sự kiện` popover, or deletes or drag-moves an event and selects `Hoàn tác` during the undo window
- **THEN** the popover displays event details without blocking the grid, and `Hoàn tác` restores the original event state, guests and replies.

### Requirement: Keyboard and theme

The UI SHALL support the desktop calendar shortcut set displayed in the `?` help dialog (covering navigation, views, lunar toggle, search, panels, undo and `Esc`), light/dark/system themes and reduced-motion preferences.

#### Scenario: Navigate with shortcuts

- **WHEN** the user presses desktop shortcuts such as `T`, `N`/`J`/`→`, `P`/`K`/`←`, `C`, `D`/`W`/`M`/`Y`/`A` (`1`–`5`), `L`, `/`, `V`, `B`, `Z`, `?` or `Esc` outside an input with no dialog intercepting the key
- **THEN** the corresponding calendar navigation, view switch, quick panel, undo or help action runs.

#### Scenario: Restore display preferences

- **WHEN** the user reloads after changing the theme
- **THEN** the selected theme applies again and reduced-motion preferences are honored.

### Requirement: Help and tour

The application SHALL expose a standalone Vietnamese manual and a replayable four-step tour.

#### Scenario: Return to the calendar

- **WHEN** the signed-in user has finished or dismissed the tour on this device
- **THEN** the tour stays dismissed until the user replays it from help.
