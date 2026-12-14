# Change: Month day click opens Day view, prominent add-calendar buttons, provider logos, event-not-found fix

## Why

Owner testing of the real app found:

1. Clicking a day in the Month view only moved the anchor date; the Year view already opens the Day view.
2. The small round "+" beside "Lịch của tôi" was hard to notice.
3. A popup "Không tìm thấy sự kiện" with a "Thử lại" button appeared and "Thử lại" did nothing. Cause: events pulled from Google/Microsoft have no local `revision` rows, so opening one looked up `Store::history`, got an empty list and raised the error. The local source's `refresh` also never cleared the stored error, so the retry button had no visible effect.
4. External accounts had no recognisable brand marks.

## What Changes

- Month view: clicking a day (not an event) opens the Day view for that date.
- Sidebar: replace the small "+" with full-width secondary buttons "+ Thêm lịch" (under Lịch của tôi) and "+ Thêm người" (under Lịch người khác).
- Opening an event reads its current snapshot (`Store::event`), so synced events open normally. An event that has vanished (deleted/moved by a remote sync) is dropped silently and the range is reloaded instead of raising an error. "Thử lại" clears the error and reloads.
- Provider logos (Google G, Microsoft four squares, Apple, generic link icon for Khác) in the add-calendar chooser, sign-in buttons, Apple/Other dialogs and sidebar account headers.

## Capabilities

- Modified: `egui-desktop-client` (see delta spec).

## Impact

- `apps/desktop/src/{app.rs,local.rs}`, `apps/desktop/src/widgets/{mod.rs,accounts.rs,brand.rs}`, `apps/desktop/assets/brands/`, `apps/desktop/tests/`.

## Traceability

- App: VietCalendar. VS-FEAT-01, tab VietCalendar: row 22 (Desktop UI / egui client). WBS 7.7 (Desktop client).

## Non-Goals

No changes to `crates/**` or to the event edit/save logic (Google/Microsoft event editing is handled in a separate change).
