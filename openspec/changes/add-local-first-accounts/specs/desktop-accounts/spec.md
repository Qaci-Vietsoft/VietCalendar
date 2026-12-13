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
- **WHEN** the user selects remove on an account with pending edits
- **THEN** the UI requests explicit discard confirmation and cancellation retains all groups and edits.

### Requirement: Collaboration access
**Đợt:** MVP

The desktop SHALL enable server collaboration only for the selected authenticated server account with the relevant permission.

#### Scenario: Switch context

- **GIVEN** a device calendar and an authorized F-Eco calendar
- **WHEN** the user switches from device to F-Eco
- **THEN** invitations, sharing, directory, rooms and booking pages become available according to permissions.

### Requirement: Google connection
**Đợt:** MVP

Google SHALL support two-way synchronization on writable calendars using desktop browser OAuth with PKCE and loopback, and offer read-only private iCal subscription when no client ID is configured.

#### Scenario: Configured client

- **GIVEN** a configured desktop client ID
- **WHEN** consent succeeds and the user edits a writable Google event
- **THEN** the edit reaches Google and subsequent remote edits appear locally.

#### Scenario: Missing Google registration

- **GIVEN** no configured client ID
- **WHEN** the user selects Google
- **THEN** the dialog requests a secret iCal URL and labels the connection read-only.

#### Scenario: Canceled browser consent

- **GIVEN** an active Google connection attempt
- **WHEN** the user cancels consent or the callback state differs
- **THEN** no account is added and the existing calendar remains writable.

### Requirement: CalDAV connections
**Đợt:** MVP

The desktop SHALL discover iCloud calendars with an app-specific password and support other CalDAV servers with their advertised access rights.

#### Scenario: Invalid credentials

- **GIVEN** an iCloud or generic CalDAV setup
- **WHEN** authentication fails
- **THEN** the UI offers credential correction and preserves existing cached calendars.

#### Scenario: Discover iCloud calendars

- **GIVEN** an Apple Account and valid app-specific password
- **WHEN** discovery succeeds
- **THEN** the user can select calendars and edit only writable ones.

### Requirement: Feed subscriptions
**Đợt:** MVP

The desktop SHALL support published Outlook and other ICS URLs as read-only subscriptions independent of F-Eco.

#### Scenario: Refresh failure

- **GIVEN** a subscribed URL with a previously cached snapshot
- **WHEN** a refresh receives invalid ICS
- **THEN** the prior events remain visible with a refresh error and edits remain disabled.

### Requirement: Offline sync
**Đợt:** MVP

Linked calendars SHALL retain cached data, queue permitted offline edits durably, and refresh periodically and on reconnect.

#### Scenario: Remote conflict

- **GIVEN** an offline edit and a later remote revision
- **WHEN** connectivity returns
- **THEN** the UI displays a conflict, retains both versions and offers the server version or a new copy of the local edit.

#### Scenario: Resume pending work

- **GIVEN** a linked calendar with an offline edit
- **WHEN** the app restarts and the source becomes reachable
- **THEN** the queued change reaches the source once and the last successful refresh time advances.

#### Scenario: Periodic refresh

- **GIVEN** a healthy cached linked calendar
- **WHEN** a refresh interval elapses while the desktop runs
- **THEN** remote edits appear without the user opening account settings.

### Requirement: Credential isolation
**Đợt:** MVP

The desktop SHALL persist credentials and secret calendar URLs exclusively in the OS keychain.

#### Scenario: Locked keychain

- **GIVEN** a configured linked source
- **WHEN** the keychain is inaccessible
- **THEN** sync pauses for that source, offers recovery and the device calendar stays usable.
