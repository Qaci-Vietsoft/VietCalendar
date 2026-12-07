# Design: Account lifecycle and Decree 13/2023 compliance

## Key Decisions

1. **Unified hashed token table (`auth_token`):**
   - Store 256-bit CSPRNG tokens as SHA-256 digests in `auth_token(token_hash PRIMARY KEY, user_id, kind CHECK (kind IN ('verify_email', 'reset_password')), expires_at, used_at)`.
   - `verify_email` expires in 24 hours; `reset_password` expires in 30 minutes and is single-use.
   - `POST /auth/forgot-password` always returns `200 OK` with a generic Vietnamese message regardless of whether the email exists, preventing account enumeration.

2. **Soft-gated email verification:**
   - Users can sign in and explore their own personal calendar immediately after registration, with a clear banner prompting verification.
   - Until `email_verified_at IS NOT NULL`, the API rejects actions that email external recipients or create shared resources (`403`, `Email verification required`): inviting external guests, creating/publishing booking schedules, and creating/inviting into team organizations.

3. **Safe account deletion with multi-org awareness:**
   - `DELETE /me` requires current password verification (or recent OAuth re-auth for Google-only accounts).
   - If the user is the sole `owner` of a non-personal team organization that still has other members, return `422` instructing them to transfer ownership or remove members first.
   - Otherwise, inside a transaction: enqueue `CANCEL` emails for active organized events and confirmed bookings, delete the user's personal org, sessions, contacts, tasks and user row.

4. **Decree 13/2023 consent & data export:**
   - Registration requires `consentAccepted: true` and `consentVersion` matching the current policy version; UI renders an unchecked checkbox linking to `/privacy` and `/terms`.
   - `GET /me/export` streams a JSON or ZIP archive containing all user-owned calendars (as `.ics` strings), contacts, tasks, settings and consent metadata.
