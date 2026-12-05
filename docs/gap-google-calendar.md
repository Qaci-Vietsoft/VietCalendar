# VietCalendar vs Google Calendar: UI/UX gap study

Goal: a concrete gap list so the Architect can plan a UI/UX overhaul toward "gọn, dùng quen nhanh như Google Calendar" (compact, and quick to learn for people who already use Google Calendar).

## How this was produced

- **VietCalendar** was run locally with `docker compose up --build -d --wait` (app on :3000, Mailpit on :8025). Flows were walked with headless Chromium: login, week/month/agenda views, the event editor (opened from the "Tạo sự kiện" button and from a double-click and drag on the time grid), settings, and a 390 px mobile check. Findings are DOM/text checks plus screenshots. Items marked **(code only)** were read in source but not walked.
- **Google Calendar** was run through one clean-room `craft-anything-cli rebuild` study (1 round, no `--deep`). That run only captured the public Google sign-in wall and the public Workspace product page, which was refused by the unattended approval gate, so it did not record the calendar UI. Google-side behaviour in this document therefore comes from general product knowledge and is **not verified against a live session**. Partial live check on 2026-12-05 in a signed-in Chrome, clean-room, observation only: sidebar, top bar, week time grid and the Create and Booking pages entry points were checked (marked **Verified** below). Everything else on the Google side is marked **Not observed** and still rests on product knowledge; re-check those rows before committing to exact copy. Screenshots stay outside the repo. Nothing from Google's branding, icons, names or assets is used here.

## Summary

VietCalendar already has the right skeleton: a top bar with Today / prev / next / range title / view switcher, a mini month, a calendar list with checkboxes, a red now-line on the time grid, a working mobile bottom bar with a floating "+" button, and drag-to-create on the grid. The gaps are mostly about **friction**: every create goes through one full-height modal, the left sidebar stacks five feature buttons above the calendar list, and events are small chips with little room for their time and title.

## Gap tables

Columns: **Google Calendar behaviour** | **VietCalendar today** | **gap** | **suggested change** | **priority**.

Priority: **P0** must have for "familiar like Google Calendar", **P1** should have, **P2** nice to have.

### 1. Navigation and layout

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| [Verified] One primary "Create" button at the top of the sidebar, with a dropdown caret. Under it: mini month, a "Search for people" field, a "Booking pages" section with a + button, then collapsible "My calendars" and "Other calendars" sections. | Sidebar at 1366×860: "Tạo sự kiện" then **five full-width pill buttons** (Tìm giờ chung, Giữ giờ tập trung, Báo vắng mặt, Danh bạ, Lịch hẹn), then the mini month, and the calendar list starts below the fold. (observed) | Feature buttons take the space the calendar list needs. The list is partly hidden on a normal laptop screen. | Move the five pills into one "Tạo" menu or a collapsed "Khác" group. Keep the calendar list directly under the mini month, and make it collapsible. | P0 |
| [Verified] Top bar: Today, prev / next, range title (e.g. "Nov – Dec 2026"), search, help, settings, and a view dropdown showing the current view (Week). Date-picker behaviour of the title: Not observed. | Top bar has the same parts: Hôm nay, ‹ ›, range title, Ngày / Tuần / Tháng / Năm / Lịch biểu, search, tasks, bell, gear. (observed) | Close to the target. The range title is not clearly a date-picker (not verified). Tasks and bell icons have no text labels. | Keep the layout. Make the title open a date jump. Add tooltips on icon-only buttons. | P1 |
| [Verified] A narrow right rail with icons for Keep, Tasks, Contacts and Maps, a + and an expand chevron; the rail stays visible. Panel behaviour when opened: Not observed. | Tasks and notices open as separate panels from the top bar (code only: `TasksPanel.tsx`, `NoticesPanel.tsx`). | Works, but each panel is a separate mode, not a slide-over that keeps the calendar visible. | Keep the panels, but make them a right-side drawer that leaves the grid in view. | P2 |

