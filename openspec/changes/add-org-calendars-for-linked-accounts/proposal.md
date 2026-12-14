## Why

VietCalendar v0.1.1 can sync linked work calendars. With v0.1.2, people search should also work with the directories of those linked work accounts.

## What Changes

- Use one sidebar search field for Google Workspace and Microsoft 365. Explain the work-account requirement for personal Gmail and Outlook.com accounts.
- Distinguish shared calendar details from availability and let users start a meeting draft from a search result.
- Present V-Eco sign-in for sync and invitations, with server and password fields under advanced options.
- Disable the server directory and room picker in the desktop for v0.1.2. A shared VietSoft workspace spanning VietMail and V-Eco is future work owned outside VietCalendar.

## Capabilities

### Modified Capabilities

- `desktop-accounts` gains organization discovery, calendar overlays, incremental consent and a work-account acceptance path.

## Impact

Changes span device persistence and provider adapters, the desktop sidebar and event editor, and the server sign-in entry. Existing server code and data are retained.
