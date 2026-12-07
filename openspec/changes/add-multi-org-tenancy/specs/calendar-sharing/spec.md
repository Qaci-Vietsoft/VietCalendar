## MODIFIED Requirements

### Requirement: Calendar access levels

Calendar owners and managers SHALL be able to replace the full grant list of `busy`, `details`, `edit` or `manage` access for people and groups belonging to the calendar's organization via `PUT /calendars/{id}/acl` and set an organization default via `/calendars/{id}`, with `effectiveRole` computed only for members of that organization as the maximum of `orgDefault` and matching user or group grants.

#### Scenario: Show busy-only access

- **WHEN** a same-organization member with busy access requests the calendar's occurrences
- **THEN** the member can see blocked intervals without event titles or descriptions.

#### Scenario: Revoke a share

- **WHEN** a manager replaces the ACL via `PUT /calendars/{id}/acl` to remove a grant and the viewer has no equivalent access through another grant or `orgDefault`
- **THEN** the next online request reflects the reduced `effectiveRole`.

#### Scenario: Deny cross-organization calendar access

- **WHEN** a user outside the calendar's organization requests its occurrences or attempts to add a cross-organization principal in `PUT /calendars/{id}/acl`
- **THEN** the API denies access (`404` or `422`) even if the calendar sets `orgDefault` to `busy` or `details`.
