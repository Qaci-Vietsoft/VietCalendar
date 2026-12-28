use super::*;

#[tokio::test]
async fn reopen_activates_unconfirmed_single_calendar_accounts() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let single = AccountId(Uuid::new_v4());
    let multiple = AccountId(Uuid::new_v4());
    {
        let db = store.db().unwrap();
        for (account, locators) in [
            (single, &["primary"][..]),
            (multiple, &["first", "second"][..]),
        ] {
            db.execute(
                "INSERT INTO account(id,provider,label,identity,ready) VALUES (?1,'microsoft','Outlook',?1,0)",
                [account.to_string()],
            ).unwrap();
            let calendars = locators
                .iter()
                .map(|locator| providers::RemoteCalendar {
                    locator: (*locator).into(),
                    label: (*locator).into(),
                    writable: true,
                    color: None,
                })
                .collect();
            sync::install_calendars(&db, account, calendars).unwrap();
        }
    }
    drop(store);
    let reopened = Store::open(profile.0.clone()).await.unwrap();
    assert!(reopened.calendars(single).await.unwrap()[0].visible);
    assert!(
        reopened
            .calendars(multiple)
            .await
            .unwrap()
            .iter()
            .all(|calendar| !calendar.visible)
    );
}
use events::Snapshot;
use providers::{RemoteCalendar, RemoteChange, Subscription};
use vietcal_client::{EventKind, Reminder, ReminderChannel, Repeat, SolarRule, Timed, When};

pub(crate) struct Profile(pub(crate) PathBuf);