### 2. Views

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| [Verified] View switcher is a dropdown showing the current view. The list of views, and whether the last choice is remembered: Not observed. | All five exist: Ngày, Tuần, Tháng, Năm, Lịch biểu. Agenda shows the range and grouped days. (observed) | Feature parity. Whether the last view is remembered was not checked. | Keep. Remember the last view per user. | P2 |
| [Not observed] Week view: event blocks show the title and start time on one line even when short; overlapping events split into columns. Week grid (GMT label, hour rows, now-line) is [Verified]; no events were in the captured area. | Week view works with overlap columns. In a narrow column the chip text is cut off ("Họp giao ban 08:30–0…" at 1366 px, Sunday column). (observed) | Chips do not show enough text to read at a glance. | Put the title first and the time on the second line for chips over 30 min. Give the time a fixed minimum width. Show the full detail on hover or click. | P0 |
| Month view: day cell shows a short list of events with "+N more" that opens the day. | Month view shows day cells with dots and lunar dates; on mobile it lists events below the grid for the selected day. (observed) | Desktop month cells were not checked for "+N more" behaviour. | Verify the overflow. Make "+N more" open the day view, not a modal. | P1 |
| Four-day and custom-length views. | Not present. | Missing, but not common. | Optional. | P2 |
| Week starts on the locale's first day; the weekend is shaded. | Week starts Monday (VN convention, fine). Weekend days are marked. | No gap for Vietnamese users. | Keep. | — |

### 3. Quick create

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| [Not observed] Click or drag an empty slot. A small quick-create popover opens with the title focused and the time filled in. Enter saves. "More options" opens the full editor. | Double-click or drag on the grid opens the **full "Tạo sự kiện" modal** (observed). Title is focused, and start and end are prefilled. There is no small popover. | Every quick create costs a full modal (about 15 fields) and a close. This is the biggest speed gap for people used to Google Calendar. | Add a quick-create popover with title, time and calendar. Enter saves. "Thêm chi tiết" opens the full editor with the same values carried over. | P0 |
| [Verified] Create is one primary button with a dropdown caret. The dropdown's items (Event, Task, Appointment schedule, Out of office, Focus time): [Not observed]. | Two entry points open the same full modal: the sidebar "Tạo sự kiện" and the mobile "+" button (observed). Tasks, booking and OOO have their own sidebar buttons. | One place to create every kind of item is missing. | Replace the sidebar pills with one "+ Tạo" split button: Sự kiện, Việc cần làm, Lịch hẹn, Báo vắng mặt, Giữ giờ tập trung. | P0 |
| Natural-language input ("Họp 3pm thứ Ba với Linh"). | Not present. | Google's quick-add parses dates. | Not required for P0. Consider a quick-add field later, but Vietnamese date parsing needs its own work. | P2 |

### 4. Event view and editor

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| [Not observed] Clicking an event opens a small popover with title, time, place, guests and the actions Edit / Delete / RSVP. | Clicking an event opens a modal ("event.view", code only). Not walked in this study. | Heavier than a popover, and it hides the grid. | Replace with a popover anchored to the chip. Put Edit, Delete, RSVP and Copy in its footer. | P0 |
| [Not observed] Full editor is a page or wide dialog: title first, all-day toggle, date and time, guests, Meet link, location, description, reminders, calendar, colour, visibility. Fields are grouped and collapse when empty. | Editor is a modal about 800 px tall. Order: title, all-day, start and end date and time, guests, "Tìm giờ chung" and rooms buttons, calendar, timezone, repeat, reminders, location, then description. Tall and needs scrolling. (observed, `2-editor` screenshot) | Field order is sensible, but everything is always open and there is no sticky footer with Save. Colour and visibility were below the fold and not checked. | Group fields into three sections: when / who / details. Collapse empty optional rows. Keep Save and Cancel in a sticky footer. Show a dirty-state hint before closing. | P0 |
| Title field is large and focused; Enter moves to the next field; Esc cancels. | Title field is focused on open (observed). Enter and Esc behaviour not checked. | Unknown. | Verify Enter and Esc. Make Ctrl/Cmd+Enter save. | P1 |
| Save with guests: a prompt asks whether to send invitations or not. | Save with guests sends invites through the invite flow (code only: `EventEditor.tsx`, `Reply.tsx`). | The prompt wording and default were not walked. | Show a clear "Gửi lời mời" toggle in the footer, not a separate step. | P1 |
| Undo after delete or move (toast with "Hoàn tác"). | Not verified. Scope dialog for recurring events exists (`ScopeDialog.tsx`). | Unknown whether undo exists. | Add an undo toast for delete, move and resize. | P0 |

