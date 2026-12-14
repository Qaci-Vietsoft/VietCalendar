# contacts-directory Specification

## Purpose

Owns private user contacts and organization-wide directory discovery for people, groups and departments. Excludes meeting invitation delivery and calendar sharing grants.

## Requirements

### Requirement: Personal contacts
**Đợt:** MVP

Users SHALL be able to maintain private contacts through `/contacts` and `/contacts/{id}`, with filtering performed via case-insensitive substring matching (without Vietnamese diacritic folding).

#### Scenario: Read another account's contacts

- **WHEN** a different account opens its contact list
- **THEN** the first account's private contacts are absent.

### Requirement: Directory selection
**Đợt:** MVP

Guest selection SHALL support personal contacts and organization people, groups and departments via `/directory/people`, `/directory/groups` and `/directory/departments`, using case-insensitive substring matching (without Vietnamese diacritic folding).

#### Scenario: Select overlapping recipients

- **WHEN** the user chooses a group and separately chooses one of its members
- **THEN** the group expands to current members and the duplicate address is invited once.

### Requirement: Contact solar and lunar birthdays
**Đợt:** MVP

Personal contacts SHALL support an optional solar or lunar birthday (month, day, optional birth year, calendar type, and leap-month flag), and VietCalendar SHALL project those birthdays as recurring all-day entries on a toggleable "Sinh nhật" overlay using `clamp_last_day` for lunar short months.

#### Scenario: Lunar birthday appears on calendar

- **WHEN** a user saves a contact with a lunar birthday (e.g., 15/08 âm lịch) and enables the "Sinh nhật" overlay
- **THEN** the corresponding solar date for each queried year displays the contact's birthday entry.

### Requirement: Vietnamese name sorting and accent-insensitive search
**Đợt:** MVP

Personal contacts (`GET /contacts`) and organization directory listings (`GET /directory/people`) SHALL sort people primarily by Vietnamese given name (last whitespace-delimited token) and secondarily by full name using Vietnamese alphabetical collation (`A < Ă < Â`, `D < Đ`, `E < Ê`, `O < Ô < Ơ`, `U < Ư`), and SHALL support accent-insensitive search queries.

#### Scenario: Sort by Vietnamese given name and diacritics

- **WHEN** a contact list contains `Nguyễn Minh Bình`, `Trần Văn An`, and `Phạm Thành Đạt`
- **THEN** `GET /contacts` returns them in the order `Trần Văn An`, `Nguyễn Minh Bình`, `Phạm Thành Đạt`.

#### Scenario: Accent-insensitive contact search

- **WHEN** a user searches contacts with query `dat`
- **THEN** `Phạm Thành Đạt` is included in the results.
