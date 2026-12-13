//! Local alarm scheduler and native OS notifications with click-to-focus.

use crate::{
    cache::ReminderStore,
    data::{Calendar, CalendarGroup, Occurrence, When, map_occurrence},
};
use chrono::{Duration, Local, NaiveDateTime};
use std::collections::{HashMap, HashSet};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use tokio::{runtime::Handle, sync::watch, task::JoinHandle};
use vietcal_client::{
    Client, Event as ApiEvent, Occurrence as ApiOccurrence, Range, Reminder, ReminderChannel,
};

/// Grace window after an alarm's trigger time so recently synced or briefly missed alarms still fire.
const ALARM_GRACE_MINUTES: i64 = 15;
/// Do not fire reminders for events that ended or started more than 5 minutes ago.
const EVENT_PAST_CUTOFF_MINUTES: i64 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationClick {
    pub event_id: String,
    pub instance_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueAlarm {
    pub key: String,
    pub event_id: String,
    pub instance_key: String,
    pub title: String,
    pub body: String,
    pub trigger_at: NaiveDateTime,
}

/// Computes reminders that are due at `now` and have not yet been marked in `fired_keys`.
///
/// Pure and deterministic for unit testing without relying on wall-clock time.
pub fn compute_due_alarms(
    occurrences: &[Occurrence],
    events_cache: &HashMap<String, ApiEvent>,
    fired_keys: &HashSet<String>,
    now: NaiveDateTime,
) -> Vec<DueAlarm> {
    alarms_for(
        occurrences.iter().map(|occ| {
            let reminders = events_cache
                .get(&occ.event_id)
                .map(|e| e.reminders.as_slice())
                .unwrap_or(&[]);
            (occ, reminders)
        }),
        fired_keys,
        now,
    )
}

fn alarms_for<'a>(
    upcoming: impl IntoIterator<Item = (&'a Occurrence, &'a [Reminder])>,
    fired_keys: &HashSet<String>,
    now: NaiveDateTime,
) -> Vec<DueAlarm> {
    let mut due = Vec::new();
    for (occ, reminders) in upcoming {
        let Some(start_dt) = occurrence_start_local(&occ.when) else {
            continue;
        };
        if start_dt + Duration::minutes(EVENT_PAST_CUTOFF_MINUTES) < now {
            continue;
        }
        for rem in reminders {
            if rem.channel != ReminderChannel::InApp
                || !(0..=vietcal_core::time::MAX_REMINDER_MINUTES).contains(&rem.minutes_before)
            {
                continue;
            }
            let trigger_at = start_dt - Duration::minutes(rem.minutes_before);
            if trigger_at > now || now - trigger_at > Duration::minutes(ALARM_GRACE_MINUTES) {
                continue;
            }
            let key = format!(
                "{}:{}:{}:{}",
                occ.event_id, occ.instance_key, rem.minutes_before, trigger_at
            );
            if fired_keys.contains(&key) {
                continue;
            }
            let time_label = match &occ.when {
                When::AllDay { .. } => "Cả ngày".to_string(),
                When::Timed { start, end } => {
                    format!("{} – {}", start.format("%H:%M"), end.format("%H:%M"))
                }
            };
            let mut body = if rem.minutes_before <= 0 {
                format!("Bắt đầu lúc này · {time_label}")
            } else {
                format!("Trong {} phút nữa · {time_label}", rem.minutes_before)
            };
            if let Some(loc) = occ.location.as_deref().filter(|s| !s.is_empty()) {
                body.push_str(" · ");
                body.push_str(loc);
            }
            due.push(DueAlarm {
                key,
                event_id: occ.event_id.clone(),
                instance_key: occ.instance_key.clone(),
                title: occ.title.clone(),
                body,
                trigger_at,
            });
        }
    }
    due.sort_by_key(|a| a.trigger_at);
    due
}

fn occurrence_start_local(when: &When) -> Option<NaiveDateTime> {
    match when {
        When::Timed { start, .. } => Some(*start),
        When::AllDay { start_date, .. } => start_date.and_hms_opt(9, 0, 0),
    }
}

pub trait NotificationBackend: Send + Sync {
    fn dispatch(
        &self,
        title: &str,
        body: &str,
        event_id: &str,
        instance_key: &str,
        click_tx: mpsc::Sender<NotificationClick>,
        ctx: Option<egui::Context>,
    );
}