impl Profile {
    pub(crate) fn new() -> Self {
        Self(std::env::temp_dir().join(format!("vietcal-store-test-{}", Uuid::new_v4())))
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn event(title: &str) -> EventInput {
    EventInput {
        calendar_id: String::new(),
        title: title.into(),
        when: When::Timed(Timed {
            start: "2026-12-13T02:00:00Z".into(),
            end: "2026-12-13T03:00:00Z".into(),
            timezone: "Asia/Ho_Chi_Minh".into(),
        }),
        kind: EventKind::Event,
        busy: true,
        guests: Vec::new(),
        resource_ids: Vec::new(),
        reminders: vec![Reminder {
            channel: ReminderChannel::InApp,
            minutes_before: 15,
        }],
        repeat: None,
        description: None,
        location: None,
        meeting_url: None,
    }
}

pub(crate) fn range() -> Range {
    Range {
        start: "2026-12-13T00:00:00Z".into(),
        end: "2026-12-17T00:00:00Z".into(),
    }
}

#[tokio::test]
async fn first_offline_launch_reopens_recurring_events_and_reminders() {
    let profile = Profile::new();
    let store = Store::open_with_config(profile.0.clone(), StoreConfig::default())
        .await
        .unwrap();
    assert_eq!(store.accounts().await.unwrap()[0].id, DEVICE_ACCOUNT);
    let mut input = event("Offline");
    input.repeat = Some(Repeat::SolarRule(SolarRule {
        rrule: "FREQ=DAILY;COUNT=3".into(),
    }));
    let created = store
        .mutate(DEVICE_CALENDAR, EventMutation::Create(input))
        .await
        .unwrap();
    drop(store);

    let store = Store::open(profile.0.clone()).await.unwrap();
    let occurrences = store.occurrences(DEVICE_CALENDAR, range()).await.unwrap();
    assert_eq!(occurrences.len(), 3);
    assert_eq!(occurrences[0].0.event_id, created.event.id);
    let start = "2026-12-13T01:40:00Z".parse().unwrap();
    let end = "2026-12-13T02:00:00Z".parse().unwrap();
    let reminders = store.reminders(DEVICE_CALENDAR, start, end).await.unwrap();
    assert_eq!(reminders.len(), 1);
    assert_eq!(
        reminders[0].due_at,
        "2026-12-13T01:45:00Z"
            .parse::<chrono::DateTime<chrono::Utc>>()
            .unwrap()
    );
    let delete = |expected_revision| EventMutation::Delete {
        event_id: created.event.id.clone(),
        expected_revision,
        scope: Scope::This,
        instance_key: Some(occurrences[1].0.instance_key.clone()),
    };
    assert!(matches!(
        store.mutate(DEVICE_CALENDAR, delete(0)).await,
        Err(StoreError::StaleRevision)
    ));
    let revision = store
        .mutate(DEVICE_CALENDAR, delete(created.number))
        .await
        .unwrap();
    assert_eq!(
        store
            .occurrences(DEVICE_CALENDAR, range())
            .await
            .unwrap()
            .len(),
        2
    );
    store
        .restore(
            DEVICE_CALENDAR,
            &created.event.id,
            created.number,
            revision.number,
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .occurrences(DEVICE_CALENDAR, range())
            .await
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        store
            .history(DEVICE_CALENDAR, &created.event.id)
            .await
            .unwrap()
            .len(),
        3
    );
}

#[tokio::test]
async fn invalid_ics_keeps_existing_events() {
    let profile = Profile::new();
    let store = Store::open_with_config(profile.0.clone(), StoreConfig::default())
        .await
        .unwrap();
    const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Offline feed\r\nDTSTART;VALUE=DATE:20261214\r\nDTEND;VALUE=DATE:20261215\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    assert_eq!(
        store
            .import_ics(DEVICE_CALENDAR, ICS, "Asia/Ho_Chi_Minh")
            .await
            .unwrap(),
        1
    );
    assert!(matches!(
        store
            .import_ics(
                DEVICE_CALENDAR,
                &ICS.replace("END:VCALENDAR", ""),
                "Asia/Ho_Chi_Minh"
            )
            .await,
        Err(StoreError::InvalidSource)
    ));
    assert!(matches!(
        store.occurrences(DEVICE_CALENDAR, range()).await.unwrap()[0]
            .0
            .when,
        When::AllDay(_)
    ));
}

#[tokio::test]
async fn linked_snapshot_is_read_only_and_replaces_only_its_source() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let account = AccountId(Uuid::new_v4());
    store
        .db()
        .unwrap()
        .execute(
            "INSERT INTO account(id,provider,label,identity) VALUES (?1,'feed','Feed','source')",
            [account.to_string()],
        )
        .unwrap();
    let install = |title: &str| {
        sync::install_snapshot(
            &store.db().unwrap(),
            account,
            RemoteCalendar {
                locator: "feed".into(),
                label: "Feed".into(),
                writable: false,
                color: None,
            },
            Subscription {
                full: true,
                cursor: None,
                changes: vec![RemoteChange {
                    remote_id: "same-event".into(),
                    version: None,
                    snapshot: Some(Snapshot::new(event(title))),
                }],
            },
        )
        .unwrap()
    };
    install("Original");
    let calendar = store.calendars(account).await.unwrap()[0].id;
    let id = store.occurrences(calendar, range()).await.unwrap()[0]
        .0
        .event_id
        .clone();
    assert!(matches!(
        store
            .mutate(calendar, EventMutation::Create(event("Attempt")))
            .await,
        Err(StoreError::ReadOnly)
    ));
    store
        .mutate(DEVICE_CALENDAR, EventMutation::Create(event("Device")))
        .await
        .unwrap();
    install("Updated");
    let items = store.occurrences(calendar, range()).await.unwrap();
    assert_eq!(items[0].0.event_id, id);
    assert_eq!(items[0].0.title, "Updated");
    assert_eq!(
        store.occurrences(DEVICE_CALENDAR, range()).await.unwrap()[0]
            .0
            .title,
        "Device"
    );
}

#[tokio::test]
async fn removing_an_account_does_not_need_the_keychain() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let account = AccountId(Uuid::new_v4());
    {
        let db = store.db().unwrap();
        db.execute(
            "INSERT INTO account(id,provider,label,identity) VALUES (?1,'feed','Feed','f')",
            [account.to_string()],
        )
        .unwrap();
    }
    store.remove_account(account, false).await.unwrap();
    let accounts = store.accounts().await.unwrap();
    assert!(accounts.iter().all(|a| a.id != account));
    assert!(accounts.iter().any(|a| a.id == DEVICE_ACCOUNT));
}

