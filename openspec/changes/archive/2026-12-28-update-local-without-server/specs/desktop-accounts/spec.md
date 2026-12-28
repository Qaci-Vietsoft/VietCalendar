## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Optional F-Eco sign-in
**Đợt:** MVP

With a configured server, the desktop SHALL offer F-Eco sign-in as one unobtrusive entry that explains it connects VietMail, VietMeet and the organization, and SHALL NOT present an account-management page.

#### Scenario: Sign in later

- **GIVEN** a configured server and a user working with the device calendar
- **WHEN** the user signs in to F-Eco
- **THEN** organization people, invitations, sharing and rooms become available and the device calendar is unchanged.

### Requirement: Optional V-Eco sign-in

With a configured server, the desktop SHALL offer Đăng nhập V-Eco with the subtitle Đồng bộ và gửi lời mời. The server and password fields SHALL remain available under advanced options.

#### Scenario: Password sign-in

- **WHEN** the user opens the advanced options and signs in to the configured server
- **THEN** the desktop enables server calendar sync and invitations and continues to search only the linked work directories.
