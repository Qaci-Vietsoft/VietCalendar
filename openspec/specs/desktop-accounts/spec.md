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

With a configured server, the desktop SHALL offer F-Eco sign-in as one unobtrusive entry that explains it connects VietMail, VietMeet and the organization, and SHALL NOT present an account-management page.

#### Scenario: Sign in later

- **GIVEN** a configured server and a user working with the device calendar
- **WHEN** the user signs in to F-Eco
- **THEN** organization people, invitations, sharing and rooms become available and the device calendar is unchanged.

### Requirement: Collaboration access
**Đợt:** MVP

The desktop SHALL enable server collaboration only for a signed-in F-Eco user with the relevant permission. Guests of a linked Google or Microsoft calendar do not need that sign-in.

#### Scenario: Signed out

- **GIVEN** no F-Eco sign-in
- **WHEN** the user creates an event
- **THEN** server invitations, rooms and booking pages are not offered and the event saves to the selected device or linked calendar.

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

With a configured server, the desktop SHALL offer Đăng nhập V-Eco with the subtitle Đồng bộ và gửi lời mời. The server and password fields SHALL remain available under advanced options.

#### Scenario: Password sign-in

- **WHEN** the user opens the advanced options and signs in to the configured server
- **THEN** the desktop enables server calendar sync and invitations and continues to search only the linked work directories.

### Requirement: No server unless configured
**Đợt:** MVP

The desktop SHALL NOT contain a built-in server address and SHALL treat a server as configured only when `VIETCALENDAR_SERVER_URL` is set or a saved address differs from the former default and from the retired test server.

#### Scenario: Fresh profile

- **GIVEN** a new profile with no environment configuration
- **WHEN** the app starts, also from the V-Eco launcher with a launch code
- **THEN** it sends no sign-in or server request and shows no warning.

#### Scenario: Upgraded profile with the retired test server

- **GIVEN** a v0.1.3 profile whose saved address is the retired test server, with a saved sign-in and cached server data
- **WHEN** the app starts
- **THEN** it sends no request, keeps local calendars, and leaves the cache, unsent edits and saved sign-in on disk.

#### Scenario: Launcher points at a local identity server

- **GIVEN** a launch code and a local `FECO_SERVER_URL`, with no configured VietCalendar address
- **WHEN** the desktop starts
- **THEN** it sends no sign-in or server request.

#### Scenario: Configured developer server

- **GIVEN** an environment or saved address of another server
- **WHEN** the app starts
- **THEN** V-Eco sign-in, password sign-in, server calendars and sharing are offered as before.

### Requirement: Server features are hidden without a server
**Đợt:** MVP

Without a configured server the desktop SHALL NOT offer V-Eco sign-in, password sign-in, server calendars or sharing, and SHALL NOT show controls that only work with a server.

#### Scenario: Sidebar without a server

- **WHEN** the user opens the sidebar and the event editor
- **THEN** no V-Eco sign-in entry or sign-in prompt is shown.

#### Scenario: Sign out with queued edits

- **GIVEN** a server session with edits still queued
- **WHEN** the user signs out
- **THEN** the desktop refuses sign-out, explains that changes are waiting to sync, and keeps those edits.

### Requirement: Working hours
**Đợt:** MVP

The desktop SHALL keep working days with a start and end time on the device, default Monday to Friday 08:00–17:00, editable in Cài đặt, and SHALL shade time outside them in Day and Week view.

#### Scenario: Change working hours

- **WHEN** the user selects Monday to Saturday, 09:00 to 18:00 and restarts the app
- **THEN** the setting is kept and Day and Week view shade the time outside it.

#### Scenario: Invalid hours

- **WHEN** the end is not after the start or a time is not a valid HH:MM
- **THEN** the previous setting is kept and an error is shown.

### Requirement: Free-time suggestions without a server
**Đợt:** MVP

Without a server session, Tìm giờ chung SHALL suggest only times inside working hours that do not overlap busy events of the user or busy time known for the guests, and SHALL finish with a list or an empty result.

#### Scenario: Busy morning

- **GIVEN** a busy event from 08:00 to 10:00 on a working day
- **WHEN** the user opens Tìm giờ chung for a one-hour event on that day
- **THEN** the first suggestion starts at 10:00 and none starts before 08:00 or ends after 17:00.

#### Scenario: Hidden busy calendar

- **GIVEN** a busy event on a hidden calendar
- **WHEN** the user asks for free-time suggestions
- **THEN** no suggestion overlaps that event.

#### Scenario: Declined meeting

- **GIVEN** a meeting on a linked calendar that the user declined
- **WHEN** the user asks for free-time suggestions
- **THEN** its time counts as free.

#### Scenario: Calendar without invitations

- **GIVEN** a device calendar selected in the form
- **WHEN** the user opens Tìm giờ chung
- **THEN** suggestions are offered although guests cannot be invited there.

#### Scenario: Several guests found by separate searches

- **GIVEN** two colleagues added as guests from two directory searches
- **WHEN** suggestions load
- **THEN** the busy time of both is asked for.

#### Scenario: Open and update suggestions without guests

- **WHEN** the user opens Tìm giờ chung from quick create without guests and then changes the draft date
- **THEN** suggestions load on open and refresh for the changed date.

#### Scenario: Clock change

- **GIVEN** working hours that include a daylight-saving transition
- **WHEN** the user asks for suggestions
- **THEN** every offered slot has the requested duration in elapsed time.

### Requirement: Linked calendar invitations
**Đợt:** MVP

The desktop SHALL use the linked Google or Microsoft calendar to manage guests and deliver meeting invitations and cancellations using the existing account authorization.