async fn series_store(rule: &str) -> (Profile, Store, String) {
    let profile = Profile::new();
    let store = Store::open_with_config(profile.0.clone(), StoreConfig::default())
        .await
        .unwrap();
    let mut input = event("Họp");
    input.repeat = Some(Repeat::SolarRule(SolarRule { rrule: rule.into() }));
    let id = store
        .mutate(DEVICE_CALENDAR, EventMutation::Create(input))
        .await
        .unwrap()
        .event
        .id;
    (profile, store, id)
}

fn days(from: &str, to: &str) -> Range {
    Range {
        start: format!("{from}T00:00:00Z"),
        end: format!("{to}T00:00:00Z"),
    }
}

/// (start instant, title) of everything shown in the range, in order.
async fn shown(store: &Store, calendar: CalendarId, range: Range) -> Vec<(String, String)> {
    let mut out: Vec<_> = store
        .occurrences(calendar, range)
        .await
        .unwrap()
        .into_iter()
        .map(|(item, _)| {
            let When::Timed(when) = item.when else {
                panic!("timed")
            };
            (when.start, item.title)
        })
        .collect();
    out.sort();
    out
}

/// Open the occurrence at `key`, change it, and save with `scope`.
async fn save_on(
    store: &Store,
    calendar: CalendarId,
    id: &str,
    key: &str,
    scope: Scope,
    change: impl FnOnce(&mut EventInput),
) {
    let form = store.event_for_form(calendar, id, Some(key)).await.unwrap();
    let mut input: EventInput =
        serde_json::from_value(serde_json::to_value(form).unwrap()).unwrap();
    change(&mut input);
    store
        .update_event(calendar, id, input, scope, Some(key))
        .await
        .unwrap();
}

fn set_when(input: &mut EventInput, start: &str, end: &str) {
    input.when = When::Timed(Timed {
        start: start.into(),
        end: end.into(),
        timezone: "Asia/Ho_Chi_Minh".into(),
    });
}

#[tokio::test]
async fn following_from_an_exception_keeps_the_edit_on_the_clicked_occurrence() {
    let (_profile, store, id) = series_store("FREQ=DAILY").await;
    let key = "2026-12-15T02:00:00.000Z";
    save_on(&store, DEVICE_CALENDAR, &id, key, Scope::This, |e| {
        e.title = "Đặc biệt".into();
        set_when(e, "2026-12-15T06:00:00Z", "2026-12-15T07:00:00Z");
    })
    .await;
    save_on(&store, DEVICE_CALENDAR, &id, key, Scope::Following, |e| {
        e.title = "Mới".into();
        set_when(e, "2026-12-15T08:00:00Z", "2026-12-15T09:00:00Z");
    })
    .await;
    let out = shown(&store, DEVICE_CALENDAR, days("2026-12-15", "2026-12-17")).await;
    assert_eq!(
        out,
        [
            ("2026-12-15T08:00:00Z".into(), "Mới".into()),
            ("2026-12-16T04:00:00.000Z".into(), "Mới".into()),
        ]
    );
}

#[tokio::test]
async fn following_keeps_an_exceptions_own_fields_that_were_not_changed() {
    let (_profile, store, id) = series_store("FREQ=DAILY").await;
    let key = "2026-12-15T02:00:00.000Z";
    save_on(&store, DEVICE_CALENDAR, &id, key, Scope::This, |e| {
        e.title = "Đặc biệt".into();
    })
    .await;
    save_on(&store, DEVICE_CALENDAR, &id, key, Scope::Following, |e| {
        e.location = Some("Phòng 2".into());
    })
    .await;
    let out = shown(&store, DEVICE_CALENDAR, days("2026-12-15", "2026-12-17")).await;
    let titles: Vec<_> = out.into_iter().map(|(_, title)| title).collect();
    assert_eq!(titles, ["Đặc biệt", "Họp"]);
}

