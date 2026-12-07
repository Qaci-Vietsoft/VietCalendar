## 1. Database schema and migration

- [ ] 1.1 Add migration creating `org_membership`, `org_invite`, `org_domain`, `organization.is_personal`, `calendar.org_id` and `session.active_org_id`, backfilling existing demo rows safely.
- [ ] 1.2 Add database constraints preventing invites to personal orgs and ensuring every non-personal org retains at least one `owner`.

## 2. OpenAPI contract and shared types

- [ ] 2.1 Add `/orgs`, `/orgs/{id}`, `/orgs/{id}/members`, `/orgs/{id}/members/{userId}`, `/orgs/{id}/invites`, `/orgs/invites/{token}/accept` and `POST /me/active-org` to `docs/api-contract.yaml`.
- [ ] 2.2 Regenerate `packages/shared` types (`pnpm gen`) and verify `pnpm qa:openapi`.

## 3. Backend tenancy enforcement (`apps/api-rs`)

- [ ] 3.1 Update `/auth/register` to create an isolated personal organization (`is_personal = true`) and a primary calendar with `org_default = 'none'`.
- [ ] 3.2 Resolve `active_org_id` per authenticated session and enforce org membership on `POST /me/active-org`.
- [ ] 3.3 Scope `/calendars`, `/calendars/{id}/acl`, `/directory/*`, `/resources`, `/availability`, `/suggestions` and attendee trusted-directory linking to `active_org_id`.
- [ ] 3.4 Implement organization CRUD, invite creation/revocation/acceptance, member role updates and leaving an organization.
- [ ] 3.5 Add Rust integration tests proving zero data leakage between two self-registered users and between two distinct team organizations.

## 4. Web UI (`apps/web`)

- [ ] 4.1 Add an organization switcher in the sidebar/header showing the personal space and joined organizations, reloading calendars/directory/resources on switch.
- [ ] 4.2 Add organization management UI (create org, invite member by email/link, manage roles/members) and web route `/orgs/join/{token}` acceptance flow.
- [ ] 4.3 Add Playwright E2E test covering two self-registered users (verifying isolation), creating an org, inviting the second user and confirming scoped directory and room visibility.
