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
