# Change: Add multi-org tenancy and personal workspace isolation

## Why

Today every self-registered account is placed into a single shared `demo` organization with `org_default = 'busy'` and a shared `/directory/people` directory. Exposing the app to the internet in this state leaks strangers' names, email addresses and free/busy intervals to each other. At the same time, the owner decided on 07/12/2026 to keep multi-org workspaces, rooms and colleague directories in MVP-1 rather than dropping them.

## What Changes

- Give every newly self-registered user an isolated personal organization (`is_personal = true`, `org_default = 'none'`) so strangers never share a directory, room list or default free/busy visibility.
- Introduce multi-org membership (`org_membership` with `owner`, `admin`, `member` roles) so a user can belong to their personal space plus zero or more team organizations and switch active organization context.
- Add organization creation, email/link member invitations, membership management (role change, remove, leave) and optional domain-verification auto-join (feature-flagged for production custom domains).
- Scope `/directory/*`, `/resources`, `/availability`, `/suggestions`, `Tìm người` overlays, `day_adjustment` org overrides and `calendar.org_default` strictly to the active organization.
- Ensure calendars, events and ACL grants cannot leak across organization boundaries.

## Capabilities

- **Added:** `multi-org-tenancy`
- **Modified:** `auth-sessions`, `contacts-directory`, `calendar-sharing`, `resources-rooms`, `availability`

## Impact

- `apps/api-rs`: new migration for `org_membership`, `org_invite`, `organization.is_personal`, `organization.verified_domain`, active org context in session/headers, org-scoped SQL queries in `routes.rs`, `availability.rs`, `events.rs`, `schedules.rs`.
- `docs/api-contract.yaml` and `packages/shared`: new `/orgs`, `/orgs/{id}/invites`, `/orgs/{id}/members`, `/orgs/invites/{token}/accept` endpoints and `activeOrgId` on `/me`.
- `apps/web`: workspace switcher in sidebar/header, organization settings & invite acceptance UI, org-scoped directory/rooms/`Tìm người`.
