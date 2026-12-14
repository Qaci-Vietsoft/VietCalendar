# desktop-accounts Specification

## Purpose

Local-first device workspace, linked external accounts (Google, Microsoft, Apple CalDAV, read-only `.ics` subscriptions), two-way calendar sync, and optional F-Eco sign-in for the VietCalendar desktop client.

## Requirements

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

### Requirement: Account groups
**Đợt:** MVP

The desktop SHALL group linked calendars in "Lịch của tôi" under one collapsible header per account, with a menu offering sync now, choose calendars and remove account, and SHALL mark read-only calendars with a lock.

#### Scenario: Many calendars in one account

- **GIVEN** a Google account with five calendars
- **WHEN** the user collapses its header
- **THEN** its calendars are hidden from the list but their visibility choices are kept.

#### Scenario: Choose calendars

- **GIVEN** a linked account
- **WHEN** the user chooses Chọn lịch and clears one calendar
- **THEN** that calendar stops syncing and leaves the grid, and the others are unchanged.

#### Scenario: Remove an account

- **GIVEN** the device calendar and two linked accounts
- **WHEN** the user removes one account and confirms
- **THEN** its credentials, calendars, cached events and unsent edits are removed and the others keep their events.

### Requirement: Add a calendar
**Đợt:** MVP

The desktop SHALL provide one add button that offers Google, Microsoft, Apple iCloud and Khác and SHALL complete each in one short step followed by a calendar checklist where applicable.

#### Scenario: Failed connection

- **GIVEN** an invalid link or credentials
- **WHEN** the user submits the connect step
- **THEN** the dialog stays open with a plain-language error and nothing is added.

### Requirement: Choose the event calendar
**Đợt:** MVP

The event dialog SHALL offer a calendar dropdown grouped by account, default to the last used writable calendar and SHALL NOT allow a read-only calendar to be selected.

#### Scenario: Read-only calendar

- **GIVEN** a holiday calendar without write access
- **WHEN** the user opens the dropdown
- **THEN** the calendar is shown dimmed with a lock and cannot be chosen.

### Requirement: Two-way sync
**Đợt:** MVP

The desktop SHALL write events created, edited or deleted on a writable linked calendar back to the provider, SHALL show the change at once, and SHALL NOT silently drop a pending edit.

#### Scenario: Create on Google

- **GIVEN** a writable Google calendar and a connection
- **WHEN** the user creates an event in it
- **THEN** the event appears immediately and then exists in Google with the same fields.

#### Scenario: Offline edit

- **GIVEN** no connection
- **WHEN** the user edits a linked event
- **THEN** the edit is kept with a "chưa đồng bộ" mark and is sent once when the connection returns.

#### Scenario: Conflict

- **GIVEN** an event changed at the provider after the app last fetched it
- **WHEN** the app sends the user's edit and the provider rejects the version tag
- **THEN** the app re-fetches the event, reapplies the user's edit and retries once, and if that fails keeps the edit marked "chưa đồng bộ" with a retry action.

#### Scenario: Read-only link

- **GIVEN** a calendar subscribed from an .ics link
- **WHEN** the user opens it
- **THEN** it shows a lock and offers no create, edit or delete.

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

### Requirement: Browser sign-in for Google and Microsoft
**Đợt:** MVP

The desktop SHALL connect Google and Microsoft calendars with one sign-in button that uses the system browser, PKCE and a loopback redirect, SHALL request the calendar read-write scope, and SHALL store refresh tokens in the OS keychain.

#### Scenario: Connect Google

- **GIVEN** a configured Google client ID
- **WHEN** the user taps Đăng nhập bằng Google and approves access in the browser
- **THEN** the app lists the account's calendars all checked, and after Xong their events appear and can be edited where the calendar is writable, without typing any address.

#### Scenario: Canceled or mismatched sign-in

- **GIVEN** an active sign-in attempt
- **WHEN** the user cancels, the attempt times out or the callback state differs
- **THEN** no account is added and the device calendar is unchanged.

#### Scenario: Revoked access

- **GIVEN** a linked Google or Microsoft calendar
- **WHEN** the refresh token is rejected
- **THEN** the cached events stay visible and the calendar row asks the user to sign in again.

