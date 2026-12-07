## MODIFIED Requirements

### Requirement: Find people overlays

`Tìm người` SHALL overlay up to five active-organization colleagues using the viewer's permissions (excluding resource calendars and deduplicating busy blocks against detailed events), persist pinned colleagues per account and organization via `/me/settings`, keep overlay blocks read-only and hidden offline, and label `none`-access colleagues.

#### Scenario: Compare detailed, busy and no access

- **WHEN** the viewer selects colleagues in day or week view
- **THEN** the overlay uses `/occurrences` for `details` calendars, `/availability` (deduplicated against detailed events) for time-only `Bận` blocks, excludes resource calendars and shows `none`-access colleagues with a no-access label.

#### Scenario: Use other views or offline mode

- **WHEN** the viewer switches to month, agenda or year, or goes offline
- **THEN** month and agenda display detailed overlays, year displays no people overlay and offline mode hides colleague overlays.

#### Scenario: Persist pinned colleagues across devices

- **WHEN** a user pins colleagues in `Tìm người` on one browser and signs in on another browser in the same organization
- **THEN** the same pinned colleagues are restored from `/me/settings`.