/// Native OS notification backend powered by `notify-rust` (WinRT on Windows,
/// UserNotifications on macOS, D-Bus XDG Notifications on Linux).
pub struct OsNotificationBackend;

impl NotificationBackend for OsNotificationBackend {
    fn dispatch(
        &self,
        title: &str,
        body: &str,
        event_id: &str,
        instance_key: &str,
        click_tx: mpsc::Sender<NotificationClick>,
        ctx: Option<egui::Context>,
    ) {
        let title = title.to_string();
        let body = body.to_string();
        let event_id = event_id.to_string();
        let instance_key = instance_key.to_string();

        std::thread::spawn(move || {
            let mut notif = notify_rust::Notification::new();
            notif
                .summary(&title)
                .body(&body)
                .appname("VietCalendar")
                .action("default", "Mở sự kiện");

            let Ok(handle) = notif.show() else {
                return;
            };

            let send_click = move || {
                let _ = click_tx.send(NotificationClick {
                    event_id,
                    instance_key,
                });
                if let Some(ctx) = ctx {
                    ctx.request_repaint();
                }
            };

            use notify_rust::NotificationResponse;
            let _ = handle.wait_for_response(|response: &NotificationResponse| {
                if matches!(
                    response,
                    NotificationResponse::Default | NotificationResponse::Action(_)
                ) {
                    send_click();
                }
            });
        });
    }
}

pub type RecordedNotifications = Arc<Mutex<Vec<(String, String, String, String)>>>;

#[derive(Default)]
pub struct RecordingNotificationBackend {
    pub sent: RecordedNotifications,
}

impl NotificationBackend for RecordingNotificationBackend {
    fn dispatch(
        &self,
        title: &str,
        body: &str,
        event_id: &str,
        instance_key: &str,
        _click_tx: mpsc::Sender<NotificationClick>,
        _ctx: Option<egui::Context>,
    ) {
        self.sent.lock().unwrap().push((
            title.to_string(),
            body.to_string(),
            event_id.to_string(),
            instance_key.to_string(),
        ));
    }
}

pub struct AlarmManager {
    pub enabled: bool,
    fired_keys: HashSet<String>,
    backend: Arc<dyn NotificationBackend>,
    click_tx: mpsc::Sender<NotificationClick>,
    click_rx: mpsc::Receiver<NotificationClick>,
    last_check_at: Option<NaiveDateTime>,
    live: Option<LiveAlarms>,
    local: Option<LocalAlarms>,
}

impl AlarmManager {
    pub fn new(backend: Arc<dyn NotificationBackend>) -> Self {
        let (click_tx, click_rx) = mpsc::channel();
        Self {
            enabled: true,
            fired_keys: HashSet::new(),
            backend,
            click_tx,
            click_rx,
            last_check_at: None,
            live: None,
            local: None,
        }
    }

    pub fn os_default() -> Self {
        Self::new(Arc::new(OsNotificationBackend))
    }

    pub fn start_live(&mut self, rt: &Handle, client: Client, subject: String, ctx: egui::Context) {
        // Old toasts cannot activate events after the account changes (the local worker keeps
        // its own sender, so only reset when it is not running).
        if self.local.is_none() {
            (self.click_tx, self.click_rx) = mpsc::channel();
        }
        let enabled = Arc::new(AtomicBool::new(self.enabled));
        let (snapshot_tx, snapshot_rx) = watch::channel(Vec::new());
        let (calendar_tx, calendar_rx) = watch::channel(Vec::new());
        let dispatch_enabled = enabled.clone();
        let dispatch_rx = snapshot_rx.clone();
        let backend = self.backend.clone();
        let click_tx = self.click_tx.clone();
        let worker = rt.spawn(async move {
            tokio::join!(
                refresh_reminders(client, subject, snapshot_tx, calendar_rx),
                dispatch_reminders(dispatch_rx, dispatch_enabled, backend, click_tx, ctx),
            );
        });
        self.live = Some(LiveAlarms {
            enabled,
            snapshot_rx,
            calendar_tx,
            worker,
        });
    }

