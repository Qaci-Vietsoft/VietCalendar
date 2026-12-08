# VietCalendar UI v2: design spec (for owner approval)

Mockups: [`ui-v2/index.html`](ui-v2/index.html). Open the file in a browser; each page is self-contained, uses fake data and is static. No app code has changed. Implementation starts only after the owner approves.

Owner feedback this answers: the UI still looks cluttered compared with the calendar the owner uses daily; there is no "search for people"; there is no manual.

## 1. Clutter audit of the current UI

Taken from fresh screenshots of `main` (a76ee97) at 1440×900 and 390×844.

### Desktop

| # | Element today | Why it is noisy | Fix in v2 |
| --- | --- | --- | --- |
| 1 | Warm beige page background, off-white grid | Two tinted surfaces plus content colours | One flat white surface (dark: near-black) |
| 2 | Grid inside a rounded, bordered, shadowed card | A frame around the thing that is the page | Grid runs to the window edges; only hairlines |
| 3 | Weekend/today column tint; grey adjacent-month cells | Large coloured areas compete with events | No tints. Today = filled circle on the number. Adjacent days = grey number |
| 4 | Segmented tabs (Ngày, Tuần, Tháng, Năm, Lịch biểu) | Five permanent labels in the header | One dropdown showing the current view |
| 5 | Lunar number under every date: week header, month cells, mini month | Doubles the numbers on screen | Only on mùng 1 and rằm; others on hover (section 3) |
| 6 | Gold lunar line under the header title | Two-line title in a third colour | Remove; title is one line, "Tháng 12, 2026" |
| 7 | Large "today" card in the sidebar | Repeats the highlighted date and pushes calendars down | Remove; lunar date is on the day header and tooltip |
| 8 | Rooms listed with capacity, floor and equipment lines, plus "Lọc phòng" | Six lines of metadata that are rarely used | Collapsed under "Lịch khác"; details in the room picker |
| 9 | Link list at the sidebar bottom (Tìm giờ chung, Danh bạ, Lịch hẹn, Nhập/xuất .ics …) | A second menu, cut off by the fold | Moved (table below); "Lịch hẹn" becomes one section row with + |
| 10 | "⋯" always visible on calendar rows | One extra glyph per row | Show on hover or focus |
| 11 | Bold 700 day numbers, bold titles and group labels | Everything shouts | 400 for numbers and text, 500 for labels and chip titles |
| 12 | Pale chips with a coloured left bar | Two colours and an edge per event; low contrast between calendars | Solid fill, white text, 4px radius, title first |
| 13 | Header icons drawn with mixed text glyphs and emoji (⌕ ✓ 🔔 ⚙) | Different weights and colours | One outline icon set, 20px, grey |
| 14 | Red for weekends as well as today and now-line | Red loses its meaning | Weekends use normal ink; red only for the now-line and unread dot |
| 15 | Jade, vermilion and gold all used as UI colours | No single accent | One accent (jade) |

### Phone (390)

| # | Element today | Why it is noisy | Fix in v2 |
| --- | --- | --- | --- |
| 16 | Header row, then a second row of five tabs | About 90px before the calendar starts | One 56px header; views live in the drawer |
| 17 | Bottom bar with four labelled items **and** a floating + | Two layers of navigation | Remove the bar. Search in header; tasks and notices in drawer/avatar; keep the + |
| 18 | Lunar number in all 42 month cells and the week header | Unreadable density | Same rule as desktop |
| 19 | Visible resize handle bars on narrow chips | Reads as broken text | Hide until long-press |
| 20 | "Hôm nay" pill button | Takes a third of the header | Calendar icon showing today's date |
| 21 | Drawer repeats the today card and room metadata | Long scroll to reach calendars | Drawer: views, Tìm người, calendars |

### Where moved features go

| Feature | New home |
| --- | --- |
| Tìm giờ chung | "Tạo" menu and the event editor |
| Danh bạ, Nhập/xuất .ics | ⚙ menu |
| Phím tắt | ? menu |
| Việc cần làm | "Tạo" menu; its row under "Lịch của tôi" opens the panel; key `V` |
| Thông báo | Bell stays in the header (phone: avatar menu with a dot) |
| Phòng và thiết bị | Collapsed group under "Lịch khác" and the editor's room picker |
| Lịch hẹn | Sidebar section with + |
| Offline and install notices | Unchanged behaviour, restyled |

