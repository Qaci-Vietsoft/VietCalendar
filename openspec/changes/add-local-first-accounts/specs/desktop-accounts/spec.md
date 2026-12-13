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

### Requirement: Calendar list and filter
**Đợt:** MVP

The desktop SHALL show a sidebar with "Lịch của tôi" (the device calendar and added calendars) and "Lịch người khác", each row a colour marker and a checkbox that shows or hides that calendar on the grid, and SHALL keep management actions out of the row until it is hovered.

#### Scenario: Filter the grid

- **GIVEN** the device calendar and two added calendars
- **WHEN** the user clears one checkbox
- **THEN** that calendar's events leave the grid and the others keep their colours.

#### Scenario: Toggle a group

- **GIVEN** several calendars in a group
- **WHEN** the user toggles the group
- **THEN** all calendars in that group are shown or hidden together.

### Requirement: Add a calendar
**Đợt:** MVP

The desktop SHALL provide one add button that offers Google, Apple iCloud, Outlook and Khác and SHALL complete each in a single connect step.

#### Scenario: Remove one calendar

- **GIVEN** the device calendar and two added calendars
- **WHEN** the user chooses Gỡ in a calendar's hover menu and confirms
- **THEN** that calendar's credentials and cached events are removed and the other calendars keep their events.

#### Scenario: Failed connection

- **GIVEN** an invalid address or credentials
- **WHEN** the user submits the connect step
- **THEN** the dialog stays open with a plain-language error and nothing is added.

### Requirement: Other people's calendars
**Đợt:** MVP

The desktop SHALL list under "Lịch người khác" the calendars of people who shared with the user and, when signed in to F-Eco, organization members, and SHALL let the user add them with a checkbox row.

#### Scenario: Not signed in

- **GIVEN** no F-Eco sign-in
- **WHEN** the user opens the add control of that section
- **THEN** the desktop explains that finding people in the organization needs F-Eco and does not block the device calendar.

### Requirement: Optional F-Eco sign-in
**Đợt:** MVP

The desktop SHALL offer F-Eco sign-in as one unobtrusive entry that explains it connects VietMail, VietMeet and the organization, and SHALL NOT present an account-management page.

#### Scenario: Sign in later

- **GIVEN** a user working with the device calendar
- **WHEN** the user signs in to F-Eco
- **THEN** organization people, invitations, sharing and rooms become available and the device calendar is unchanged.

### Requirement: Collaboration access
**Đợt:** MVP

The desktop SHALL enable server collaboration only for a signed-in F-Eco user with the relevant permission.

#### Scenario: Signed out

- **GIVEN** no F-Eco sign-in
- **WHEN** the user creates an event
- **THEN** invitations, rooms and booking pages are not offered and the event saves to the device calendar.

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
