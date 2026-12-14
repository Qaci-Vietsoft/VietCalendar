## Current experience

Source walkthrough of v0.1.1, starting in the signed-in desktop workspace with account groups. Counts include field focus and result selection, exclude typing, scrolling and title/time entry. The older ungrouped sidebar has an inline search (one click to focus, two total to follow). The grouped sidebar returns before rendering it. See `apps/desktop/src/widgets/{mod.rs,accounts.rs,editor.rs,popovers.rs}`, `workspace.rs` and `app.rs`.

| Problem | Where and clicks today | Fix |
|---|---|---|
| Finding a person looks like adding a subscription | Lịch người khác → + Thêm người → focus field (2), type, then Thêm (3 total). Empty results give no next action. | Show Tìm người / Họp với… in the sidebar and autofocus the same picker opened by + Thêm người. Group results and explain each empty source. |
| Inviting a guest requires leaving quick create | Tạo sự kiện → Thêm tùy chọn → focus Khách mời → select result → Lưu (5). | Expose Khách mời in quick create. Họp với… on a search result opens a draft with that guest selected. |
| Scheduling shows suggested slots, no guest comparison in quick create | Same first four clicks, then Tìm giờ chung (5). No per-guest busy timeline in that panel. | Open Tìm giờ chung directly from the draft, compare each guest and mark unknown availability. |
| Location text resembles a booking field | Tạo sự kiện → Thêm tùy chọn → + Chọn phòng → choose → Lưu (5). Empty resource list silently hides the picker. | Label booking separately from location, show room availability and explain an empty F-Eco inventory. |
| Help describes a sharing action missing in the grouped row menu | No click path to edit F-Eco grants found in the desktop widgets, although client ACL endpoints exist. | Add Chia sẻ lịch… on manageable F-Eco calendars, keyboard accessible and labelled on focus. Use current ACL editor semantics. |

