## Decisions

- Keep guest names and addresses in the existing event input and cache provider reply data alongside the event in SQLite. An additive setting resets the Google and Microsoft read cursors once so existing accounts pick up attendees on the next refresh.
- Keep the previous event snapshot in each new queued cloud edit. Derive an attendee delta from the saved edit and merge it into the provider list. Ordinary patches leave the attendee property out. An ETag and a read of current provider state prevent resending a meeting update whose response was lost. Creates retain the existing Google event ID and Graph transaction ID.
- Reuse the existing reply controls. Google patches only the calendar owner's attendee entry. Outlook uses the corresponding meeting action. Recurring replies resolve the provider occurrence first.
- Keep the adapters' current recurrence boundaries. Google can send an exclusion date for a single cancelled occurrence. Google single-occurrence edits and Graph single-occurrence edits and cancellations use recurrence exceptions the current write adapters cannot send. Reject unsupported meeting changes before creating any outbound operation.
- Google accepts email reminders in its existing reminder payload. Other calendars retain saved reminder data while the editor offers the in-app channel for new reminders.
