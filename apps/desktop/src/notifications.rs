//! Local alarm scheduler and native OS notifications with click-to-focus.

use crate::data::{Occurrence, When};
use chrono::{Duration, NaiveDateTime};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, mpsc};
use vietcal_client::{Event as ApiEvent, Reminder, ReminderChannel};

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
    let mut due = Vec::new();
    for occ in occurrences {
        let Some(start_dt) = occurrence_start_local(&occ.when) else {
            continue;
        };
        if start_dt + Duration::minutes(EVENT_PAST_CUTOFF_MINUTES) < now {
            continue;
        }
        let reminders: &[Reminder] = events_cache
            .get(&occ.event_id)
            .map(|e| e.reminders.as_slice())
            .unwrap_or(&[]);
        for rem in reminders {
            if rem.channel != ReminderChannel::InApp {
                continue;
            }
            let trigger_at = start_dt - Duration::minutes(rem.minutes_before.max(0));
            if trigger_at > now || now - trigger_at > Duration::minutes(ALARM_GRACE_MINUTES) {
                continue;
            }
            let key = format!(
                "{}:{}:{}",
                occ.event_id, occ.instance_key, rem.minutes_before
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

            #[cfg(target_os = "windows")]
            {
                use notify_rust::NotificationResponse;
                let _ = handle.wait_for_response(|resp: &NotificationResponse| match resp {
                    NotificationResponse::Default | NotificationResponse::Action(_) => send_click(),
                    _ => {}
                });
            }
            #[cfg(not(target_os = "windows"))]
            {
                handle.wait_for_action(|action| {
                    if action != "__closed" {
                        send_click();
                    }
                });
            }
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
        }
    }

    pub fn os_default() -> Self {
        Self::new(Arc::new(OsNotificationBackend))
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
}