The reviewed actions have clickable entry points where implemented. C shortcuts quick create. Google Calendar brings Search for people into the left rail and places Find a time and Rooms beside guests. Our Họp với… action carries the selected person into scheduling without requiring a persistent subscription. [Google Calendar scheduling](https://support.google.com/calendar/answer/6294878?hl=en)

## Sources and permission boundaries

Today WorkspaceSource delegates search to its optional F-Eco source. The cloud adapters discover Google users/me/calendarList and Graph me/calendars. These are the signed-in user's lists and may already contain shared calendars.

- **Google Workspace.** Use the verified hosted-domain claim for eligibility (refresh identity for older links). Search domain profiles with a prefix, readMask names,emailAddresses and DIRECTORY_SOURCE_TYPE_DOMAIN_PROFILE. Allow an exact email as a candidate even without a directory hit. On explicit Add, reuse an existing entry or insert the colleague's primary email as calendar ID. Respect returned accessRole. Read permitted occurrences for reader or better. For freeBusyReader or absent detail access, query freeBusy with the email and visible bounds. Inspect each calendar's errors. A successful empty interval list means available. Subscription grants no new access. Keep existing room and shared list entries in the account calendar chooser, deduplicated by account and calendar ID. [People](https://developers.google.com/people/api/rest/v1/people/searchDirectoryPeople) · [CalendarList](https://developers.google.com/workspace/calendar/api/v3/reference/calendarList/insert) · [Freebusy](https://developers.google.com/workspace/calendar/api/v3/reference/freebusy/query)
- **Microsoft 365.** Identify work accounts by authenticated tenant identity (exclude the consumer tenant). Query delegated /users with an escaped startswith filter on displayName, mail or userPrincipalName and select id, displayName, mail, userPrincipalName. Use the directory object ID for /users/{id}/calendar/calendarView with startDateTime/endDateTime and follow pagination. Honor the mailbox's delegated access and private-event redactions. If sharing does not permit details, POST /me/calendar/getSchedule with the SMTP address and UTC bounds. Split long ranges below the provider's 62-day limit. Project non-free schedule intervals conservatively, discard all subjects/locations and check per-mailbox errors. [Directory](https://learn.microsoft.com/en-us/graph/api/user-list?view=graph-rest-1.0) · [Calendar view](https://learn.microsoft.com/en-us/graph/api/calendar-list-calendarview?view=graph-rest-1.0) · [Schedule](https://learn.microsoft.com/en-us/graph/api/calendar-getschedule?view=graph-rest-1.0)
- **F-Eco.** Preserve authenticated /directory/people, effective ACLs, occurrence overlays and availability. Store routes each source to its authenticated adapter. External provider calls stay on the device. Gmail and Outlook.com show an account-specific explanation and a link-work-account action. Distinguish directory disabled by admin from no results. Retry transient errors without changing access mode.

## Consent and owner setup

Initial account link retains today's scopes. First use of Tìm người offers a separate enable action for each eligible unconsented account. Never launch multiple browsers from a query. Reuse PKCE and bind the returned identity to that account, preserve existing scopes and refresh capability, then retry the pending query. Cancellation leaves that group actionable and other calendars usable.

1. Google Cloud project → enable People API alongside Calendar API → Google Auth Platform → Data Access → add https://www.googleapis.com/auth/directory.readonly and save. Existing calendar scope covers list insertion and free/busy. Use incremental authorization with include_granted_scopes=true. Configure Workspace test users if in testing and complete Google's applicable verification before external rollout.
2. Microsoft uses delegated dynamic consent for User.ReadBasic.All and Calendars.Read.Shared alongside existing Calendars.ReadWrite. No app registration edit for ordinary dynamic consent. If tenant policy blocks user consent, show the tenant-admin approval path. Personal accounts skip these grants.

## Store contract for parallel delivery

The async organization facade in vietcal-store owns fan-out, linked-account OAuth, provider normalization and device storage. Inject an authenticated F-Eco adapter backed by vietcal-client (HTTP DTOs, existing ACL, directory and availability endpoints). vietcal-core remains responsible for pure calendar/time calculations. apps/api-rs owns test seed and server authorization. apps/desktop owns account consent launch, view state and egui rendering. Frontend may implement against a fake of the following signatures and result variants immediately.

| Operation | Input | Result |
|---|---|---|
| search_people(query) | Trimmed text. Empty query returns group statuses without transmitting a search. | List of Group { source, label, status, people[] }. Person { opaqueId, name, email }. Source = provider + stable local account ID (server + signed-in user for F-Eco). Status = ready, consentRequired, personalUnsupported, adminRestricted, offline or failed. |
| add_person_calendar(source, person) | A selected person or Google email candidate, explicit user action | Idempotent Follow { id, source, person, mode: details or busyOnly, visible }. Return denied if neither level is readable. Use typed consent/network failures for retry. |
| free_busy(range, subjects) | Half-open UTC instants [start,end), source-qualified guest or follow IDs, including unsaved draft guests | Per-subject known(intervals of start,end only), denied, or unavailable. Clip intervals to the range. UI converts to display timezone. |
| read detail overlays | Follow ID and visible range through the existing occurrences path | Read-only occurrences preserving provider redactions. On access loss invalidate cached details before redraw and resolve busy-only or denied. |

Persist follows and checkbox state per workspace with a uniqueness constraint on source + remote calendar identity. A repeated Add after a remote insert/local write interruption reconciles the existing remote entry. On unlink purge that account's follows and cached overlays. Keep F-Eco legacy follows bound to their original identity. Debounce search and discard late replies for previous queries. Distinguish zero matches, denied, offline and unavailable schedules. Render busy intervals grey with only “Bận”, including in tooltips. Invitations and room reservations continue through supported F-Eco scheduling paths. For cloud-only drafts expose supported availability and explain which account can send invitations or reserve F-Eco rooms.

## Owner acceptance after implementation

Deploy an idempotent seed only to the designated Render test service. Create isolated “VietCalendar Demo” with viewer owner@vietcalendar.example, Minh Trần (details), An Lê (busy), Hoa Nguyễn (private), and room Sen. Seed weekly weekday meetings in Asia/Ho_Chi_Minh including Minh and An on Tuesdays at 09:00–10:00. Supply the owner password through a private handoff from the deployment secret.

1. Open the signed release → Đăng nhập F-Eco → Máy chủ → https://vietcalendar-api.onrender.com → Đăng nhập bằng mật khẩu. Expose this action in release builds for the test service using the existing password session endpoint.
2. Enter owner@vietcalendar.example and the privately supplied password. Confirm “VietCalendar Demo”.
3. Open Tìm người, search Minh and add his calendar, then add An. On next Tuesday at 09:00 verify Minh's named event and An's grey Bận block. Toggle each row. Search Hoa and verify the access explanation. Start Họp với… and compare availability before reserving room Sen.

Mockups: [grouped search](../../../docs/mockups/org/search.png), [calendar overlays](../../../docs/mockups/org/overlay.png), [meeting editor](../../../docs/mockups/org/meeting.png).
