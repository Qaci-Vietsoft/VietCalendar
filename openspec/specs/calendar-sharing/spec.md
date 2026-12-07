# calendar-sharing Specification

## Purpose

Organization visibility and delegated calendar permissions.

## Requirements

### Requirement: Calendar access levels

Calendar owners and managers SHALL be able to delegate busy, details, edit or manage access to people and groups via `/calendars/{id}/acl` and set an organization default via `/calendars/{id}`.

#### Scenario: Show busy-only access

- **WHEN** a member with busy access requests the calendar's occurrences
- **THEN** the member can see blocked intervals without event titles or descriptions.

#### Scenario: Revoke a share

- **WHEN** a manager removes a grant and the viewer has no equivalent access through another grant
- **THEN** the next online request reflects the reduced access.

### Requirement: Enforce calendar writes

The API SHALL enforce sharing permissions on event mutations, searching and interchange.

#### Scenario: Attempt a read-only edit

- **WHEN** a user with details access tries to change an event
- **THEN** the write is denied and the event is unchanged.
