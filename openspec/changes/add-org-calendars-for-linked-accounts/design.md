## Current experience

Source walkthrough of v0.1.1, starting in the signed-in desktop workspace with account groups. Counts include field focus and result selection, exclude typing, scrolling and title/time entry. The older ungrouped sidebar has an inline search (one click to focus, two total to follow). The grouped sidebar returns before rendering it. See `apps/desktop/src/widgets/{mod.rs,accounts.rs,editor.rs,popovers.rs}`, `workspace.rs` and `app.rs`.

| Problem | Where and clicks today | Fix |
|---|---|---|
| Finding a person looks like adding a subscription | Lịch người khác → + Thêm người → focus field (2), type, then Thêm (3 total). Empty results give no next action. | Replace the launcher with one Tìm người field. Show source groups beneath that field and put Thêm and Họp với… on each result. Explain each empty source. |
| Inviting a guest requires leaving quick create | Tạo sự kiện → Thêm tùy chọn → focus Khách mời → select result → Lưu (5). | Expose Khách mời in quick create. Họp với… on a search result opens a draft with that guest selected. |
| Scheduling shows suggested slots, no guest comparison in quick create | Same first four clicks, then Tìm giờ chung (5). No per-guest busy timeline in that panel. | Open Tìm giờ chung directly from the draft, compare each guest and mark unknown availability. |
| Help describes a sharing action missing in the grouped row menu | No click path to edit VietCalendar calendar grants found in the desktop widgets, although client ACL endpoints exist. | Place Chia sẻ lịch… inside the per-calendar … menu for manageable server calendars, keyboard accessible and labelled on focus. Use current ACL editor semantics. |

