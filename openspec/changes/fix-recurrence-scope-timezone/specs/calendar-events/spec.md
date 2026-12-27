## ADDED Requirements

### Requirement: Occurrence edits apply to the chosen scope
**Đợt:** MVP

The form for one occurrence of a repeating event SHALL show that occurrence's date, time and fields. Saving MUST change only the chosen scope and MUST NOT add an event on another date. For "all" and "this and following", only the fields the user changed SHALL be applied, and a changed date or time SHALL move the series by the same difference.

#### Scenario: Change the title of one occurrence

- **GIVEN** a daily event starting on the 22nd
- **WHEN** the user opens the occurrence on the 24th, changes only the title and saves "this event only"
- **THEN** the form showed the 24th, only the 24th has the new title, and each day still has exactly one occurrence.

#### Scenario: Change the title of the whole series from a later occurrence

- **GIVEN** a daily event starting on the 22nd
- **WHEN** the user opens the occurrence on the 28th, changes only the title and saves "all events"
- **THEN** the series still starts on the 22nd at the same time.

#### Scenario: Move the whole series from a later occurrence

- **WHEN** the user opens an occurrence, moves it one day later and one hour later, and saves "all events"
- **THEN** the series starts one day and one hour later, and deleted occurrences stay deleted.

#### Scenario: Edit an exception again

- **GIVEN** an occurrence that already differs from its series
- **WHEN** the user opens it and saves another change to it
- **THEN** the form showed the exception's values and the series is unchanged.