### Requirement: Apple calendars
**Đợt:** MVP

The desktop SHALL read Apple calendars from the system calendars on macOS after one permission prompt, and on Windows and Linux SHALL connect iCloud over CalDAV with an Apple Account and app-specific password, offering a button that opens Apple's page for creating one.

#### Scenario: macOS

- **GIVEN** macOS with iCloud calendars
- **WHEN** the user chooses Apple and allows calendar access
- **THEN** the system calendars are listed for selection and shown, with read-only calendars locked.

#### Scenario: Invalid credentials

- **GIVEN** Windows or Linux and a wrong app-specific password
- **WHEN** the user submits
- **THEN** the dialog stays open with a plain error and nothing is added.

### Requirement: Link calendars
**Đợt:** MVP

The desktop SHALL subscribe to a pasted .ics link as a read-only locked calendar, independent of F-Eco sign-in.

#### Scenario: Refresh failure

- **GIVEN** a subscribed link with a previously cached snapshot
- **WHEN** a refresh receives invalid ICS
- **THEN** the prior events and last successful refresh time remain visible with a refresh error.

### Requirement: Refresh
**Đợt:** MVP

The desktop SHALL refresh linked external calendars on demand and every 15 minutes while running after sending any pending edits, and SHALL keep their most recent successful data available offline.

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

### Requirement: Organization people discovery

The desktop SHALL expose exactly one Tìm người search field under Lịch người khác, with no separate people launcher. Typing SHALL open a results panel that searches only linked Google Workspace and Microsoft 365 directories and groups matches and status by signed-in account.

#### Scenario: First search with mixed accounts

- **WHEN** a user types in the field with a VietCalendar server session and linked Google Workspace and Microsoft 365 accounts
- **THEN** only Google Workspace and Microsoft 365 groups appear. Each eligible linked account offers incremental consent on first use, searches its own directory once authorized, reports failures independently and offers Thêm and Họp với… on each result.

#### Scenario: Personal account or empty directory

- **WHEN** a source is personal Gmail or Outlook.com, restricted, or has zero matches
- **THEN** a personal account group explains that a company Google Workspace or Microsoft 365 account is required and offers a work-account link. A restricted or empty directory shows admin guidance or its empty status respectively.

### Requirement: Source-qualified colleague calendars

The Store SHALL resolve access through the selected source and persist one checkbox row per added colleague calendar across restarts.

#### Scenario: Workspace shared calendars

- **WHEN** a user adds a shared colleague calendar by email
- **THEN** Google CalendarList insertion or reuse enables the permitted overlay, and shared and resource calendars already listed remain selectable.

#### Scenario: Microsoft delegated calendar

- **WHEN** a work-account user selects a directory colleague who shared calendar details
- **THEN** the overlay reads that colleague's shared calendar view through the selected account.

#### Scenario: Limited or revoked access

- **WHEN** detail access is absent or revoked
- **THEN** the client clears previously visible details and displays only grey Bận blocks from authorized availability, or an unavailable state if availability cannot be read.

### Requirement: Discoverable organization scheduling

The desktop SHALL let users start a guest draft from a person result, open guest and time comparison actions from quick create, and edit grants on manageable VietCalendar server calendars through Chia sẻ lịch… inside their per-calendar … menu.

#### Scenario: Plan with a colleague

- **WHEN** the user selects Họp với… and Tìm giờ chung
- **THEN** the draft contains that guest and shows known busy intervals or an explicit unavailable status for each attendee.

#### Scenario: Room picker disabled

- **WHEN** the server directory feature flag is disabled in the desktop
- **THEN** the meeting editor hides the room picker and retains the free-text location field.

### Requirement: Optional V-Eco sign-in

The desktop SHALL offer Đăng nhập V-Eco with the subtitle Đồng bộ và gửi lời mời. The server and password fields SHALL remain available under advanced options.

#### Scenario: Password sign-in

- **WHEN** the user opens the advanced options and signs in to the configured server
- **THEN** the desktop enables server calendar sync and invitations and continues to search only the linked work directories.
