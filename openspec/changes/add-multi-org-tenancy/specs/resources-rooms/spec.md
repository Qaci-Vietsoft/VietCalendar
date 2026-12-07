## MODIFIED Requirements

### Requirement: Resource discovery

The resource picker SHALL list rooms and equipment belonging strictly to the caller's active organization from `/resources`, with floor, capacity and equipment filters and a way to show their calendars.

#### Scenario: Narrow the resource list

- **WHEN** a meeting organizer applies floor, capacity or equipment filters in their active organization
- **THEN** the picker displays only matching resources belonging to that organization.
