# Open the calendar before sign-in

## Why
A fresh desktop installation currently asks for credentials before showing a calendar. A personal planner should work on a disconnected computer, while a team can attach its existing F-Eco service when needed.

## What Changes
Make a device calendar the default workspace with a simple Google-Calendar-style sidebar: **Lịch của tôi** (device and added calendars) and **Lịch người khác** (colleagues and people who shared with the user), each row a colour dot and a checkbox that filters the grid. One + button adds a calendar (Google, Apple iCloud, Outlook, Khác) in one step (browser sign-in for Google and Microsoft, read-only); per-calendar actions live in a small hover menu. Optional F-Eco sign-in is one unobtrusive entry. Add read-only Google Calendar, iCloud, published Outlook calendars and generic feed/CalDAV sources. Remove the account-management and sync-dashboard screens. Preserve launcher handover and scope server collaboration to its authenticated account.

## Impact
VS-FEAT-01, VietCalendar tab, rows 7 (reminders), 9 (lunar), 11 (imports), 14 (invitations) and 22 (desktop). WBS 7.2 Home, 7.3 Lunar, 7.4 Invitations, 7.5 Integration. These are related existing rows; the owner should assign a dedicated accounts row if required.

Affected capabilities: egui-desktop-client and desktop-accounts. The proposed shared Rust boundary is in design.md. HTTP compatibility is documented in docs/api-contract.yaml.

## Out of scope
provider invitation delivery, cross-account event moves, hosted synchronization, mobile clients, and changes to F-Eco itself. External two-way synchronization is deferred to Beta. Creating the Google and Microsoft app registrations is an owner action.
