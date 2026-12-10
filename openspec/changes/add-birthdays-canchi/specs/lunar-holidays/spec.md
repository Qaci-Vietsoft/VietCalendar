## ADDED Requirements

### Requirement: Can Chi almanac metadata and 2026–2030 reference accuracy
**Đợt:** MVP

The almanac service SHALL return Vietnamese Can Chi labels (`canChiYear`, `canChiMonth`, `canChiDay`) for supported dates (1900–2099), and the UTC+7 lunar conversion engine MUST match 100% of the verified 2026–2030 Vietnamese lunar reference dataset in automated tests.

#### Scenario: Retrieve Can Chi for a date

- **WHEN** a client requests `/almanac` for a date within 1900–2099
- **THEN** the response includes accurate Vietnamese `canChiYear`, `canChiMonth`, and `canChiDay` strings alongside the lunar date.

### Requirement: Lunar short-month recurrence policy
**Đợt:** MVP

Lunar recurrence rules SHALL support a `shortMonth` policy (`clamp_last_day` or `skip`) in addition to `leapMonth` (`regular`, `leap`, `both`) so events anchored on lunar day 30 can either resolve to day 29 in a 29-day lunar month or skip that month.

#### Scenario: Lunar day 30 with clamp_last_day in a 29-day month

- **WHEN** a yearly lunar event on day 30 uses `shortMonth: "clamp_last_day"` and the target year's lunar month has only 29 days
- **THEN** the occurrence expands on lunar day 29 of that month.
