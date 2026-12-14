## Data and migration

WORKSPACE_NAME is the company organization already referenced by app_user.org_id. One identity can belong to multiple organizations. Reuse organization.personal from migration 008 and add nullable email_domain (trimmed lowercase DNS domain, metadata only). Require a trimmed name of 1–120 characters. A matching domain neither proves identity nor grants access.

In apps/api-rs migrate in a transaction before enabling writes. Add workspace_member(org_id, user_id, role, department_id) with foreign keys, a composite primary key and role constrained to admin/member. Keep personal ownership unique by user and organization. For a legacy personal organization retain its owner, ID and primary calendar. For each legacy non-personal organization preserve its ID, rooms, groups and grants, and seed memberships from app_user.org_id, admin and department. Require an explicitly designated existing admin if the legacy workspace has none. Give each such user a new personal organization and empty personal calendar. Drop the implicit demo default. After cutover app_user.org_id points to the personal home only. Stop authorizing via app_user.admin or that home pointer.

Add calendar.org_id and workspace_owned. Backfill existing calendars with their original organization scope and preserve original IDs, ownership, ACLs and event references. Enforce primary uniqueness per owner and space. Mark shared managed calendars explicitly. Personal events never move when switching or joining. Admin authority covers room inventory and workspace-owned calendars. Members can book rooms and use calendars subject to existing ACL, redaction and availability rules. Individual calendars retain their grants. Resolve organization defaults, groups and departments within the requested scope. Removal revokes effective workspace access immediately, including direct calendar ID access. Retain workspace events and shared assets when their creator leaves.

## HTTP and client contract

All paths below are relative to /api/v1 and require the existing authenticated session. Space {id, name, kind: personal|workspace, role: admin|member|null, emailDomain?}. Member {userId, name, email, role}. InviteReceipt {id, email, expiresAt, delivery: queued}. IDs are opaque. Each call takes the space from its path or an explicit X-VietCalendar-Space header for existing scoped routes. A headerless legacy client uses its migrated original space if still authorized, otherwise its personal space. Do not mutate a global active workspace on the user record.

| Method and path | Request and success |
|---|---|
| GET /workspaces | 200 {spaces: Space[]} including personal home |
| POST /workspaces | {name,emailDomain?} → 201 Space and creator membership atomically |
| POST /workspaces/{id}/invites | {email} → 202 InviteReceipt. One request per address, with per-address feedback on retry |
| POST /workspace-invites/preview | {credential} → 200 {workspaceName,expiresAt} for matching verified recipient |
| POST /workspace-invites/accept | {credential} → 200 Space, consumes invite and adds member atomically |
| GET /workspaces/{id}/members | 200 {members: Member[]} for a current member |
| PATCH /workspaces/{id}/members/{userId} | {role} → 200 Member, admin only |
| DELETE /workspaces/{id}/members/{userId} | 204, admin removes member or member leaves using own ID |

401 requests sign-in, 403 denies role or recipient, 404 hides inaccessible spaces, 409 reports last_admin or already_member, 410 requests a fresh invitation and 422 identifies invalid fields. Serialize roster mutations on the organization row, recheck actor and resulting admin count inside the transaction. Create and invite accept caller-generated Idempotency-Key values scoped to actor and operation. A replay returns the first success to that actor. Reaccepting cannot reinstate a removed membership.

Store exposes listSpaces(), createSpace(name,domain?), invite(spaceId,email), previewInvite(credential), acceptInvite(credential), listMembers(spaceId), setRole(spaceId,userId,role), removeMember(spaceId,userId), leaveSpace(spaceId) and selectSpace(spaceId). vietcal-client maps calls to the HTTP DTOs and typed errors above. selectSpace verifies against listSpaces, persists selection per server/user/device and loads scoped data. Key PR #33 server follows, searches and occurrence caches by server/user/space. Clear scoped views before rendering results, discard stale requests and invalidate on removal, switch or logout. A new identity starts in personal space. Existing users may resume the migrated legacy context. Offline or failed roster refresh shows retry and never implies an empty roster.

## Invitation delivery and desktop interactions

Generate an opaque random link secret and an independently generated 16-character base32 code. Store only their digests on the invitation row with workspace, normalized recipient, issuer, expiry (7 days) and consumed/revoked timestamps. Enforce one outstanding invite per workspace/address. Explicit resend supersedes old credentials. Queue mail in the same transaction, protect the outbox payload, purge secrets after delivery, retry Mailjet failures and rate-limit issuance and redemption. Exclude credentials from logs. The Vietnamese Mailjet text and HTML template includes inviter, escaped workspace name, expiry, “Tham gia không gian”, the code and instructions to ignore unexpected mail. The HTTPS join page receives the secret in a URL fragment and hands off to the app or explains code entry. Opening a link previews only. Preserve the pending join through authentication. For password accounts without verified email proof, verify the address before accepting.

Bottom entry shows sign-in when signed out. In personal space offer create, switch (including “Nhập mã mời”) and sign out. Create selects the new space on success. In a workspace show the roster to all members and invite to admins. The roster provides role and remove controls to admins and a confirmed leave action to everyone. Switch lists personal and every joined workspace with the current selection checked. Confirm removal and loss of own admin role. On success refresh the roster. Close dialogs with Escape and return focus to the opener.

## Test server mapping

Migrate the PR #33 VietCalendar Demo organization in place on the designated test server. Assign owner@vietcalendar.example as workspace admin and Minh, An and Hoa as members. Preserve Sen, the seeded Tuesday meetings and details/busy/private ACLs. An idempotent seed verifies those same IDs and assignments. Verify the owner can switch to personal space, see the create/join action and switch back to book Sen. A newly authenticated outside account must accept an invitation before finding these coworkers.