## 2. Design rules (tokens)

### Colour

| Token | Light | Dark |
| --- | --- | --- |
| `--surface` | `#ffffff` | `#121314` |
| `--ink` | `#1f2124` | `#e6e7e9` |
| `--muted` | `#5f6368` | `#a5a9ae` |
| `--faint` (small secondary text) | `#6f747a` | `#8b9096` |
| `--line` | `#e2e4e7` | `#2f3235` |
| `--field` / hover | `#f1f3f4` | `#222426` |
| `--accent` (the only UI accent) | `#0f6e5c` | `#6cc9b0` |
| `--accent-soft` | `#e0f0ec` | `#173b33` |
| `--now` | `#c5372c` | `#ff8a7e` |

Event colours (content, not chrome); white text on each is at least 4.5:1.

| Use | Light | Dark |
| --- | --- | --- |
| Jade | `#0f6e5c` | `#277c68` |
| Indigo | `#4b55b8` | `#6069c4` |
| Terracotta | `#a8501f` | `#a95a2c` |
| Plum | `#8e3f8c` | `#9f559d` |
| Ocean | `#1d6a96` | `#2e7299` |
| Olive | `#5d6b1c` | `#6e7d2a` |

Existing user-chosen calendar colours are kept. If white text on one is below 4.5:1, use dark text.

### Size and type

| Token | Value |
| --- | --- |
| Header height | 64px (phone 56px) |
| Sidebar width | 256px, collapsible with ☰ |
| Hour gutter | 56px (phone 36px) |
| Hour row | 48px |
| Day header | 84px (phone 68px) |
| Grid line | 1px `--line`; no half-hour lines, no outer border or shadow |
| Spacing step | 4px |
| Font | `system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif` (replaces Be Vietnam Pro; keep it if the owner prefers) |
| Body | 14/20, 400 |
| Header title | 22px, 400 |
| Day number | 24px, 400 |
| Weekday, hour labels | 11px/500 and 10px/400 |
| Chip | 12/15; title 500, time 11px 400 |
| Weights allowed | 400, 500, 600 (600 only for avatars and today) |
| Radius | chip 4px; field 6px; popover 10px; buttons pill; Create 14px |
| Shadow | Only on Create, popovers, menus and the phone + |
| Icons | Outline, 20px, 1.7px stroke, own drawings. Header: ☰, ‹ ›, search, bell, ?, ⚙ |

### Components

- **Chip.** Solid calendar colour, title first; time on line 2, or inline when the block is under 36px. 1px surface-coloured border separates overlaps. Month view: all-day = solid bar; timed = dot, time, title. Overflow: "+N mục khác".
- **Busy chip.** 12% tint, 1px border in the person's colour, text "Bận". Never looks like a detailed event.
- **View switcher.** Pill "Tuần ▾" with Ngày, Tuần, Tháng, Năm, Lịch biểu and their keys. Last choice remembered (already stored).
- **Popover.** 400px, anchored, icons top right, RSVP in the footer. Phone: bottom sheet.
- **Quick create.** Title focused, type tabs, time, guests, place, calendar; Enter saves; "Thêm tùy chọn" opens the editor. Task and appointment tabs switch to those forms.
- **Phone.** Default view is Lịch biểu (today the last used view is restored; keep that after first use). Week shows seven narrow columns with titles only.

### Lunar calendar: options for the owner

| Option | Grid and mini month | Elsewhere |
| --- | --- | --- |
| **A (recommended, drawn)** | "1/11" or "15/11" in small grey only on mùng 1 and rằm; dotted underline in mini month | Full lunar date ("... âm lịch") on hover, day view header and event popover |
| B | Small grey lunar day on every date in month view only; week and mini month as in A | Same as A |
| C | Nothing | Hover and popover only |

