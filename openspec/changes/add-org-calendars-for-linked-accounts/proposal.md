## Why

In v0.1.1 a linked work account can sync its calendar list, but the desktop sends colleague searches only to its authenticated VietCalendar server. The release owner also needs an organization with predictable shared events to exercise the workflow.

The source labelled **Tổ chức VietCalendar** consists of accounts assigned to the same organization on that server. F-Eco SSO authenticates users. Its Developer Portal organization is a developer/publisher profile with legal and tax information and supplies no employee directory. A future V-Eco directory could replace the server directory adapter if it supplies verified memberships and a scoped search API.

## What Changes

Use a single sidebar people search field and extend grouped results to linked work accounts, distinguish shared details from availability, expose meeting and sharing actions, and provide a release-accessible Render demo organization.

## Capabilities

### Modified Capabilities

- `desktop-accounts` gains organization discovery, calendar overlays, incremental consent and an owner acceptance path.

## Impact

Changes span device persistence and provider adapters, the VietCalendar server client and test deployment, and desktop sidebar and event editor. The design fixes the Store interface for independent backend and frontend work.
