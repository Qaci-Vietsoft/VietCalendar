## ADDED Requirements

### Requirement: Organization people discovery

The desktop SHALL expose exactly one Tìm người search field under Lịch người khác, with no separate people launcher. Typing SHALL open a results panel that searches all available organization sources and groups matches and status by signed-in account.

#### Scenario: First search with mixed accounts

- **WHEN** a user types in the field with a VietCalendar server session and linked Google Workspace and Microsoft 365 accounts
- **THEN** the Tổ chức VietCalendar group lists matching members of the signed-in user’s server organization, with Thêm and Họp với… actions on result rows in every source, and each eligible linked account offers incremental consent on first use, searches its own directory once authorized, and reports failures independently.

#### Scenario: Personal account or empty directory

- **WHEN** a source is personal Gmail or Outlook.com, restricted, or has zero matches
- **THEN** the group explains the specific reason and offers a work-account link, admin guidance or a revised search respectively.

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

The desktop SHALL let users start a guest draft from a person result, open guest and time comparison actions from quick create, reserve available VietCalendar server rooms and edit grants on manageable VietCalendar server calendars through Chia sẻ lịch… inside their per-calendar … menu.

#### Scenario: Plan with a colleague

- **WHEN** the user selects Họp với… and Tìm giờ chung
- **THEN** the draft contains that guest and shows known busy intervals or an explicit unavailable status for each attendee, preserving the draft while choosing a room.

#### Scenario: No rooms to book

- **WHEN** a user opens room booking without a VietCalendar server session or with an empty room inventory
- **THEN** the editor offers server sign-in via F-Eco SSO or password or explains that the organization has no configured rooms respectively.

### Requirement: Release-accessible test organization

The Render test deployment SHALL provide reproducible demo colleagues and events and support the owner's password sign-in in a signed release.

#### Scenario: Owner acceptance

- **WHEN** the owner follows the design's release sign-in steps and opens next Tuesday's calendar
- **THEN** the demo directory offers the three seeded colleagues, showing a named event for Minh, only Bận for An and an access explanation for Hoa.
