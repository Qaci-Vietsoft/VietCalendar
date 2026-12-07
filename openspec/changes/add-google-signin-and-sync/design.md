# Design: Google Sign-In and two-way Google Calendar sync

## Key Decisions

1. **Separated OAuth scopes (Sign-In vs. Calendar Sync):**
   - Sign-in requests only `openid email profile` so basic sign-in works cleanly and does not trigger sensitive-scope refresh-token expiry.
   - Calendar sync uses incremental authorization (`https://www.googleapis.com/auth/calendar.events`, `access_type=offline`, `prompt=consent`) only when the user opts in from Settings.
   - Tokens are encrypted at rest in Postgres with AES-256-GCM keyed by `OAUTH_TOKEN_KEY` (32-byte env secret).

2. **Free Test MVP constraints (Google OAuth Testing Mode, no custom domain):**
   - Runs under Google Cloud OAuth Consent Screen in **Testing** mode (free, no verification, ≤100 test users, stable HTTPS redirect URI on Tailscale Funnel `https://<host>.ts.net/api/v1/auth/google/callback`).
   - Because Google Calendar Push Channels (`events.watch`) require Google Search Console domain verification, Test MVP uses **incremental `syncToken` polling** every 2–5 minutes (plus on-demand `POST /integrations/google/sync`), which is fast, quota-friendly and needs no custom domain.
   - Because Testing mode expires sensitive-scope refresh tokens after **7 days**, any `invalid_grant` response transitions the connection to `status = 'needs_reauth'`, preserves `google_calendar_link` and `google_event_mapping`, and prompts a one-click reconnect in Settings.

3. **Two-way conflict handling & loop prevention:**
   - Track `(vietcalendar_event_id, google_event_id, google_etag, last_synced_updated_at)` in `google_event_mapping`.
   - Local writes to a linked calendar push changes asynchronously via an outbox queue; inbound Google deltas with matching `etag` or unchanged content are skipped to prevent ping-pong loops.
   - Conflict policy: last-write-wins based on `updated` timestamp, logging any conflict for observability.
   - Lunar-recurring VietCalendar events keep their VietCalendar `X-VIETCALENDAR-LUNAR` metadata locally and sync expanded or RRULE representations safely without corrupting the local lunar rule.
