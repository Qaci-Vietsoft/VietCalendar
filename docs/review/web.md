# VietCalendar web review

Reviewed `apps/web` on main at `1625da0` against the frontend handoff and API contract. Findings below cite paths relative to `apps/web/src`. The expired-session finding was verified with the production offline handler and its in-memory store. The remaining findings come from source inspection. Browser and end-to-end tests were not run.

## Blocker

1. **An expired session can reopen its private calendar offline.** `lib/offline.ts:134` erases snapshots on HTTP 401 only when the tab already holds an in-memory account. A fresh tab has none. In a test with the same snapshot store across three handler instances, a successful identity read followed by a fresh online 401 still yielded the former identity on a subsequent offline load. Cached calendar reads follow the same fallback at line 115. Invalidate the persisted identity and its snapshots when the current bootstrap identity check receives a 401, and notify other tabs. Bind reads and invalidations to an account generation so a superseded tab cannot erase a newer session.

## Should-fix

1. **Offline logout can silently sign the same user back in.** `lib/offline.ts:96` clears the pending logout marker after any resolved HTTP response. A 503 on the deferred logout followed by a successful identity read restores the surviving session. Keep the marker and keep the UI signed out until the server confirms logout or session expiry. Set it before notifying other tabs at line 80 so they cannot bootstrap with the old cookie while logout is pending.
2. **A failed save discards the event draft.** `components/CalendarApp.tsx:840` closes the editor before create or update completes. The error path at line 650 restores the input only for 409 and 422. A connection failure or server error loses typed changes. Keep the draft until success, including the chosen recurrence scope when retrying. For an ambiguous create result, reconcile the first request before submitting another.
3. **Moving one modified occurrence can overwrite the whole series.** `lib/when.ts:168` builds the all-scope replacement from the edited occurrence, rebasing only its timing against the master. If one occurrence has a custom title or location, moving it and selecting “all” copies that exception's text to the master even though the gesture only changed time. Build the replacement from the master and apply only fields changed by the gesture or editor. Cover a moved exception whose title differs from the master.
4. **A second delete cuts the first six-second undo window short.** `components/CalendarApp.tsx:601` sends the previous pending delete immediately, and line 645 replaces its undo control. Two quick deletions leave the first event unrecoverable through the UI even while its original timeout would still be running. Give each pending deletion its own deadline and accessible undo action, or group them under one undo action with a shared deadline.
5. **Rapid settings changes can revert newer choices.** `components/CalendarApp.tsx:459` sends whole settings objects concurrently. Out-of-order writes can leave the server with the earlier settings, and an earlier failure rolls the interface back over a later successful change. Serialize writes, coalesce pending changes and reconcile with the last confirmed settings.
6. **Keyboard focus can leave a modal on its first reverse Tab.** `components/ui.tsx:27` focuses the panel when there is no autofocus target, but line 56 wraps focus only from the first or last control. Shift+Tab from the panel can reach content behind the declared modal, for example in the ICS dialog. Focus the first tabbable element by default and make background content inert while the modal is open. Verify both tab directions on open and focus restoration on close.

## Nit

1. **Malformed private links render a blank page.** `App.tsx:33` decodes the path segment during render. Invalid percent encoding throws before the invitation or booking page can display its invalid-link message. Handle decoding failure at the route boundary and show the existing invalid-link state.
2. **Service-worker activation clears other same-origin caches.** `sw.js:22` deletes every Cache Storage entry except the current shell. Restrict deletion to older entries with the VietCalendar cache prefix.

## Security coverage

Event and invitation text is rendered through JSX text interpolation, including `components/InvitePage.tsx:45`. ICS export uses a typed Blob and a download link at `components/IcsDialog.tsx:10`. I found no raw HTML insertion in the reviewed frontend. The snapshot allowlist at `lib/offline.ts:26` excludes private token endpoints, and the service worker only adds shell assets to its cache. Server-side token authorization and ICS parsing were outside this review.
