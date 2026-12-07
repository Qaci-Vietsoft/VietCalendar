## MODIFIED Requirements

### Requirement: Directory selection

Guest selection SHALL support personal contacts and people, groups and departments scoped strictly to the caller's active organization via `/directory/people`, `/directory/groups` and `/directory/departments`, using case-insensitive substring matching (without Vietnamese diacritic folding).

#### Scenario: Select overlapping recipients

- **WHEN** the user chooses a group and separately chooses one of its members within the active organization
- **THEN** the group expands to current members of that organization and the duplicate address is invited once.

#### Scenario: Isolate directory across organizations

- **WHEN** a member of Organization A queries `/directory/people`, `/directory/groups` or `/directory/departments`
- **THEN** no users, groups or departments from Organization B or other personal spaces are returned.
