## Why

F-Eco authenticates a person but supplies no company roster. In v0.1.2, VietCalendar will let that person create or join WORKSPACE_NAME and use its directory, rooms and shared calendars. WORKSPACE_NAME is a replaceable product label. Existing organization IDs remain the stable resource identifiers.

## What Changes

- Give every server identity a personal space and allow membership in several company workspaces.
- Add email invitations, membership administration and a space selector at the bottom of the desktop sidebar.
- Scope the server directory and scheduling contracts introduced in PR #33 to the selected workspace.

## Impact

Affected components are apps/api-rs, vietcal-client, vietcal-store and apps/desktop. This change specifies future implementation. The four [desktop mockups](../../../docs/mockups/workspace/) show the intended interactions.
