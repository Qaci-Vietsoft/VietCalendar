# Final PoC QA report

Tested 5 December 2026 on `main` at `1625da0`. Isolated Compose stack (`-p vcqa`, app 3041, Mailpit 8041, PostgreSQL 5441). Desktop Chromium at 1366 and 1440, phone Chromium at 390, iPhone WebKit through the e2e suite and the public booking page. No physical device, and no real PWA install.

**No P0 found. One P1.**

## Automated runs

| Check                                                       | Result                                                                            |
| ----------------------------------------------------------- | --------------------------------------------------------------------------------- |
| `pnpm build`                                                | Pass                                                                              |
| `pnpm qa:openapi`                                           | Valid, 1 warning (`info.license`, M1 B6 still open)                               |
| `pnpm qa:contract`                                          | 24/24 M1 operations; login 401 and almanac 422 still only under `default` (M1 B4) |
| `pnpm --filter @vietcalendar/web e2e` (before the new spec) | 37/37 passed, no reruns                                                           |
| `apps/api-rs/scripts/check-mail.py`                         | Pass (exit 0)                                                                     |

Not run: `pnpm lint`/`test` as a whole, Cargo tests.

## Results by area

"e2e" means covered by the existing suite; "manual" means scripted DOM/text checks in this pass.

| Area                                        | Result   | Evidence and limits                                                                                                                                   |
| ------------------------------------------- | -------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| Views, lunar labels, holidays               | Pass, F3 | Manual month/year/week/agenda on both sizes, no horizontal overflow; e2e dates and leap references. Solar terms and auspicious toggles not exercised. |
| Quick-create, event popover, compact editor | Pass     | Manual quick-create on both sizes; e2e `ux`, `m1`.                                                                                                    |
| Undo, shortcuts                             | Pass, F2 | e2e `ux`.                                                                                                                                             |
| Recurring and lunar recurring, 3 scopes     | Pass     | Manual: monthly lunar series; title edit, one-day move and delete with each scope gave the expected dates. e2e covers solar series.                   |
| Invites, RSVP, propose time, mail           | Pass     | e2e `invites` with Mailpit; mail script.                                                                                                              |
| Free/busy, scheduling assistant             | Pass     | e2e; manual dialog open.                                                                                                                              |
| Rooms and resources                         | Pass     | e2e conflict and series check. The floor/capacity/equipment filter was not exercised.                                                                 |
| Public booking (book, reschedule, cancel)   | Pass     | e2e on desktop; manual load at 390 (Chromium, WebKit). Full flow not repeated on phone.                                                               |
| Contacts and directory                      | Pass     | Manual list; e2e guest picker. Add/edit/delete and group expansion not exercised.                                                                     |
| Sharing                                     | Pass, F1 | e2e person and group grants and denial.                                                                                                               |
| Tasks                                       | Pass     | Manual add, complete, reload.                                                                                                                         |
| Notifications                               | Pass     | Manual inbox; e2e due reminder; mail script.                                                                                                          |
| Search                                      | Pass, F4 | Manual.                                                                                                                                               |
| ICS import/export                           | Pass, F5 | e2e round trip; manual export and bad file.                                                                                                           |
| PWA offline reopen                          | Pass     | e2e `offline`.                                                                                                                                        |
| Light/dark                                  | Pass     | e2e persistence; manual dark on phone.                                                                                                                |

M1 B1 (low tap) and B2 (lost second move) are fixed: their tests pass. M1 B3 and B5 were not rechecked.

## Bugs, ranked

### P1

**F1. Colleagues appear as identical "Lịch cá nhân" rows, all switched on.**

- Steps: register two accounts, then sign in as admin.
- Expected: each calendar names its owner, and a stranger's calendar is not shown until chosen. Actual: one "Lịch cá nhân" row per account, same name and colour, no owner anywhere, and their "Bận" blocks are drawn on your grid. After one e2e run there were over 40 such rows and unlabelled "Bận" blocks side by side.
- Cause: registration creates a primary calendar named "Lịch cá nhân" with `orgDefault: busy` (observed through `GET /calendars`; `docs/handoff/frontend.md` says the default is `none`, which is out of date or wrong). `Sidebar.tsx` shows only `name`.
- Seeded users are unaffected because their calendar names include the person ("Lịch của Linh").
- Related, to confirm: anyone who can register joins the organisation and shows up this way.
- Test: `colleagues’ calendars can be told apart in the sidebar`.

### P2

**F2. Escape stops closing a dialog after some button clicks.**

- Steps: open "Nhập / xuất .ics", click "Tải tệp .ics", press Escape.
- Actual: the dialog stays. Focus has fallen to `body` and `Modal` listens for Escape only on itself (`apps/web/src/components/ui.tsx`). Single-key shortcuts are also off while it is open. The ✕ button works.
- Test: `Escape still closes a dialog after its button was used`.

**F3. A multi-day timed event reads "14:00–09:00" on every day of the agenda.**

- Steps: create 08/12 14:00 to 10/12 09:00, open Lịch biểu (the default phone view).
- Expected (as in Google Calendar): start time on the first day, all day in between, end time on the last. Actual: the same range three times, which looks like an overnight event repeating.
- Test: `agenda does not repeat the full time range on each day of a trip`.

**F4. Search needs exact Vietnamese diacritics.** "hop" finds nothing; "Họp" and "HỌP" find the meetings. No test added.

**F5. ICS import errors are in English** inside a Vietnamese sentence: "Không nhập được tệp: Not an iCalendar file". No test added.

**F6. Contract leftovers (M1 B4, B6)**, as above.

## For a Google Calendar user

- "Lịch khác" is everything shared with the organisation, already on; Google shows what you added. This is the most confusing point (F1).
- Search defaults to the visible range ("Đang xem"), so a meeting next week is not found from this week's view. Google searches all time.
- `n` now means next period and `c` creates, which matches Google.
- Quick create, popover with RSVP, delete with undo and the view switcher behave as expected.

## Reproduce

Start the stack as in `docs/handoff/frontend.md`, then `E2E_BASE_URL=http://127.0.0.1:3041 MAILPIT_URL=http://127.0.0.1:8041 pnpm --filter @vietcalendar/web e2e final-qa`. The three tests are expected failures (`test.fail`), so CI stays green until a bug is fixed.
