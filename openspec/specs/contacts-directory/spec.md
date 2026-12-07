# contacts-directory Specification

## Purpose

Private contacts and organization-wide invitee discovery.

## Requirements

### Requirement: Personal contacts

Users SHALL be able to maintain private contacts through `/contacts` and `/contacts/{id}`.

#### Scenario: Read another account's contacts

- **WHEN** a different account opens its contact list
- **THEN** the first account's private contacts are absent.

### Requirement: Directory selection

Guest selection SHALL support personal contacts and organization people, groups and departments via `/directory/people`, `/directory/groups` and `/directory/departments`.

#### Scenario: Select overlapping recipients

- **WHEN** the user chooses a group and separately chooses one of its members
- **THEN** the group expands to current members and the duplicate address is invited once.