The reviewed actions have clickable entry points where implemented. C shortcuts quick create. Google Calendar brings Search for people into the left rail and places Find a time and Rooms beside guests. Our Họp với… action carries the selected person into scheduling without requiring a persistent subscription. [Google Calendar scheduling](https://support.google.com/calendar/answer/6294878?hl=en)

## Sources and permission boundaries

The sidebar has one people search input under Lịch người khác. Typing opens an anchored results panel using that same input. Only result rows carry Thêm and Họp với… actions. The calendar row's … menu owns Chia sẻ lịch….

VietCalendar v0.1.2 searches only linked Google Workspace and Microsoft 365 accounts. The desktop disables its server directory adapter and room picker behind the same feature flag. V-Eco sign-in remains available for sync, invitations and access to server calendars. The existing server code and data are retained. A shared VietSoft workspace for VietMail and V-Eco is future work owned outside VietCalendar.

- **Google Workspace.** Use the verified hosted-domain claim for eligibility (refresh identity for older links). Search domain profiles with a prefix, readMask names,emailAddresses and DIRECTORY_SOURCE_TYPE_DOMAIN_PROFILE. Allow an exact email as a candidate even without a directory hit. On explicit Add, reuse an existing entry or insert the colleague's primary email as calendar ID. Respect returned accessRole. Read permitted occurrences for reader or better. For freeBusyReader or absent detail access, query freeBusy with the email and visible bounds. Inspect each calendar's errors. A successful empty interval list means available. Subscription grants no new access. Keep existing room and shared list entries in the account calendar chooser, deduplicated by account and calendar ID. [People](https://developers.google.com/people/api/rest/v1/people/searchDirectoryPeople) · [CalendarList](https://developers.google.com/workspace/calendar/api/v3/reference/calendarList/insert) · [Freebusy](https://developers.google.com/workspace/calendar/api/v3/reference/freebusy/query)
- **Microsoft 365.** Identify work accounts by authenticated tenant identity (exclude the consumer tenant). Query delegated /users with an escaped startswith filter on displayName, mail or userPrincipalName and select id, displayName, mail, userPrincipalName. Use the directory object ID for /users/{id}/calendar/calendarView with startDateTime/endDateTime and follow pagination. Honor the mailbox's delegated access and private-event redactions. If sharing does not permit details, POST /me/calendar/getSchedule with the SMTP address and UTC bounds. Split long ranges below the provider's 62-day limit. Project non-free schedule intervals conservatively, discard all subjects/locations and check per-mailbox errors. [Directory](https://learn.microsoft.com/en-us/graph/api/user-list?view=graph-rest-1.0) · [Calendar view](https://learn.microsoft.com/en-us/graph/api/calendar-list-calendarview?view=graph-rest-1.0) · [Schedule](https://learn.microsoft.com/en-us/graph/api/calendar-getschedule?view=graph-rest-1.0)
External provider calls stay on the device. For personal Gmail and Outlook.com accounts, explain that people search needs a company Google Workspace or Microsoft 365 account and offer a work-account link. Distinguish an admin restriction from no results and retry transient failures without changing access mode.

## Consent and provider setup

Initial account link retains today's scopes. First use of Tìm người offers a separate enable action for each eligible unconsented account. Never launch multiple browsers from a query. Reuse PKCE and bind the returned identity to that account, preserve existing scopes and refresh capability, then retry the pending query. Cancellation leaves that group actionable and other calendars usable.

1. Google Cloud project → enable People API alongside Calendar API → Google Auth Platform → Data Access → add https://www.googleapis.com/auth/directory.readonly and save. Existing calendar scope covers list insertion and free/busy. Use incremental authorization with include_granted_scopes=true. Configure Workspace test users if in testing and complete Google's applicable verification before external rollout.
2. Microsoft uses delegated dynamic consent for User.ReadBasic.All and Calendars.Read.Shared alongside existing Calendars.ReadWrite. No app registration edit for ordinary dynamic consent. If tenant policy blocks user consent, show the tenant-admin approval path. Personal accounts skip these grants.

## Store contract for parallel delivery

The async organization facade in vietcal-store owns fan-out, linked-account OAuth, provider normalization and device storage. vietcal-core remains responsible for calendar and time calculations. The desktop owns account consent launch, view state and egui rendering. Frontend may implement against a fake of the following signatures and result variants immediately.

| Operation | Input | Result |
|---|---|---|
| search_people(query) | Trimmed text. Empty query returns group statuses without transmitting a search. | List of Group { source, label, status, people[] }. Person { opaqueId, name, email }. Source = provider + stable local account ID. Status = ready, consentRequired, personalUnsupported, adminRestricted, offline or failed. |
| add_person_calendar(source, person) | A selected person or Google email candidate, explicit user action | Idempotent Follow { id, source, person, mode: details or busyOnly, visible }. Return denied if neither level is readable. Use typed consent/network failures for retry. |
| free_busy(range, subjects) | Half-open UTC instants [start,end), source-qualified guest or follow IDs, including unsaved draft guests | Per-subject known(intervals of start,end only), denied, or unavailable. Clip intervals to the range. UI converts to display timezone. |
| read detail overlays | Follow ID and visible range through the existing occurrences path | Read-only occurrences preserving provider redactions. On access loss invalidate cached details before redraw and resolve busy-only or denied. |

Persist follows and checkbox state per workspace with a uniqueness constraint on source + remote calendar identity. A repeated Add after a remote insert/local write interruption reconciles the existing remote entry. On unlink purge that account's follows and cached overlays. Keep legacy server follows bound to their original identity. Debounce search and discard late replies for previous queries. Distinguish zero matches, denied, offline and unavailable schedules. Render busy intervals grey with only “Bận”, including in tooltips. Invitations continue through the supported server scheduling path. For cloud-only drafts, show available scheduling data and explain that sending invitations requires V-Eco sign-in.

## Owner acceptance after implementation

1. Link representative Google Workspace and Microsoft 365 work accounts. Use Tìm người to grant directory consent per account and verify grouped results and independent errors.
2. Follow a colleague with detail access and one with only availability. Verify the named events and grey Bận blocks, then toggle each calendar. Start Họp với… and check the prefilled attendee and availability.
3. Link personal Gmail and Outlook.com accounts and verify the work-account explanation for each.
4. Open Đăng nhập V-Eco in the signed release. Under Nâng cao · Máy chủ và mật khẩu, use https://vietcalendar-api.onrender.com and the privately supplied credentials to verify password sign-in, server calendar sync and invitations. Check that signing in leaves the search sources and meeting editor controls unchanged.

Mockups: [grouped search](../../../docs/mockups/org/search.png), [calendar overlays](../../../docs/mockups/org/overlay.png), [meeting editor](../../../docs/mockups/org/meeting.png).