    /// Fire reminders of device and linked calendars straight from the local store (no server).
    pub fn start_local(&mut self, rt: &Handle, store: vietcal_store::Store, ctx: egui::Context) {
        let enabled = Arc::new(AtomicBool::new(self.enabled));
        let flag = enabled.clone();
        let backend = self.backend.clone();
        let click_tx = self.click_tx.clone();
        let worker = rt.spawn(async move {
            let mut fired: HashSet<String> = HashSet::new();
            loop {
                if flag.load(Ordering::Relaxed) {
                    let now = chrono::Utc::now();
                    let window_start = now - Duration::minutes(ALARM_GRACE_MINUTES);
                    let window_end = now + Duration::seconds(1);
                    let accounts = store.accounts().await.unwrap_or_default();
                    for account in accounts {
                        for cal in store.calendars(account.id).await.unwrap_or_default() {
                            let due = store
                                .reminders(cal.id, window_start, window_end)
                                .await
                                .unwrap_or_default();
                            for item in due {
                                let occ = &item.occurrence;
                                let key = format!(
                                    "{}:{}:{}",
                                    occ.event_id, occ.instance_key, item.due_at
                                );
                                if !fired.insert(key) {
                                    continue;
                                }
                                let body = match map_occurrence(occ.clone()).map(|o| o.when) {
                                    Some(When::Timed { start, end }) => {
                                        format!(
                                            "{} – {}",
                                            start.format("%H:%M"),
                                            end.format("%H:%M")
                                        )
                                    }
                                    Some(When::AllDay { .. }) => "Cả ngày".to_string(),
                                    None => String::new(),
                                };
                                backend.dispatch(
                                    &occ.title,
                                    &body,
                                    &occ.event_id,
                                    &occ.instance_key,
                                    click_tx.clone(),
                                    Some(ctx.clone()),
                                );
                            }
                        }
                    }
                    if fired.len() > 2000 {
                        fired.clear();
                    }
                }
                tokio::time::sleep(std::time::Duration::from_secs(15)).await;
            }
        });
        self.local = Some(LocalAlarms { enabled, worker });
    }

    pub fn stop_live(&mut self) {
        self.live = None;
        if self.local.is_none() {
            (self.click_tx, self.click_rx) = mpsc::channel();
        }
    }

    pub fn update_enabled(&self) {
        if let Some(live) = &self.live {
            live.enabled.store(self.enabled, Ordering::Relaxed);
        }
        if let Some(local) = &self.local {
            local.enabled.store(self.enabled, Ordering::Relaxed);
        }
    }

    pub fn update_calendars(&self, calendars: &[Calendar]) {
        if let Some(live) = &self.live {
            let owned: Vec<_> = calendars
                .iter()
                .filter(|c| c.group == CalendarGroup::Mine)
                .map(|c| c.id.clone())
                .collect();
            live.calendar_tx.send_if_modified(|current| {
                if *current == owned {
                    return false;
                }
                *current = owned;
                true
            });
        }
    }

    pub fn find_occurrence(&self, click: &NotificationClick) -> Option<Occurrence> {
        self.live
            .as_ref()?
            .snapshot_rx
            .borrow()
            .iter()
            .find(|occ| occ.event_id == click.event_id && occ.instance_key == click.instance_key)
            .cloned()
            .and_then(map_occurrence)
    }

    pub fn check_and_fire(
        &mut self,
        occurrences: &[Occurrence],
        events_cache: &HashMap<String, ApiEvent>,
        now: NaiveDateTime,
        ctx: Option<&egui::Context>,
    ) -> usize {
        if !self.enabled {
            return 0;
        }
        if let Some(prev) = self.last_check_at
            && (now - prev).num_seconds().abs() < 10
        {
            return 0;
        }
        self.last_check_at = Some(now);

        let due = compute_due_alarms(occurrences, events_cache, &self.fired_keys, now);
        let count = due.len();
        for alarm in due {
            self.fired_keys.insert(alarm.key);
            self.backend.dispatch(
                &alarm.title,
                &alarm.body,
                &alarm.event_id,
                &alarm.instance_key,
                self.click_tx.clone(),
                ctx.cloned(),
            );
        }
        count
    }

    pub fn send_test(&self, ctx: Option<&egui::Context>) {
        self.backend.dispatch(
            "VietCalendar — Thử thông báo",
            "Nhắc nhở sự kiện trên máy tính đang hoạt động.",
            "",
            "",
            self.click_tx.clone(),
            ctx.cloned(),
        );
    }

