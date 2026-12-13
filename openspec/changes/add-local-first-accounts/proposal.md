# Open the calendar before sign-in

## Why
A fresh desktop installation currently asks for credentials before showing a calendar. A personal planner should work on a disconnected computer, while a team can attach its existing F-Eco service when needed.

## What Changes
Make a device calendar the default workspace. Add account groups, optional F-Eco SSO, read-only Google Calendar, iCloud, published Outlook calendars and generic feed/CalDAV sources. Preserve launcher handover and scope server collaboration to its authenticated account.

## Impact
VS-FEAT-01, VietCalendar tab, rows 7 (reminders), 9 (lunar), 11 (imports), 14 (invitations) and 22 (desktop). WBS 7.2 Home, 7.3 Lunar, 7.4 Invitations, 7.5 Integration. These are related existing rows; the owner should assign a dedicated accounts row if required.

Affected capabilities: egui-desktop-client and desktop-accounts. The proposed shared Rust boundary is in design.md. HTTP compatibility is documented in docs/api-contract.yaml.

## Out of scope
Microsoft Graph/Azure registration, provider invitation delivery, cross-account event moves, hosted synchronization, mobile clients, and changes to F-Eco itself. Google OAuth and external two-way synchronization are deferred to Beta.