### 5. Invites, RSVP and proposals

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| Invitee sees Yes / No / Maybe directly on the event and in the notifications. Can propose a new time. Organiser sees guest responses on the event. | RSVP and propose-time flows exist (`Reply.tsx`, `InvitePage.tsx`, `invites.test.tsx`). Not walked in this study (code only). | Whether RSVP is one click from the popover or the bell is unknown. | Put Yes / No / Maybe in the event popover and in the bell item. Keep "Đề xuất giờ khác" one click away. | P0 |
| Guest list shows status per person. | Guest picker exists (`GuestPicker.tsx`). Status display not walked. | Unknown. | Show a small status icon per guest in the event view. | P1 |

### 6. Scheduling (find a time)

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| "Find a time" shows a grid with one row per guest and their free or busy blocks, with a suggested slot list. | "Tìm giờ chung" button in the editor and a sidebar pill with the same name (observed). The screen itself is code only (`Scheduler.tsx`, `SlotPicker.tsx`). | Same name in two places. The grid depth was not walked. | Keep one entry point (in the editor and in the "+ Tạo" menu). Verify the per-guest rows and make the best slot one click. | P1 |
| Working hours shown on the grid and used for suggestions. | Working hours editor in settings (observed: Thứ Hai to Chủ Nhật, 08:00–17:00). Suggestions use it (code only). | Parity is close. | Keep. Show working hours as a shaded band on the grid. | P2 |

### 7. Rooms and resources

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| Rooms are added as guests with a "room" icon and show free or busy in the editor. | "Đặt phòng, thiết bị" button in the editor and a rooms list with filter in the sidebar (observed: "Phòng Sen", "Máy chiếu"). | The button is a second modal, and the rooms list in the sidebar takes space. | Treat rooms as guests: add them in the same picker with a room icon and a busy marker. Move the sidebar list into settings or the picker. | P1 |

### 8. Booking pages (appointment schedules)

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| [Verified] Entry point: a "Booking pages" section in the sidebar with a + button, under the mini month. [Not observed] The schedule form and the public page: name, duration, buffer, booking window, questions; one public link; short calendar and time slots. | "Lịch hẹn" sidebar pill opens the schedules page; public `BookingPage.tsx` and `ManageBookingPage.tsx` exist (code only, `booking.e2e.ts`). | The public page was not walked, so its layout is unverified. | Walk the public page at 390 px. Keep the flow to three steps: pick day, pick slot, enter details. Move "Lịch hẹn" into the "+ Tạo" menu. | P1 |

### 9. Settings

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| [Not observed] Settings open as a page with a left section list (General, Calendars, Notifications, Event defaults, Working hours, Holidays, Booking). Each section saves on its own. | Settings is one long modal (observed): theme (Sáng / Tối / Theo hệ thống), timezone, lunar toggles, working hours, and the admin holiday-compensation list, all in one scroll. | No section navigation, and it is hard to find things. | Split into sections with a left list or tabs. Keep Vietnamese lunar and holiday settings in their own "Lịch âm & ngày lễ" section. | P1 |
| Theme follows system; dark theme for every surface. | Light / dark / system (observed). | Parity. | Keep. | — |

### 10. Mobile

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| [Not observed] Phone app has a bottom nav, a floating "+", swipe between days, and agenda as the default. | Mobile web at 390 px: hamburger, bottom nav (Lịch, Tìm kiếm, Việc cần làm, Thông báo), floating "+", month grid, and a list for the selected day. No horizontal page scroll (0 px overflow). (observed, `vc-month-mobile-390.png`) | View switcher labels overflow the right edge (Lịch biểu is clipped at 390 px). Week view on a phone was not walked. | Turn the switcher into a scrollable row with a visible edge, or show Ngày and Tuần only on phones. Check week view and swipe at 390 px. | P0 |
| Quick create on phone opens a bottom sheet. | The "+" opens the same full modal (observed on desktop; mobile sheet not checked). | Full-screen modal on a phone is heavy. | Use a bottom sheet with title and time first, then "Thêm chi tiết". | P1 |