Setting in ⚙ → "Lịch âm": *Mùng 1 và rằm* (default) / *Mọi ngày* (today's behaviour) / *Ẩn*. Lunar recurring events and holidays are unaffected. Holidays show as an olive all-day bar, toggled by "Ngày lễ Việt Nam" under "Lịch khác" (a client-side filter).

## 3. Tìm người (search for people)

Mockups: [`people-search.html`](ui-v2/people-search.html), [`people.html`](ui-v2/people.html), phone drawer in [`phone.html`](ui-v2/phone.html).

### Flow

1. The field sits under the mini month. Typing (debounced about 200ms) lists name, email and department; ↑↓ and Enter choose.
2. The person is added as a row below the field with the next free colour, a checkbox (show/hide), an access label ("chi tiết" or "chỉ bận") and ×.
3. Their calendar overlays the current day or week in side-by-side columns. Shared details show as solid chips; the rest shows as "Bận".
4. Overlay blocks are read-only. Clicking a detailed chip opens the popover; a busy block says only whose time it is.
5. Selection is remembered per device. Month view draws their detailed events only, no busy blocks (proposal, to keep it readable).
6. No access at all: the row stays, marked "Không xem được lịch".
7. Dragging an empty slot while people are shown offers to add them as guests.

Limit to 5 people at once, so columns stay readable.

### API: what exists

| Need | Call | Status |
| --- | --- | --- |
| Search | `GET /directory/people?search=` (name, email, department; same organisation) | Exists. Returns everything that matches, no paging |
| Which calendars I may read | `GET /calendars`, filtered by `ownerId = person.id`, excluding room calendars (`GET /resources` → `calendarId`) | Exists. `effectiveRole` is `busy`, `details`, `edit` or `manage` |
| Event titles | `GET /occurrences?calendarIds=…` for calendars with `details` or higher | Exists. `busy` calendars return merged "Bận" blocks |
| Busy time | `POST /availability` | Exists. Covers all calendars the person owns plus accepted invitations |

Checked on a running stack: a person's primary calendar is created with organisation default `busy`, so colleagues appear with "Bận" without any sharing step.

Client rules:

- `POST /availability` currently demands the same body as `/suggestions`: send `userIds`, `resourceIds: []`, `durationMinutes` and `range` (at most 366 days).
- Call it once per person: one person without access fails the whole request (404/403).
- Subtract detailed event times from the busy intervals so nothing is drawn twice.
- Busy time includes the person's unshared calendars as anonymous blocks. This is existing behaviour; the manual should say so.

### Backend work

None required for the flow above. Optional, later:

- Expose which calendar is primary (`GET /calendars` strips it) for exact "primary only" display.
- Relax the `/availability` input and return per-person errors instead of failing the request.
- Store the selected people on the server so they follow the user across devices.
- Paging for large directories; "request access"; profile photos.

## 4. Help and manual

Mockups: [`help.html`](ui-v2/help.html), [`tour.html`](ui-v2/tour.html), [`manual.html`](ui-v2/manual.html).

**? menu:** Hướng dẫn sử dụng · Phím tắt (`?`, the existing dialog) · Có gì mới · Xem lại giới thiệu. On the phone these sit at the bottom of the drawer.

**First-run tour,** four steps, skippable, shown once (flag stored per user on the device):

1. Tạo: the Create button.
2. Kéo trên lưới: drag, type, Enter.
3. Tìm người: overlay a colleague.
4. Chế độ xem và trợ giúp: the view dropdown and ?.

On the phone step 2 becomes "tap + to create" and anchors move into the drawer.

**Manual page:** an in-app page (like the contacts page, no new router), Vietnamese, works offline, searchable by heading and text.

- Left list: *Cơ bản* (Bắt đầu; Tạo và sửa sự kiện; Mời khách và trả lời), *Làm việc nhóm* (Tìm người; Chia sẻ lịch; Lịch hẹn; Phòng và thiết bị), *Riêng cho Việt Nam* (Lịch âm và ngày lễ), *Khác* (Việc cần làm; Nhập, xuất .ics; Phím tắt; Câu hỏi thường gặp).
- Each article: one-line purpose, numbered steps, a small table where behaviour depends on permission, one tip, link to the next article.
- **Có gì mới:** dated entries, newest first, three bullets at most; a dot on ? until opened.

## 5. Implementation notes and open questions

- Mostly `styles/app.css`, `CalendarApp.tsx` header, `Sidebar.tsx`, the views and `i18n/vi.ts`. New: people overlay, tour, manual page.
- E2E tests select view **tabs** by role; they must change with the dropdown. Screenshots need regenerating.
- A three-way lunar setting needs a settings contract change if it should sync; otherwise store it per device.
- The mockups do not draw: day, year and agenda on desktop, the full editor, settings, dialogs, public booking pages. They follow the same tokens.

Questions for the owner:

1. Lunar option A, B or C?
2. System font (drawn) or keep Be Vietnam Pro?
3. Jade as the single accent?
4. Remove the phone bottom bar?
