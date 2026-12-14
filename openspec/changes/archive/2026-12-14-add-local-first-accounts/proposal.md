# Open the calendar before sign-in

## Why
A fresh desktop installation currently asks for credentials before showing a calendar. A personal planner should work on a disconnected computer, while a team can attach its existing F-Eco service when needed.

## What Changes
Make a device calendar the default workspace with a simple Google-Calendar-style sidebar: **Lịch của tôi** (device and added calendars) and **Lịch người khác** (colleagues and people who shared with the user), each row a colour dot and a checkbox that filters the grid. One + button adds a calendar (Google, Apple iCloud, Outlook, Khác) in one step (browser sign-in for Google and Microsoft); per-calendar actions live in a small hover menu. Optional F-Eco sign-in is one unobtrusive entry. Linked Google, Microsoft and Apple calendars sync both ways (edits made in VietCalendar are written back; conflicts are last-writer-wins on the provider's version tag, never dropping the user's edit); .ics links are read-only. Calendars are grouped under one collapsible header per account with a calendar checklist, and the event dialog picks the target calendar from a dropdown grouped by account. Remove the account-management and sync-dashboard screens. Preserve launcher handover and scope server collaboration to its authenticated account.

## Impact
VS-FEAT-01, VietCalendar tab, rows 7 (reminders), 9 (lunar), 11 (imports), 14 (invitations) and 22 (desktop). WBS 7.2 Home, 7.3 Lunar, 7.4 Invitations, 7.5 Integration. These are related existing rows; the owner should assign a dedicated accounts row if required.

Affected capabilities: egui-desktop-client and desktop-accounts. The proposed shared Rust boundary is in design.md. HTTP compatibility is documented in docs/api-contract.yaml.

## Out of scope
provider invitation delivery, cross-account event moves, hosted synchronization, mobile clients, and changes to F-Eco itself. Creating the Google and Microsoft app registrations is an owner action.