#[tokio::test]
async fn following_with_a_new_pattern_keeps_the_end_and_drops_old_positions() {
    let (_profile, store, id) = series_store("FREQ=DAILY").await;
    let calendar = DEVICE_CALENDAR;
    save_on(
        &store,
        calendar,
        &id,
        "2026-12-19T02:00:00.000Z",
        Scope::This,
        |e| {
            e.title = "Ngoại lệ".into();
        },
    )
    .await;
    store
        .delete_event(
            calendar,
            &id,
            Scope::Following,
            Some("2026-12-21T02:00:00.000Z"),
        )
        .await
        .unwrap();
    save_on(
        &store,
        calendar,
        &id,
        "2026-12-16T02:00:00.000Z",
        Scope::Following,
        |e| {
            e.repeat = Some(Repeat::SolarRule(SolarRule {
                rrule: "FREQ=MONTHLY".into(),
            }));
        },
    )
    .await;
    // "All events" with a new pattern keeps the end too.
    let (_other, all, series) = series_store("FREQ=DAILY").await;
    all.delete_event(
        calendar,
        &series,
        Scope::Following,
        Some("2026-12-21T02:00:00.000Z"),
    )
    .await
    .unwrap();
    save_on(
        &all,
        calendar,
        &series,
        "2026-12-13T02:00:00.000Z",
        Scope::All,
        |e| {
            e.repeat = Some(Repeat::SolarRule(SolarRule {
                rrule: "FREQ=MONTHLY".into(),
            }));
        },
    )
    .await;
    assert_eq!(
        shown(&all, calendar, days("2026-12-13", "2027-06-01"))
            .await
            .len(),
        1
    );
    // Monthly from the 16th: nothing on or after the deleted 21 December.
    let out = shown(&store, calendar, days("2026-12-16", "2027-06-01")).await;
    assert_eq!(out, [("2026-12-16T02:00:00.000Z".into(), "Họp".into())]);
}

#[tokio::test]
async fn following_counts_the_occurrences_left_when_weekdays_move_with_the_date() {
    // 13 December 2026 is a Sunday: the series runs Sunday and Tuesday.
    let (_profile, store, id) = series_store("FREQ=WEEKLY;BYDAY=SU,TU;COUNT=6").await;
    save_on(
        &store,
        DEVICE_CALENDAR,
        &id,
        "2026-12-15T02:00:00.000Z",
        Scope::Following,
        |e| set_when(e, "2026-12-16T02:00:00Z", "2026-12-16T03:00:00Z"),
    )
    .await;
    let out = shown(&store, DEVICE_CALENDAR, days("2026-12-01", "2027-03-01")).await;
    assert_eq!(out.len(), 6, "{out:?}");
}

#[tokio::test]
async fn undo_works_on_an_event_pulled_from_an_account() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let account = AccountId(Uuid::new_v4());
    {
        let db = store.db().unwrap();
        db.execute(
            "INSERT INTO account(id,provider,label,identity,ready) VALUES (?1,'microsoft','Outlook','a',1)",
            [account.to_string()],
        )
        .unwrap();
        sync::install_snapshot(
            &db,
            account,
            RemoteCalendar {
                locator: "primary".into(),
                label: "Calendar".into(),
                writable: true,
                color: None,
            },
            Subscription {
                full: true,
                cursor: None,
                changes: vec![RemoteChange {
                    remote_id: "pulled".into(),
                    version: None,
                    snapshot: Some(Snapshot::new(event("Từ máy chủ"))),
                }],
            },
        )
        .unwrap();
    }
    let calendar = store.calendars(account).await.unwrap()[0].id;
    let id = store.occurrences(calendar, range()).await.unwrap()[0]
        .0
        .event_id
        .clone();
    let (_, undo) = store
        .mutate_undoable(
            calendar,
            EventMutation::Delete {
                event_id: id,
                expected_revision: 1,
                scope: Scope::All,
                instance_key: None,
            },
        )
        .await
        .unwrap();
    store.undo(&undo.unwrap()).await.unwrap();
    assert_eq!(store.occurrences(calendar, range()).await.unwrap().len(), 1);
}

fn contact_input(name: &str, email: &str) -> vietcal_client::ContactInput {
    vietcal_client::ContactInput {
        name: name.into(),
        email: email.into(),
        birthday_month: None,
        birthday_day: None,
        birthday_year: None,
        birthday_calendar: None,
        birthday_leap_month: None,
    }
}

fn names(store: &Store) -> Vec<String> {
    store
        .contacts()
        .unwrap()
        .into_iter()
        .map(|c| c.name)
        .collect()
}

