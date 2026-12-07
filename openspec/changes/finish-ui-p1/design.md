# Design: Remaining P1 UI/UX gaps and S16 typing hardening

## Key Decisions

1. **Full-history search without unbounded expansion:**
   - When `search` is supplied without `from`/`to`, query matching event rows (`title`, `location`, `description` via unaccented match) across `details`-accessible calendars with `LIMIT 50` and cursor pagination, returning the next/nearest occurrence date (or series start) so recurring events never trigger multi-century expansion.
   - Existing ranged `/occurrences?from=...&to=...&search=...` behavior remains unchanged for backwards compatibility.

2. **`meetingUrl` & `sendInvites` contract:**
   - Validate `meetingUrl` as `https://` or `http://` (rejecting `javascript:` or `data:` schemes) with `maxLength: 2048`.
   - Default `sendInvites` to `true` when omitted (backwards-compatible with existing clients); when explicitly `false`, persist event and guest list without enqueueing invitation/update mail.

3. **S16 typed request DTOs:**
   - Introduce `serde::Deserialize` structs with explicit field types and validation for auth, calendar, event, availability and schedule handlers, removing silent coercion (`int`/`text`/`flag` turning wrong types into `0`/`""`/`false`).
