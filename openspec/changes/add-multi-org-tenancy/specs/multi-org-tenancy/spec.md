## ADDED Requirements

### Requirement: Personal workspace on self-registration

Every self-registered account SHALL be provisioned with its own isolated personal organization (`is_personal = true`) and a primary calendar with `org_default = 'none'`, and no other user SHALL be able to join a personal organization.

#### Scenario: Two strangers register independently

- **WHEN** User A and User B each register via `/auth/register`
- **THEN** each receives a distinct personal organization, and neither can see the other in `/directory/people`, `/resources`, `/calendars` or `/availability`.

### Requirement: Team organization lifecycle and membership

Authenticated users SHALL be able to create team organizations via `POST /orgs`, switch their active organization via `POST /me/active-org`, and (as `owner` or `admin`) manage members and roles via `/orgs/{id}/members` and `/orgs/{id}/members/{userId}`, while the system SHALL prevent removing or demoting the last `owner` of a team organization.

#### Scenario: Create and switch organizations

- **WHEN** a user creates a team organization via `POST /orgs` and switches to it via `POST /me/active-org`
- **THEN** `/me` reflects the new `activeOrgId` and subsequent calendar, directory and resource requests operate in that organization.

#### Scenario: Protect the last organization owner

- **WHEN** the sole `owner` of a team organization attempts to leave or demote themselves
- **THEN** the API rejects the request with `422` until another `owner` is assigned or the organization is deleted.

### Requirement: Organization invitations

Organization `owner` and `admin` members SHALL be able to issue expiring, single-use or revocable invitations via `POST /orgs/{id}/invites` (optionally bound to a target email), and an authenticated user SHALL be able to join via `POST /orgs/invites/{token}/accept` (or web route `/orgs/join/{token}`).

#### Scenario: Accept a valid team invitation

- **WHEN** an invited user opens web route `/orgs/join/{token}` while signed in with a matching email and accepts the invitation
- **THEN** the user becomes a member of the target organization and can switch into it.

#### Scenario: Reject expired or mismatched invitation

- **WHEN** a user submits an expired, revoked or email-mismatched token to `POST /orgs/invites/{token}/accept`
- **THEN** the API rejects the request with `403` or `404` without adding membership.
