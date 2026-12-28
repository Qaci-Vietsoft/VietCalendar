# Design

## Server address

Resolution order: `VIETCALENDAR_SERVER_URL`, then the saved `server-url.txt`, otherwise none. A saved value equal to `http://127.0.0.1:3000` / `localhost:3000` (the old implicit default) or on the retired test host is ignored. The file is not rewritten or deleted.

With no address the app does not start any sign-in: no launch-code exchange, no refresh-token resume, no token removal. The per-user offline cache stays on disk untouched.

## Contacts

One additive table, `contact`, created by `schema.sql` inside the existing immediate transaction. The store exposes synchronous list, save and delete; the device source keeps the sorted list in memory. The device-first workspace always uses these local contacts, also while a developer server session is attached, so the screen shows one list.

Email is trimmed, lower-cased and unique, as on the server.

## Birthdays

`vietcal_core::birthday` holds validation, day matching and the title; the API and the desktop both call it. The device source projects birthdays for the requested range; nothing is stored.

## Working hours

Stored as JSON in the store's `setting` table using the API's `Window` shape. Shading and suggestions both use `vietcal_core::time::working_windows`, so bundled holidays and make-up days are treated as the server treats them. Suggestions without a server use a 15-minute grid over the same range the editor already asks for, excluding busy time on the user's calendars, including hidden calendars, and on guests whose free/busy a linked Google or Microsoft directory can return. The editor refreshes on changes to the requested slots. It omits slots with missing local times or a changed elapsed duration across a clock transition.
