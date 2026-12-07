## MODIFIED Requirements

### Requirement: Common openings

Both `/availability` and `/suggestions` SHALL accept optional `resourceIds` alongside `userIds` scoped strictly to the caller's active organization, and `/suggestions` SHALL fit participants' configured working windows in their local timezones while avoiding busy intervals and conflicting resources.

#### Scenario: Find a meeting across zones

- **WHEN** same-organization participants have different working windows, an accepted meeting, busy focus time, an absence or a selected room/device
- **THEN** suggestions fit the intersection after blocking conflicts, allowing adjacent appointments.

#### Scenario: Use a workday adjustment

- **WHEN** an administrator overrides a date as `nghỉ bù` or `làm bù`
- **THEN** suggestions account for that override.

#### Scenario: Reject cross-organization availability lookups

- **WHEN** a caller passes a `userId` or `resourceId` outside their active organization to `/availability` or `/suggestions`
- **THEN** the API excludes or rejects the out-of-organization ID without disclosing busy intervals.
