# VietCalendar · local demo

A family member tracks giỗ beside work meetings. An employee arranges meetings across departments. A room coordinator checks reservations. A host publishes appointment times and an external visitor books one on a phone. One seeded organization supplies the directory, resources and demo accounts. Administrators maintain the workday adjustments. Calendar owners delegate access to other members and groups. External guests use private links for their own invitations and bookings.

## Product flows and acceptance checks

| Flow | Acceptance check |
| --- | --- |
| Sign in or register with email and password. Open the seeded account on phone and desktop. | A fresh local start exposes demo credentials, populated calendars, rooms, contacts, guests and events. A new account starts with a personal calendar. Logging out removes private cached data. |
| Switch ngày, tuần, tháng, năm and lịch biểu. Create a colored calendar and hide it. | All five views agree on dates, start weeks on Monday and restore hidden calendars. Vietnamese labels, dd/mm/yyyy and Asia/Ho_Chi_Minh are defaults. The year view opens the selected day. |
| Drag a time range to create, drag to move, stretch to resize. Use the editor for touch or keyboard. | Timed, all-day and multi-day events survive reload. A foreign-zone meeting retains its intended local time across DST. All-day spans end before the exclusive end date. |
| Repeat a meeting by RRULE. Edit or cancel one occurrence, the remainder or the series. | Preview names the affected scope. Moving one occurrence preserves its identity. Changing the remainder preserves earlier exceptions. An exception moved into the displayed range appears once. |
| Read âm lịch on every day cell, including mini-months. Create monthly rằm/mùng 1 or yearly giỗ and birthdays. | Both calendars show 10/02/2024 as 01/01 lunar and 17/09/2024 as 15/08 lunar. Leap months are labeled; user chooses regular, leap or both. A missing day 30 is skipped. Optional tiết khí and auspicious day/hour labels respond independently to the two almanac display settings (day/hour together). |
| Inspect Vietnamese holiday labels. Admin records nghỉ bù or làm bù. | Tết, Giỗ Tổ (10/03 lunar) and solar holidays appear locally. The adjustment label appears alongside holidays and changes suggested workdays. Demo fixtures identify their coverage year. |
| Invite directory members or external email addresses. Guests respond yes, no or maybe with a note, or propose a time. | Mailpit shows an invitation and ICS. The organizer sees pending and answered guests, notes and proposals, and can apply a proposal in the editor. Updates and cancellations generate correlated mail. |
| Compare colleagues and ask for common openings. Block time for focus or absence. | Suggested slots fit every participant’s local work windows. Busy focus, accepted meetings and out-of-office remove slots; back-to-back intervals are permitted. Busy viewers see only intervals. |
| Filter resources by floor, capacity and equipment, inspect their calendars and reserve alongside invitees. | Concurrent conflicting writes yield one success and one conflict. Failed recurring edits preserve previous reservations. Devices follow the same booking rules as rooms. |
| Publish weekly availability, duration, buffers and daily cap. A visitor chooses a slot and supplies name and email. | No account required. Confirmation includes private reschedule/cancel link. Two competing guests cannot take the same slot. Rescheduling preserves the old slot on failure; cancellation frees capacity. |
| Add a personal contact. Search guests across contacts, departments, people and groups. | Duplicate addresses collapse to one invite. Selecting a group expands its current members. Other accounts cannot read private contacts. |
| Set an organization default on a calendar and grant busy, details, edit or manage to people/groups. | API enforces rights for reads, searches, exports and writes. Removing a grant takes effect on the next online request. Manage can administer sharing; owner retains control. |
| Search titles, locations and descriptions over the visible range. Create tasks, set reminders, complete tasks and read notifications. | Search respects ACLs and hidden calendar selection. Timed reminders appear once per configured channel in-app or Mailpit. Checked tasks persist after reload. |
| Import and export an ICS file. | Timed and date-only events, zones, RRULE and exceptions round-trip in the supported subset. Reimport of identical UIDs skips duplicates. Unsupported input shows a reason. |
| Install the PWA, change theme, use shortcuts, then disconnect. | Installed app opens cached calendar ranges with last-sync time. Offline editing is disabled. Dark/system/light choice persists. T goes to today, N opens create and arrows navigate outside text inputs. |

## Phase boundary

One local organization, one responsive web client, in-app and local email delivery. Directory membership and resource inventory are seeded. Invitation answers apply to the series. Agenda and search use a selected date range. Almanac customs are optional display information. Demo holiday adjustments are editable examples, with no annual legal-feed dependency.

## Later

AI natural-language entry and meeting summaries, Zalo/SMS reminders, VNPay/MoMo deposits, two-way Google/Outlook integration and CalDAV, Meet/Zoom/Teams links, native apps, shift scheduling and production deployment.
