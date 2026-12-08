# vietcal-core

Pure Rust calendar logic shared by the VietCalendar API and desktop.

- `lunar::solar_to_lunar` converts Vietnamese civil dates. `holidays::almanac` and `holidays::day_type` apply caller-supplied day adjustments.
- `rrule::Rule` parses supported RRULEs. `time::instances_in` expands timed, all-day and lunar series within an explicit budget.
- `ics::parse_import` and `ics::serialize` read and write event series and exceptions. Callers supply the missing UID generator and export timestamp.

Run `cargo test -p vietcal-core` to verify the shared fixtures.
