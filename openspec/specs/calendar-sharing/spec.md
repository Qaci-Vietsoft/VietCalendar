# calendar-sharing Specification

## Purpose

Owns calendar lifecycle management, organization-wide defaults and delegated calendar access control lists. Excludes meeting invitation attendee links and public booking API operations.

## Requirements

### Requirement: Calendar management
**Đợt:** MVP

Authenticated users SHALL be able to create, update and delete owned or managed calendars through `POST /calendars`, `PUT /calendars/{id}` and `DELETE /calendars/{id}`, while primary calendars and resource calendars SHALL be protected from deletion (`403`).

#### Scenario: Protect primary and resource calendars

- **WHEN** a user attempts to delete a primary calendar or a resource calendar via `DELETE /calendars/{id}`
- **THEN** the API rejects the request with `403` (`Calendar protected`).

### Requirement: Calendar access levels
**Đợt:** Beta

Calendar owners and managers SHALL be able to replace the full grant list of `busy`, `details`, `edit` or `manage` access for people and groups via `PUT /calendars/{id}/acl` and set an organization default via `/calendars/{id}`, with `effectiveRole` computed as the maximum of `orgDefault` and matching user or group grants.

#### Scenario: Show busy-only access

- **WHEN** a member with busy access requests the calendar's occurrences
- **THEN** the member can see blocked intervals without event titles or descriptions.

#### Scenario: Revoke a share

- **WHEN** a manager replaces the ACL via `PUT /calendars/{id}/acl` to remove a grant and the viewer has no equivalent access through another grant or `orgDefault`
- **THEN** the next online request reflects the reduced `effectiveRole`.

### Requirement: Enforce calendar writes
**Đợt:** Beta

The API SHALL enforce sharing permissions on event mutations, searching and interchange.

#### Scenario: Attempt a read-only edit

- **WHEN** a user with details access tries to change an event
- **THEN** the write is denied and the event is unchanged.
