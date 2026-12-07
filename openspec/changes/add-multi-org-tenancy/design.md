# Design: Multi-org tenancy and personal workspace isolation

## Key Decisions

1. **Personal organization per user (`is_personal = true`):**
   - Rather than special-casing `org_id = NULL` everywhere in SQL, every self-registered user gets a dedicated personal `organization` row (`is_personal = true`) with themselves as `owner`.
   - Their primary calendar belongs to that personal org with `org_default = 'none'`.
   - Because no other user can join a personal org, directory, resources, `Tìm người` and `org_default` queries naturally return only the user's own data without leaking strangers.

2. **Many-to-many membership (`org_membership`):**
   - Replace the single `app_user.org_id` + `app_user.admin` columns with `org_membership(org_id, user_id, role CHECK (role IN ('owner', 'admin', 'member')), department_id, created_at)` and `session.active_org_id` (defaulting to the user's personal org).
   - Keep `calendar.org_id` explicitly on `calendar` (not only inferred from `owner_id`) so a user's personal calendars stay separated from team calendars when switching orgs.
   - `resource`, `department`, `org_group` and `calendar_grant` group lookups all join against `active_org_id`.

3. **Joining organizations: invites first, domain verification gated:**
   - Primary MVP-1 flow: an org `owner` or `admin` creates an invitation (`POST /orgs/{id}/invites`) with an optional target email, role (`member`/`admin`) and 7-day expiry, sending a bearer invite link (`web route /orgs/join/{token}`) hashed as SHA-256 in DB.
   - Domain verification (DNS TXT record + matching verified email domain) is modeled in the schema (`org_domain`) behind `ENABLE_ORG_DOMAIN_VERIFICATION` (default `false` in free Test MVP without custom org domains).

4. **Strict cross-org isolation:**
   - Every query for `/directory/*`, `/resources`, `/availability`, `/suggestions`, and `/calendars` enforces `org_id = active_org_id`.
   - `PUT /calendars/{id}/acl` only accepts principals who are members of the calendar's `org_id` (or explicit external email invites remain handled by `invitations-rsvp`, not calendar ACL).
   - `org_default` on a calendar grants access only to members of `calendar.org_id`.

## Migration & Backwards Compatibility

- Existing local `demo` seed rows (when `SEED_DEMO=1`) migrate cleanly into `org_membership` for the `demo` org with `is_personal = false`.
- Existing personal accounts (if any) are backfilled with `is_personal = true` personal orgs.
