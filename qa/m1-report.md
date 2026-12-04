# M1 QA report

Tested 4 December 2026 on `main` at `f81c8d1`, merged into this branch. Scope is M1 only; M2 and M3 are on `main` but were not assessed here.

Docker is not installed locally. A fresh user-space PostgreSQL 19 database (migrated and seeded) served the `pnpm dev` stack: the API watcher on port 3417 and Vite on 5417, with a temporary Vite config pointing the proxy at 3417. Browsers ran with `vi-VN` and `Asia/Ho_Chi_Minh`: Chromium (desktop and Pixel 7 emulation) and WebKit (iPhone 13 emulation). No physical device was tested. Docker Compose is covered by the PR's `compose` CI job.

**M1 has two user-facing bugs (B1, B2).** Everything else in scope passed.

## Bugs ranked by severity

### B1. Medium-high: tapping the lower part of a timed event does nothing on touch screens

- Steps: on a phone, open week view and tap the lower half of a one-hour event.
- Expected: the event opens. Actual: nothing happens.
- Measured on a 46 px (one-hour) block: Pixel 7 emulation fails from the vertical centre down; iPhone 13 emulation fails from 60% down. A 90-minute block fails from 75% down.
- Likely cause: the touch resize handle (`.resize-y`, 16 px tall, `apps/web/src/styles/app.css`) swallows the click (`apps/web/src/views/TimeGrid.tsx`), and touch target adjustment widens its reach.
- Workaround: tap near the title. One hour is the default event length, so this is easy to hit.
- Test: `tapping low on a one-hour event opens it` (expected failure). [Screenshot](m1-b1-tap.png).

### B2. Medium: a second edit right after a move or resize is lost

- Steps: move a non-repeating event, then move or resize it again before the list has reloaded.
- Expected: both changes are kept. Actual: the second request returns 404, an error banner says the data was not found, and the second change is discarded.
- Cause: a one-off event gets a new `instanceKey` when it moves, but the screen keeps the old key until the refetch finishes. The "Đã cập nhật" toast appears before then (`persist` and `onChange` in `apps/web/src/components/CalendarApp.tsx`).
- The window is as long as the reload, so slow networks or a busy server widen it. The test delays the reload by 3 s to make it repeatable.
- Test: `a second move right after the first is kept` (expected failure). [Screenshot](m1-b2-lost-edit.png).

### B3. Low: the time zone is cut off in the phone editor

At 390 px wide the selected zone reads `Asia/Ho_Chi_M`.

### B4. Low: the contract does not list two statuses the API returns

`POST /auth/login` returns 401 for bad credentials and `GET /almanac` returns 422 for a bad range. Both are covered only by the `default` response, and both bodies match the error schema.

### B5. Low: the selected view tab is faint in dark mode

On desktop the active tab (Ngày, Tuần, Tháng…) is hard to tell from the others. This is a visual judgement; contrast was not measured.

### B6. Trivial: Redocly warns that `info.license` is missing

## Results

| Scenario                          | Result                | What was checked                                                                                                                                                                                                                                                                        |
| --------------------------------- | --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| OpenAPI document                  | Pass, 1 warning       | `pnpm qa:openapi` (Redocly lint); `pnpm gen` leaves no drift.                                                                                                                                                                                                                           |
| OpenAPI responses                 | Pass, see B4          | `pnpm qa:contract` checks real status codes and bodies against the schemas for all 24 M1 operations, replays the session-protected ones anonymously (401), and covers selected 400, 403, 404, 409 and 422 cases and the `this` and `following` edit scopes. Not exhaustive over inputs. |
| DST and time zones                | Pass                  | A daily 09:00 New York series made in the editor shows in Vietnam as 20:00 on 31/10 and 21:00 on 01/11/2026, then 21:00 on 07/03 and 20:00 on 08/03/2026. The editor keeps 09:00 New York. A 20:00 New York event lands on the next day at 08:00.                                       |
| Sharing with a person and a group | Pass                  | Before sharing, both accounts get 404. After sharing in the UI, `admin` (person) and `linh` (group) see the calendar, open an event read-only, and get 403 on delete and on the sharing list. Anonymous gets 401, an unrelated account 404. Removing the grants restores 404.           |
| Busy-only viewer                  | Pass                  | A busy grant returns only "Bận" intervals and 403 on event details (API).                                                                                                                                                                                                               |
| Light, dark, system               | Pass, see B5          | Each choice changes the page colours and survives reload; "system" follows the OS setting.                                                                                                                                                                                              |
| Monday start and dd/mm/yyyy       | Pass                  | Month and week headers start at T2; headings, labels and editor fields use dd/mm/yyyy; `12/31/2026` is rejected.                                                                                                                                                                        |
| Mobile month, week, editor        | Pass with B1, B3      | Pixel 7 and iPhone 13: no horizontal overflow, 42 month cells and 7 week columns on screen, Save visible, create and reopen works.                                                                                                                                                      |
| Tết and leap months               | Pass (selected dates) | 2023–2025 Tết, leap month 2 of 2023, leap month 6 of 2025, 15/08/2024. References: [Tết dates](https://agereckoner.com/reference/tet-dates/), [2025 lunar calendar](https://amlichvn.net/en/calendar/2025/).                                                                            |
| Lunar recurring giỗ               | Pass                  | A yearly giỗ made on 18/12/2026 recurs on 07/12/2027.                                                                                                                                                                                                                                   |
| Moved exceptions and edit scopes  | Pass                  | API and browser tests for this, following and all.                                                                                                                                                                                                                                      |

Note, not counted as a bug: anyone who registers joins the seeded organisation, so they can list its people and read calendars shared org-wide. Confirm this is intended before any non-local use.

## Test-side fixes

The drag tests failed under load (39 of 60 runs with 12 workers for the move-then-resize test) because they acted before the reload (B2) or reloaded the page before the save finished. `waitForLoadState('networkidle')` did not wait for anything. They now wait for the actual requests.

## Reproduction

1. Run `docker compose up --build --wait`, or use the README development setup with PostgreSQL and `pnpm dev`.
2. Run `pnpm install --frozen-lockfile`, `pnpm qa:openapi`, `pnpm gen`, `pnpm lint`, `pnpm test` and `pnpm build`.
3. Set `E2E_BASE_URL` to the server (for example `http://127.0.0.1:5173`) and run `pnpm qa:contract`. It creates accounts and data, so use a disposable database.
4. Run `pnpm --filter @vietcalendar/web exec playwright install chromium webkit`, then `pnpm --filter @vietcalendar/web e2e smoke m1 sharing`. The invitation tests also need Mailpit.

The two expected-failure tests use `test.fail`, so CI stays green while the bugs exist and turns red once they are fixed; remove the marker then.
