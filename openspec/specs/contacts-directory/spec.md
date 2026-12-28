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

### Requirement: Contacts on the device
**Đợt:** MVP

The desktop SHALL let the user add, edit and delete contacts on the Danh bạ screen, SHALL keep them in the local database without any server, and SHALL list them by Vietnamese given name and then full name.

#### Scenario: Survive restart

- **WHEN** the user adds a contact and restarts the app
- **THEN** the contact is listed and can be edited and deleted.

#### Scenario: Vietnamese order

- **GIVEN** contacts with given names Đức, Bình, Ân, Dũng, Ánh and An
- **WHEN** the screen lists them
- **THEN** the order is An, Ánh, Ân, Bình, Dũng, Đức.

#### Scenario: Duplicate email

- **GIVEN** a contact with an email address
- **WHEN** the user adds another contact with the same address in any letter case
- **THEN** nothing is added and an error is shown.

#### Scenario: Invalid email

- **WHEN** the user saves a contact with a missing email user or domain
- **THEN** the contact is rejected and the dialog identifies the email field as invalid.

#### Scenario: Upgrade keeps data

- **GIVEN** a database written by v0.1.3
- **WHEN** this version opens it
- **THEN** its calendars and events are unchanged and contacts can be added.

### Requirement: Birthdays from device contacts
**Đợt:** MVP

The desktop SHALL show solar and lunar birthdays of device contacts every year on the Sinh nhật layer, with the same day rules and titles as the server.

#### Scenario: Lunar birthday

- **GIVEN** a contact born 15/8 âm lịch
- **WHEN** the user views the matching solar day of any supported year
- **THEN** an all-day entry titled with the contact name and `15/8 âm lịch` is shown.

#### Scenario: Short month

- **GIVEN** a solar birthday on 29 February
- **WHEN** the year is not a leap year
- **THEN** the entry is shown on 28 February.

### Requirement: Guest autocomplete from contacts and directory
**Đợt:** MVP

The event editor SHALL suggest guests from device contacts, matching with or without Vietnamese accents, and from the linked company directory search.

#### Scenario: Search without accents

- **GIVEN** a contact `Phạm Thành Đạt`
- **WHEN** the user types `dat` in Thêm khách on a calendar that can invite guests
- **THEN** that contact is suggested.

#### Scenario: Directory result

- **GIVEN** a linked work account whose directory returns a colleague
- **WHEN** the user types their name in Thêm khách
- **THEN** the colleague is suggested once, also if also saved as a contact.

#### Scenario: Independent directory results

- **GIVEN** results for a search in the sidebar
- **WHEN** the user searches for a different colleague in the event editor
- **THEN** the sidebar keeps its own results and the editor shows results for its guest query.