#[tokio::test]
async fn contacts_are_edited_sorted_by_given_name_and_survive_restart() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    for (i, name) in ["Đức", "Bình", "Ân", "Dũng", "Ánh", "An"]
        .iter()
        .enumerate()
    {
        store
            .save_contact(None, &contact_input(name, &format!("c{i}@example.com")))
            .unwrap();
    }
    assert_eq!(names(&store), ["An", "Ánh", "Ân", "Bình", "Dũng", "Đức"]);
    assert_eq!(
        store.save_contact(None, &contact_input("Khác", " C0@Example.com ")),
        Err(StoreError::DuplicateContact)
    );
    assert_eq!(
        store.save_contact(None, &contact_input("Khác", "không-phải-email")),
        Err(StoreError::InvalidContactEmail)
    );

    let an = store.contacts().unwrap().remove(0);
    let mut edited = contact_input("Trần Văn An", &an.email);
    edited.birthday_month = Some(8);
    edited.birthday_day = Some(15);
    edited.birthday_calendar = Some(vietcal_client::BirthdayCalendar::Lunar);
    store.save_contact(Some(&an.id), &edited).unwrap();
    drop(store);

    let store = Store::open(profile.0.clone()).await.unwrap();
    let saved = store
        .contacts()
        .unwrap()
        .into_iter()
        .find(|c| c.id == an.id)
        .unwrap();
    assert_eq!(saved.name, "Trần Văn An");
    assert_eq!(saved.birthday_day, Some(15));
    assert_eq!(
        saved.birthday_calendar,
        Some(vietcal_client::BirthdayCalendar::Lunar)
    );
    store.delete_contact(&an.id).unwrap();
    assert_eq!(store.contacts().unwrap().len(), 5);
}

#[tokio::test]
async fn a_v0_1_3_database_keeps_its_events_and_gains_contacts() {
    // Write an event with the current store, then move it into a v0.1.3 database.
    let source = Profile::new();
    let store = Store::open(source.0.clone()).await.unwrap();
    let input: EventInput = serde_json::from_value(serde_json::json!({
        "calendarId": DEVICE_CALENDAR.to_string(), "title": "Giỗ tổ",
        "when": {"start": "2026-12-14T09:00:00+07:00", "end": "2026-12-14T10:00:00+07:00",
                 "timezone": "Asia/Ho_Chi_Minh"},
        "kind": "event", "busy": true, "guests": [], "resourceIds": [], "reminders": []
    }))
    .unwrap();
    store
        .mutate(DEVICE_CALENDAR, EventMutation::Create(input))
        .await
        .unwrap();
    drop(store);

    let profile = Profile::new();
    std::fs::create_dir_all(&profile.0).unwrap();
    {
        let db = Connection::open(profile.0.join("local-accounts.db")).unwrap();
        db.execute_batch(include_str!("v0_1_3.sql")).unwrap();
        db.execute(
            "ATTACH DATABASE ?1 AS new",
            [source.0.join("local-accounts.db").to_str().unwrap()],
        )
        .unwrap();
        db.execute_batch(
            "INSERT INTO account(id,provider,label,identity,ready)
               SELECT id,provider,label,identity,ready FROM new.account;
             INSERT INTO calendar(id,account,label,locator,writable)
               SELECT id,account,label,locator,writable FROM new.calendar;
             INSERT INTO event(calendar,id,revision,snapshot,deleted)
               SELECT calendar,id,revision,snapshot,deleted FROM new.event;
             INSERT INTO revision SELECT * FROM new.revision;",
        )
        .unwrap();
        assert!(db.prepare("SELECT 1 FROM main.contact").is_err());
    }

    let store = Store::open(profile.0.clone()).await.unwrap();
    let range = Range {
        start: "2026-12-14T00:00:00+07:00".into(),
        end: "2026-12-15T00:00:00+07:00".into(),
    };
    let kept = store.occurrences(DEVICE_CALENDAR, range).await.unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].0.title, "Giỗ tổ");
    store
        .save_contact(None, &contact_input("Lan", "lan@example.com"))
        .unwrap();
    assert_eq!(names(&store), ["Lan"]);
}
