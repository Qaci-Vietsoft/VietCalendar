# web-ui Specification

## Purpose

Responsive Vietnamese calendar interactions and help.

## Requirements

### Requirement: Responsive layout

The application SHALL provide a desktop sidebar and a mobile drawer, with mobile event panels presented as bottom sheets.

#### Scenario: Open on a phone

- **WHEN** a user without a saved view opens the app on a phone
- **THEN** the agenda is selected and the drawer provides navigation and help.

### Requirement: Quick calendar edits

The time grid SHALL support quick creation from a clicked or dragged range, and moving or resizing editable blocks in 15-minute increments.

#### Scenario: Create from a range

- **WHEN** the user drags across an empty time range
- **THEN** the draft previews the range and opens an anchored quick-create form with access to the full editor.

#### Scenario: Undo a deletion

- **WHEN** the user deletes an event and selects Hoàn tác during the undo window
- **THEN** the original event, guests and replies remain.

### Requirement: Keyboard and theme

The UI SHALL support desktop calendar shortcuts, light/dark/system themes and reduced-motion preferences.

#### Scenario: Navigate with shortcuts

- **WHEN** the user presses T, N or C outside an input with no dialog intercepting the key
- **THEN** T goes to today, N advances the period and C opens event creation.

#### Scenario: Restore display preferences

- **WHEN** the user reloads after changing the theme
- **THEN** the selected theme applies again and reduced-motion preferences are honored.

### Requirement: Help and tour

The application SHALL expose a standalone Vietnamese manual and a replayable four-step tour.

#### Scenario: Return to the calendar

- **WHEN** the signed-in user has finished or dismissed the tour on this device
- **THEN** the tour stays dismissed until the user replays it from help.