    pub fn poll_clicks(&self) -> Vec<NotificationClick> {
        let mut clicks = Vec::new();
        while let Ok(c) = self.click_rx.try_recv() {
            clicks.push(c);
        }
        clicks
    }

    pub fn click_sender(&self) -> mpsc::Sender<NotificationClick> {
        self.click_tx.clone()
    }
}

struct LocalAlarms {
    enabled: Arc<AtomicBool>,
    worker: JoinHandle<()>,
}

impl Drop for LocalAlarms {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

struct LiveAlarms {
    enabled: Arc<AtomicBool>,
    snapshot_rx: watch::Receiver<Vec<ApiOccurrence>>,
    calendar_tx: watch::Sender<Vec<String>>,
    worker: JoinHandle<()>,
}

impl Drop for LiveAlarms {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

async fn refresh_reminders(
    client: Client,
    subject: String,
    tx: watch::Sender<Vec<ApiOccurrence>>,
    mut calendars: watch::Receiver<Vec<String>>,
) {
    let open_store = || ReminderStore::open_for_subject(&subject).ok();
    if let Some(store) = open_store() {
        tx.send_replace(store.load());
    }
    let mut refresh = tokio::time::interval(std::time::Duration::from_secs(30));
    refresh.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = refresh.tick() => {}
            changed = calendars.changed() => {
                if changed.is_err() { return; }
                refresh.reset();
            }
        }
        let ids = calendars.borrow_and_update().clone();
        if ids.is_empty() {
            continue;
        }
        let now = Local::now();
        let range = Range {
            start: (now - Duration::days(1)).to_rfc3339(),
            end: (now + Duration::days(29)).to_rfc3339(),
        };
        let Ok(items) = client.occurrences(&range, &ids, None).await else {
            continue;
        };
        if calendars.has_changed().unwrap_or(true) {
            continue;
        }
        let upcoming: Vec<_> = items
            .into_iter()
            .filter(|item| {
                item.reminders
                    .iter()
                    .any(|r| r.channel == ReminderChannel::InApp)
            })
            .collect();
        if let Some(store) = open_store() {
            let _ = store.replace(&upcoming);
        }
        tx.send_replace(upcoming);
    }
}

