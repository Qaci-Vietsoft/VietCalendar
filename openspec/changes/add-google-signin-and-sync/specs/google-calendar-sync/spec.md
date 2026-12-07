## ADDED Requirements

### Requirement: Two-way Google Calendar synchronization

Authenticated users SHALL be able to authorize Google Calendar access, select Google calendars to link via `/integrations/google/calendars`, synchronize event creates, updates and deletions in both directions via incremental `syncToken` polling and outbound sync without infinite update loops, trigger manual sync via `POST /integrations/google/sync`, and disconnect via `DELETE /integrations/google`.

#### Scenario: Sync events in both directions

- **WHEN** a user links a Google calendar, creates an event in VietCalendar and edits another event in Google Calendar
- **THEN** the VietCalendar event is pushed to Google Calendar and the Google edit is pulled into VietCalendar on the next sync cycle without duplicating events.

#### Scenario: Handle 7-day Testing-mode token expiry gracefully

- **WHEN** Google rejects a refresh token with `invalid_grant` (such as after 7 days in OAuth Testing mode)
- **THEN** the integration transitions to `needs_reauth`, preserves calendar links and event mappings, and resumes incremental sync once the user reconnects.

#### Scenario: Recover from expired syncToken

- **WHEN** Google Calendar returns `410 Gone` for a stored `syncToken`
- **THEN** the worker clears the token and performs a full reconciliation sync without duplicating mapped events.
