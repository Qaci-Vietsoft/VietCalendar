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
