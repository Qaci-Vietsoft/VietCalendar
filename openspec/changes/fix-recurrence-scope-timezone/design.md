# Design

- The form is filled from the occurrence's effective event (`Store::event_at`) with the series repeat rule.
- For "all" and "following", the input is read as what the user saw on that occurrence. `vietcal_core::edit::series_edit` applies only the changed fields to the series; date and time move by the difference between what was shown and what was saved. The local store (device, Google, Microsoft, CalDAV calendars) and the V-Eco client both use it, so the API contract does not change.
- When "all" moves a series, exceptions follow their occurrence number, so deleted occurrences stay deleted.
- Undo restores the stored revision (and removes the series split off by "following"). The V-Eco server has no restore, so undo is offered there only where it can be exact.
- Form date and time are civil values in the selected zone (`time::wall`, the same gap and fold rule as recurrence expansion). An untouched `when` is kept as it was.