#### Scenario: Save a meeting while offline
- **WHEN** an organizer saves a Google or Microsoft event with guests while offline
- **THEN** the edit remains queued and retry uses the same operation identity

#### Scenario: Refresh an existing meeting
- **WHEN** the desktop refreshes a meeting from its provider
- **THEN** the guest list displays provider responses and refresh sends no invitations

#### Scenario: Undo a delete that was not sent
- **WHEN** an organizer deletes a meeting while offline and undoes it before the delete is sent
- **THEN** guests receive neither a cancellation nor a new invitation

#### Scenario: Undo an edit that was not sent
- **WHEN** an organizer undoes an edit that never left the device
- **THEN** nothing is sent to the provider and changes made there in the meantime are kept

#### Scenario: Type a guest and save
- **WHEN** the user saves an event with a valid address typed in the guest field
- **THEN** that address is saved as a guest
- **AND** an invalid address keeps the form open with a message

#### Scenario: Guests changed after the form was opened
- **WHEN** a sync brings another guest while the event form is open and the user saves another change
- **THEN** that guest stays on the meeting

### Requirement: Only the organizer changes a meeting
**Đợt:** MVP

The desktop SHALL treat the user as the organizer only when the provider says so, and MUST NOT change or cancel a meeting for others when the user is a guest or was not invited.

#### Scenario: Someone else's meeting on a shared calendar
- **WHEN** the user edits or deletes a meeting with guests on a writable shared calendar and the provider does not name them as its organizer
- **THEN** the desktop refuses it with a message and nobody is notified

#### Scenario: Event without guests on a shared calendar
- **WHEN** the user edits an event without guests on a writable shared calendar
- **THEN** the change is saved to the provider

#### Scenario: First edit after an upgrade
- **WHEN** the user edits an event that has not been refreshed since the upgrade
- **THEN** the desktop reads the provider's copy before it writes, and refuses the edit if the meeting is not the user's

### Requirement: Meeting change notifications
**Đợt:** MVP

The desktop SHALL have guests notified when the organizer changes the time, place, title, recurrence or guests of a meeting, wherever the meeting was created, and MUST preserve the attendee records the organizer did not change.

#### Scenario: Move a meeting created outside the desktop
- **WHEN** an organizer moves a Google meeting that was created in Google Calendar
- **THEN** the desktop asks Google to notify the guests and leaves the guest list intact

#### Scenario: Change only personal details
- **WHEN** an organizer changes only their reminders or calendar colour
- **THEN** the desktop does not ask the provider to notify anyone

#### Scenario: Change a whole series from its first occurrence
- **WHEN** an organizer changes this and following occurrences starting at the first one
- **THEN** the existing series is updated without a cancellation or a new invitation

#### Scenario: Change only personal details from a later occurrence on
- **WHEN** an organizer changes only reminders, the type, the meeting link or outer spaces for this and following occurrences
- **THEN** the desktop refuses it with a message, and the series is neither split nor sent to guests

#### Scenario: Move a series after a guest answered for one date
- **WHEN** an organizer moves or renames a whole Google series in which a guest answered for one date only
- **THEN** the series is updated and that date shows the new details

### Requirement: Queued meeting edits
**Đợt:** MVP

The desktop SHALL merge a queued edit into the current provider state and send only what the user changed.

#### Scenario: A guest answers before the edit is sent
- **WHEN** a guest's answer changes the provider version of a meeting with a queued edit or cancellation
- **THEN** the edit or cancellation is sent once and the answer is kept

#### Scenario: The provider refuses an edit
- **WHEN** a queued edit cannot succeed because the meeting is gone, read-only or invalid
- **THEN** edits of other events are still sent
- **AND** the user sees which event failed and can retry or discard the change

#### Scenario: A recurring change the provider cannot save
- **WHEN** the user adds a guest to one occurrence and the calendar cannot send that change
- **THEN** the desktop refuses it with a message before anything is queued

#### Scenario: Switch to a calendar without invitations
- **WHEN** the user selects a device, Apple, or subscribed calendar in the event editor
- **THEN** the guest field shows that a Google or Outlook calendar is required and retains the draft

### Requirement: Linked calendar responses
**Đợt:** MVP

The desktop SHALL use the linked provider to submit the current attendee's answer.

#### Scenario: Answer a read-only invitation
- **WHEN** an attendee chooses Yes, No, or Maybe on an invitation they cannot edit
- **THEN** the provider receives the selected reply without changes to other event fields

#### Scenario: Change the answer while one is being sent
- **WHEN** an attendee chooses another answer before the first one is confirmed
- **THEN** the last answer is sent after the first

### Requirement: Invited user's own copy
**Đợt:** MVP

The desktop SHALL let a guest remove a meeting from their own calendar and change its reminders without changing the meeting for others.

#### Scenario: Remove an invitation
- **WHEN** a guest deletes a meeting or a whole series from their calendar
- **THEN** only their copy is removed and no notification is requested

#### Scenario: Change something else
- **WHEN** a guest changes the title, time or guests, or a single occurrence of a series
- **THEN** the desktop refuses it with a message and nothing is queued

### Requirement: Email reminder availability
**Đợt:** MVP

The desktop SHALL offer new email reminders on Google calendars and on calendars of a configured VietCalendar server, and display existing email reminders on any calendar that has them.

#### Scenario: Add a reminder on a different calendar
- **WHEN** the user adds a reminder to a device, Outlook, Apple or subscribed calendar
- **THEN** the editor offers only the in-app channel and retains previously saved email reminders
