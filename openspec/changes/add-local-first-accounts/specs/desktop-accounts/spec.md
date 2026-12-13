## ADDED Requirements

### Requirement: Device workspace
**Đợt:** MVP

The desktop SHALL open a writable device calendar on every standalone launch, including the first offline launch.

#### Scenario: Cold start

- **GIVEN** a fresh offline profile
- **WHEN** the user launches standalone and creates an event
- **THEN** the calendar opens immediately and the event survives restart and can be viewed, edited and deleted.

#### Scenario: Failed launcher exchange

- **GIVEN** a launch code and an unreachable server
- **WHEN** the exchange fails
- **THEN** the personal calendar stays open and retry is available.

### Requirement: Personal calendar tools
**Đợt:** MVP

The device calendar SHALL support lunar dates, reminders, ICS file and timetable import without a VietCalendar server.

#### Scenario: Offline planning

- **GIVEN** an offline device calendar
- **WHEN** a user imports a timetable and an ICS event with a reminder
- **THEN** the entries appear alongside lunar dates and the reminder fires locally with device notifications enabled.

### Requirement: Account management
**Đợt:** MVP

The desktop SHALL expose Add account and Account settings under File and group calendars by account in the sidebar.

#### Scenario: Remove one account

- **GIVEN** two linked accounts and a device group
- **WHEN** the user removes one linked account
- **THEN** the desktop removes that account's credentials and cached calendars and retains the other groups and their events.

### Requirement: Collaboration access
**Đợt:** MVP

The desktop SHALL enable server collaboration only for the selected authenticated server account with the relevant permission.

#### Scenario: Switch context

- **GIVEN** a device calendar and an authorized F-Eco calendar
- **WHEN** the user switches from device to F-Eco
- **THEN** invitations, sharing, directory, rooms and booking pages become available according to permissions.

### Requirement: Google secret iCal
**Đợt:** MVP

The desktop SHALL subscribe to Google Calendar using its secret iCal URL and expose the calendar as read-only.

#### Scenario: Add a Google calendar

- **GIVEN** a valid secret iCal URL from Google Calendar
- **WHEN** the user links the calendar
- **THEN** its events appear without F-Eco sign-in and the calendar's create, edit and delete controls are disabled.

### Requirement: CalDAV connections
**Đợt:** MVP

The desktop SHALL discover read-only iCloud calendars using an Apple Account and app-specific password, and SHALL support other CalDAV servers over HTTPS.

#### Scenario: Invalid credentials

- **GIVEN** an iCloud or generic CalDAV setup
- **WHEN** authentication fails
- **THEN** the UI offers credential correction and preserves existing cached calendars.

#### Scenario: Discover iCloud calendars

- **GIVEN** an Apple Account and valid app-specific password
- **WHEN** discovery succeeds
- **THEN** the user can select the calendars to view, and the selected calendars are read-only.

### Requirement: Published and generic ICS feed subscriptions
**Đợt:** MVP

The desktop SHALL subscribe to published Outlook, public iCloud and generic HTTPS iCalendar feeds, independent of F-Eco sign-in.

#### Scenario: Refresh failure

- **GIVEN** a subscribed URL with a previously cached snapshot
- **WHEN** a refresh receives invalid ICS
- **THEN** the prior events and last successful refresh time remain visible with a refresh error.

### Requirement: Read-only refresh
**Đợt:** MVP

The desktop SHALL refresh linked external calendars on demand and every 15 minutes while running, and SHALL keep their most recent successful data available offline.

#### Scenario: Periodic and manual refresh

- **GIVEN** a healthy linked external calendar and changes at the source
- **WHEN** the user selects Refresh or the 15-minute interval elapses
- **THEN** the source changes replace the corresponding cached events, including deletions, without altering device calendar events.

### Requirement: Credential isolation
**Đợt:** MVP

The desktop SHALL persist credentials and secret calendar URLs exclusively in the OS keychain.

#### Scenario: Locked keychain

- **GIVEN** a configured linked source
- **WHEN** the keychain is inaccessible
- **THEN** sync pauses for that source, offers recovery and the device calendar stays usable.