async fn dispatch_reminders(
    mut rx: watch::Receiver<Vec<ApiOccurrence>>,
    enabled: Arc<AtomicBool>,
    backend: Arc<dyn NotificationBackend>,
    click_tx: mpsc::Sender<NotificationClick>,
    ctx: egui::Context,
) {
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(1));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut upcoming = Vec::new();
    let mut fired = HashMap::new();
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            changed = rx.changed() => {
                if changed.is_err() { return; }
                upcoming = rx.borrow_and_update().iter().filter_map(|occ| {
                    Some((map_occurrence(occ.clone())?, occ.reminders.clone()))
                }).collect::<Vec<_>>();
            }
        }
        if !enabled.load(Ordering::Relaxed) {
            continue;
        }
        let now = Local::now().naive_local();
        fired.retain(|_, trigger| now - *trigger <= Duration::minutes(ALARM_GRACE_MINUTES));
        let keys = fired.keys().cloned().collect();
        for alarm in alarms_for(
            upcoming.iter().map(|(occ, rs)| (occ, rs.as_slice())),
            &keys,
            now,
        ) {
            if fired.insert(alarm.key, alarm.trigger_at).is_none() {
                backend.dispatch(
                    &alarm.title,
                    &alarm.body,
                    &alarm.event_id,
                    &alarm.instance_key,
                    click_tx.clone(),
                    Some(ctx.clone()),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{AttendeeAnswer, EventKind};
    use chrono::NaiveDate;
    use vietcal_client::{EventKind as ApiEventKind, Timed, When as ApiWhen};

    fn sample_occ(id: &str, start_h: u32, start_m: u32) -> Occurrence {
        let d = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        Occurrence {
            event_id: id.to_string(),
            instance_key: "2026-12-09T10:00".to_string(),
            calendar_id: "cal-1".to_string(),
            title: "Họp nhóm".to_string(),
            when: When::Timed {
                start: d.and_hms_opt(start_h, start_m, 0).unwrap(),
                end: d.and_hms_opt(start_h + 1, start_m, 0).unwrap(),
            },
            kind: EventKind::Event,
            busy: true,
            is_invited: false,
            answer: AttendeeAnswer::Pending,
            location: Some("Phòng Sen".to_string()),
        }
    }

    fn sample_api_event(id: &str, minutes_before: i64, channel: ReminderChannel) -> ApiEvent {
        ApiEvent {
            id: id.to_string(),
            calendar_id: "cal-1".to_string(),
            title: "Họp nhóm".to_string(),
            when: ApiWhen::Timed(Timed {
                start: "2026-12-09T10:00:00+07:00".to_string(),
                end: "2026-12-09T11:00:00+07:00".to_string(),
                timezone: "Asia/Ho_Chi_Minh".to_string(),
            }),
            kind: ApiEventKind::Event,
            busy: true,
            guests: Vec::new(),
            resource_ids: Vec::new(),
            reminders: vec![Reminder {
                channel,
                minutes_before,
            }],
            repeat: None,
            description: None,
            location: Some("Phòng Sen".to_string()),
            meeting_url: None,
        }
    }

    #[test]
    fn fires_reminder_within_window_and_deduplicates() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        let occs = vec![sample_occ("ev-1", 10, 0)];
        let mut cache = HashMap::new();
        cache.insert(
            "ev-1".to_string(),
            sample_api_event("ev-1", 15, ReminderChannel::InApp),
        );

        // Before 09:45 -> nothing due
        let too_early = d.and_hms_opt(9, 40, 0).unwrap();
        assert!(compute_due_alarms(&occs, &cache, &HashSet::new(), too_early).is_empty());

        // At 09:46 -> due!
        let backend = Arc::new(RecordingNotificationBackend::default());
        let mut mgr = AlarmManager::new(backend.clone());
        let now = d.and_hms_opt(9, 46, 0).unwrap();
        assert_eq!(mgr.check_and_fire(&occs, &cache, now, None), 1);
        assert_eq!(backend.sent.lock().unwrap().len(), 1);
        assert_eq!(backend.sent.lock().unwrap()[0].0, "Họp nhóm");

        // Next check 30s later -> deduplicated
        let later = d.and_hms_opt(9, 46, 30).unwrap();
        assert_eq!(mgr.check_and_fire(&occs, &cache, later, None), 0);
        assert_eq!(backend.sent.lock().unwrap().len(), 1);
    }

    #[test]
    fn ignores_email_only_reminders() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        let occs = vec![sample_occ("ev-2", 10, 0)];
        let mut cache = HashMap::new();
        cache.insert(
            "ev-2".to_string(),
            sample_api_event("ev-2", 10, ReminderChannel::Email),
        );
        let now = d.and_hms_opt(9, 52, 0).unwrap();
        assert!(compute_due_alarms(&occs, &cache, &HashSet::new(), now).is_empty());
    }
    #[tokio::test]
    async fn cached_reminder_dispatches_without_a_window_or_server() {
        let now = Local::now();
        let start = now - Duration::seconds(1);
        let cached = ApiOccurrence {
            answer: None,
            event_id: "cached-event".into(),
            instance_key: "cached-instance".into(),
            calendar_id: "cal-1".into(),
            title: "Họp nhóm".into(),
            when: ApiWhen::Timed(Timed {
                start: start.to_rfc3339(),
                end: (start + Duration::hours(1)).to_rfc3339(),
                timezone: "Asia/Ho_Chi_Minh".into(),
            }),
            kind: ApiEventKind::Event,
            busy: true,
            reminders: vec![Reminder {
                channel: ReminderChannel::InApp,
                minutes_before: 0,
            }],
        };
        let store = ReminderStore::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        store.replace(&[cached]).unwrap();

        let backend = Arc::new(RecordingNotificationBackend::default());
        let (tx, rx) = watch::channel(Vec::new());
        let (click_tx, _click_rx) = mpsc::channel();
        let worker = tokio::spawn(dispatch_reminders(
            rx,
            Arc::new(AtomicBool::new(true)),
            backend.clone(),
            click_tx,
            egui::Context::default(),
        ));
        tx.send_replace(store.load());
        drop(tx);
        worker.await.unwrap();
        let sent = backend.sent.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, "Họp nhóm");
        assert!(sent[0].1.contains(&start.format("%H:%M").to_string()));
        assert_eq!(sent[0].3, "cached-instance");
    }
}
