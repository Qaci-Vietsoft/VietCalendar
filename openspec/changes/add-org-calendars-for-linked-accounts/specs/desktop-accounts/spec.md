## ADDED Requirements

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