### 11. Keyboard

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| [Not observed] Single-key shortcuts: c create, t today, n / p or j / k next and previous, d / w / m / y / a switch views, / search, Esc close, ? shortcut help. | A "Phím tắt" entry exists in the sidebar and a `Shortcuts.tsx` component exists (code only). In the check a single "c" press did not visibly open the editor, but that check was inconclusive (not verified). | No confirmed set of single-key shortcuts for create, navigate and view switch. | Add the same single-key set. Show them in the "?" help and in the tooltips. Make Enter save and Esc cancel in every dialog. | P0 |

### 12. Feel and performance

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| [Not observed] Navigation and saves feel instant (optimistic UI); the page keeps working offline. | PWA offline snapshots and sync exist (M4, `offline.ts`). Editor opened in about 0.7 s in the check, which includes the click and a wait, so this is not a measured latency. | Not measured. Feel was not compared side by side. | Measure: time from click to visible grid, from save to visible event, and from view switch to paint, on a fixed dataset. Set a budget before the overhaul. | P1 |
| [Verified] Current-time line on the time grid (red line with a dot). | Red now-line with a dot on the time grid (observed). | Parity. | Keep. | — |

### 13. Calendar list and colours

| Google Calendar behaviour | VietCalendar today | gap | suggested change | priority |
|---|---|---|---|---|
| [Verified] "My calendars" and "Other calendars" are collapsible sections; each calendar row has a checkbox. [Not observed] Colour, the "⋯" menu for share and settings, and inline colour change. | Checkboxes, "⋯" menu and group headers exist (observed: Lịch của tôi, Lịch nhóm, Được chia sẻ với tôi). Colour editing was not checked. | Calendar list is long and sits low in the sidebar. | Move the list up (see area 1). Verify colour editing from the "⋯" menu. | P1 |

## Top 10 P0 gaps

1. **Quick create popover from the grid** (click or drag). Full modal on every create is the largest speed gap.
2. **One "+ Tạo" menu** for event, task, appointment, OOO and focus time. Replace the five sidebar pills.
3. **Sidebar declutter**: the calendar list sits directly under the mini month and is visible without scrolling at 1366×860.
4. **Single-key shortcuts** for create, today, next and previous, view switch, search and help, with Enter to save and Esc to close.
5. **Event popover on click** (view, RSVP, edit, delete) instead of a modal.
6. **Readable event chips**: title first, time second, and no clipped time labels in narrow columns.
7. **Compact editor** with grouped sections, empty optional rows collapsed, and a sticky Save/Cancel footer.
8. **Undo toast** after delete, move and resize.
9. **RSVP in one click** from the popover and the bell item (Yes / No / Maybe, propose new time).
10. **Mobile view switcher** that does not clip "Lịch biểu" at 390 px, with week view checked at the same width.

## VietCalendar is already better at

- **Lunar calendar**: lunar date under each day in week and month, lunar label in the mini card ("27 tháng 10 âm lịch", "Năm Bính Ngọ"), and a lunar-recurring event type. Google Calendar has no lunar calendar.
- **Vietnamese public holidays and holiday compensation**: a holiday chip in the calendar (seen on 01/01 in the agenda and the week list) and the admin list of compensation days in settings (observed: "Nghỉ bù · Nghỉ hoán đổi (2024)"). Google Calendar does not ship Vietnamese holiday and compensation-day data by default.
- **Working-hours editor by weekday** that is used for scheduling suggestions, with the weekend set to "Nghỉ".
- **Built-in tasks, alarms and notifications** in the same app, with a bell count (observed: "1" unread).
- **Rooms and equipment** as first-class resources with capacity and location text, shown in the sidebar.
- **ICS import and export** from the sidebar and **PWA offline** snapshots (M4).
- **Zero horizontal overflow** on the 390 px month view (observed).

## Screenshots

Stored in `docs/gap-assets/` (VietCalendar only; no Google captures are included):

- `vc-week-desktop.png`: week view and sidebar at 1366×860. Shows the five feature pills and the late calendar list.
- `vc-event-editor-modal.png`: the full "Tạo sự kiện" modal opened from the grid.
- `vc-settings-modal.png`: the single long settings modal.
- `vc-month-mobile-390.png`: month view and bottom bar at 390 px.

## Not covered

- Google Calendar's live UI (the clean-room study recorded only the sign-in wall). Re-run a signed-in capture with a Google account the owner controls if exact layouts matter.
- Public booking pages were code only and not walked.
- Invite and RSVP flows were code only and not walked.
- No latency numbers were measured; see area 12.
