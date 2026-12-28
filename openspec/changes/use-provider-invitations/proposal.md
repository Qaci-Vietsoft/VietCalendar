## Why

Desktop invitations, replies and email reminders need to work with linked calendars when the VietCalendar service is unavailable.

VS-FEAT-01, VietCalendar tab, rows 7 (reminders), 14 (invitations), and 22 (desktop). WBS 7.4 Invitations and 7.5 Integration.

## What Changes

- Use linked Google Calendar and Microsoft Outlook calendars for invitations and replies.
- Show provider responses in the existing event details.
- Offer new email reminders on Google Calendar.

## Capabilities

### Modified Capabilities

- `desktop-accounts`: Linked calendar invitations, responses and reminders.

## Impact

- Desktop editor, event details, and local store provider adapters.
- The desktop uses its existing OAuth scopes.
- Room booking, proposed times, invitation approval, Apple invitations and sharing are out of scope.
