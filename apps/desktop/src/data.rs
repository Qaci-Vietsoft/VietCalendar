//! Calendar data types, `CalendarSource` trait, in-memory fixture, and `vietcal-client` backend.

use crate::auth::format_client_error;
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime};
use std::sync::mpsc;
use tokio::runtime::Handle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectiveRole {
    None,
    Busy,
    Details,
    Edit,
    Manage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarGroup {
    Mine,
    Other,
}

#[derive(Debug, Clone)]
pub struct Calendar {
    pub id: String,
    pub name: String,
    pub color: String,
    pub group: CalendarGroup,
    pub visible: bool,
    pub effective_role: EffectiveRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Event,
    Focus,
    OutOfOffice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttendeeAnswer {
    Pending,
    Yes,
    No,
    Maybe,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum When {
    /// Inclusive `start_date`, exclusive `end_date_exclusive` (matching RFC 5545 / API contract).
    AllDay {
        start_date: NaiveDate,
        end_date_exclusive: NaiveDate,
    },
    Timed {
        start: NaiveDateTime,
        end: NaiveDateTime,
    },
}

#[derive(Debug, Clone)]
pub struct Occurrence {
    pub event_id: String,
    pub instance_key: String,
    pub calendar_id: String,
    pub title: String,
    pub when: When,
    pub kind: EventKind,
    pub busy: bool,
    pub answer: AttendeeAnswer,
    pub location: Option<String>,
}

impl Occurrence {
    pub fn is_all_day(&self) -> bool {
        matches!(self.when, When::AllDay { .. })
    }

    /// Returns true if this occurrence intersects `[range_start, range_end]` (inclusive dates).
    pub fn intersects_dates(&self, range_start: NaiveDate, range_end: NaiveDate) -> bool {
        match &self.when {
            When::AllDay {
                start_date,
                end_date_exclusive,
            } => *start_date <= range_end && *end_date_exclusive > range_start,
            When::Timed { start, end } => start.date() <= range_end && end.date() >= range_start,
        }
    }

    pub fn intersects_day(&self, day: NaiveDate) -> bool {
        self.intersects_dates(day, day)
    }
}

/// Abstract read-only source of calendars and occurrences.
pub trait CalendarSource {
    fn list_calendars(&self) -> Vec<Calendar>;
    fn list_occurrences(&self, start: NaiveDate, end: NaiveDate) -> Vec<Occurrence>;
    fn ensure_range(&mut self, _start: NaiveDate, _end: NaiveDate, _ctx: &egui::Context) {}
    /// Drain any background fetch updates; returns `true` when the calendar list changed.
    fn poll(&mut self) -> bool {
        false
    }
    fn is_loading(&self) -> bool {
        false
    }
    fn error(&self) -> Option<&str> {
        None
    }
    fn refresh(&mut self, _ctx: &egui::Context) {}
}

enum ClientMsg {
    Calendars(Result<Vec<Calendar>, String>),
    Occurrences {
        range: (NaiveDate, NaiveDate),
        result: Result<Vec<Occurrence>, String>,
    },
}

/// Live `vietcal-client` backed `CalendarSource`.
pub struct VietCalClientSource {
    client: vietcal_client::Client,
    current_user_id: String,
    rt: Handle,
    calendars: Vec<Calendar>,
    occurrences: Vec<Occurrence>,
    loaded_range: Option<(NaiveDate, NaiveDate)>,
    in_flight_range: Option<(NaiveDate, NaiveDate)>,
    loading_calendars: bool,
    loading_occurrences: bool,
    error: Option<String>,
    tx: mpsc::Sender<ClientMsg>,
    rx: mpsc::Receiver<ClientMsg>,
}

impl VietCalClientSource {
    pub fn new(
        client: vietcal_client::Client,
        current_user_id: String,
        rt: Handle,
        ctx: &egui::Context,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut src = Self {
            client,
            current_user_id,
            rt,
            calendars: Vec::new(),
            occurrences: Vec::new(),
            loaded_range: None,
            in_flight_range: None,
            loading_calendars: false,
            loading_occurrences: false,
            error: None,
            tx,
            rx,
        };
        src.fetch_calendars(ctx);
        src
    }

    fn fetch_calendars(&mut self, ctx: &egui::Context) {
        self.loading_calendars = true;
        self.error = None;
        let client = self.client.clone();
        let user_id = self.current_user_id.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .calendars()
                .await
                .map(|cals| {
                    cals.into_iter()
                        .map(|c| map_calendar(c, &user_id))
                        .collect()
                })
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::Calendars(res));
            ctx.request_repaint();
        });
    }

    fn fetch_occurrences(&mut self, start: NaiveDate, end: NaiveDate, ctx: &egui::Context) {
        if self.calendars.is_empty() {
            return;
        }
        self.loading_occurrences = true;
        self.in_flight_range = Some((start, end));
        self.error = None;

        let client = self.client.clone();
        let cal_ids: Vec<String> = self.calendars.iter().map(|c| c.id.clone()).collect();
        let range = vietcal_client::Range {
            start: format!("{start}T00:00:00+07:00"),
            end: format!("{}T00:00:00+07:00", end + Duration::days(1)),
        };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .occurrences(&range, &cal_ids, None)
                .await
                .map(|occs| occs.into_iter().filter_map(map_occurrence).collect())
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::Occurrences {
                range: (start, end),
                result: res,
            });
            ctx.request_repaint();
        });
    }
}

impl CalendarSource for VietCalClientSource {
    fn list_calendars(&self) -> Vec<Calendar> {
        self.calendars.clone()
    }

    fn list_occurrences(&self, start: NaiveDate, end: NaiveDate) -> Vec<Occurrence> {
        self.occurrences
            .iter()
            .filter(|o| o.intersects_dates(start, end))
            .cloned()
            .collect()
    }

    fn ensure_range(&mut self, start: NaiveDate, end: NaiveDate, ctx: &egui::Context) {
        if self.loading_calendars || self.calendars.is_empty() {
            return;
        }
        let already_covered = self
            .loaded_range
            .is_some_and(|(ls, le)| ls <= start && le >= end);
        let already_in_flight = self
            .in_flight_range
            .is_some_and(|(fs, fe)| fs <= start && fe >= end);
        if !already_covered && !already_in_flight && self.error.is_none() {
            self.fetch_occurrences(start, end, ctx);
        }
    }

    fn poll(&mut self) -> bool {
        let mut calendars_changed = false;
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                ClientMsg::Calendars(Ok(cals)) => {
                    self.loading_calendars = false;
                    self.calendars = cals;
                    self.loaded_range = None;
                    self.error = None;
                    calendars_changed = true;
                }
                ClientMsg::Calendars(Err(err)) => {
                    self.loading_calendars = false;
                    self.error = Some(err);
                }
                ClientMsg::Occurrences { range, result } => {
                    self.loading_occurrences = false;
                    if self.in_flight_range == Some(range) {
                        self.in_flight_range = None;
                    }
                    match result {
                        Ok(occs) => {
                            self.occurrences = occs;
                            self.loaded_range = Some(range);
                            self.error = None;
                        }
                        Err(err) => {
                            self.error = Some(err);
                        }
                    }
                }
            }
        }
        calendars_changed
    }

    fn is_loading(&self) -> bool {
        self.loading_calendars || self.loading_occurrences
    }

    fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        self.loaded_range = None;
        self.in_flight_range = None;
        self.error = None;
        if self.calendars.is_empty() {
            self.fetch_calendars(ctx);
        }
    }
}

fn map_calendar(c: vietcal_client::Calendar, current_user_id: &str) -> Calendar {
    let is_mine = c.owner_id == current_user_id && c.resource_id.is_none();
    Calendar {
        id: c.id,
        name: c.name,
        color: c.color,
        group: if is_mine {
            CalendarGroup::Mine
        } else {
            CalendarGroup::Other
        },
        visible: c.resource_id.is_none(),
        effective_role: match c.effective_role {
            vietcal_client::Permission::None => EffectiveRole::None,
            vietcal_client::Permission::Busy => EffectiveRole::Busy,
            vietcal_client::Permission::Details => EffectiveRole::Details,
            vietcal_client::Permission::Edit => EffectiveRole::Edit,
            vietcal_client::Permission::Manage => EffectiveRole::Manage,
        },
    }
}

fn map_occurrence(o: vietcal_client::Occurrence) -> Option<Occurrence> {
    let when = match o.when {
        vietcal_client::When::AllDay(a) => {
            let start_date = NaiveDate::parse_from_str(&a.start_date, "%Y-%m-%d").ok()?;
            let end_date_exclusive = NaiveDate::parse_from_str(&a.end_date, "%Y-%m-%d").ok()?;
            When::AllDay {
                start_date,
                end_date_exclusive,
            }
        }
        vietcal_client::When::Timed(t) => {
            let start = parse_api_datetime(&t.start)?;
            let end = parse_api_datetime(&t.end)?;
            When::Timed { start, end }
        }
    };
    Some(Occurrence {
        event_id: o.event_id,
        instance_key: o.instance_key,
        calendar_id: o.calendar_id,
        title: o.title,
        when,
        kind: match o.kind {
            vietcal_client::EventKind::Event => EventKind::Event,
            vietcal_client::EventKind::Focus => EventKind::Focus,
            vietcal_client::EventKind::OutOfOffice => EventKind::OutOfOffice,
        },
        busy: o.busy,
        answer: match o.answer {
            Some(vietcal_client::Answer::Yes) => AttendeeAnswer::Yes,
            Some(vietcal_client::Answer::No) => AttendeeAnswer::No,
            Some(vietcal_client::Answer::Maybe) => AttendeeAnswer::Maybe,
            Some(vietcal_client::Answer::Pending) | None => AttendeeAnswer::Pending,
        },
        location: None,
    })
}

fn parse_api_datetime(raw: &str) -> Option<NaiveDateTime> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Some(dt.with_timezone(&Local).naive_local());
    }
    NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S").ok()
}

/// In-memory fixture matching `docs/ui-v2/week.html` and `docs/ui-v2/month.html`.
pub struct InMemoryFixtureSource {
    calendars: Vec<Calendar>,
    occurrences: Vec<Occurrence>,
}

impl InMemoryFixtureSource {
    pub fn new(today: NaiveDate) -> Self {
        let calendars = vec![
            Calendar {
                id: "cal-me".into(),
                name: "Nguyễn Minh An".into(),
                color: "#0f6e5c".into(),
                group: CalendarGroup::Mine,
                visible: true,
                effective_role: EffectiveRole::Manage,
            },
            Calendar {
                id: "cal-team".into(),
                name: "Nhóm Sản phẩm".into(),
                color: "#4b55b8".into(),
                group: CalendarGroup::Mine,
                visible: true,
                effective_role: EffectiveRole::Edit,
            },
            Calendar {
                id: "cal-home".into(),
                name: "Gia đình".into(),
                color: "#a8501f".into(),
                group: CalendarGroup::Mine,
                visible: true,
                effective_role: EffectiveRole::Manage,
            },
            Calendar {
                id: "cal-todo".into(),
                name: "Việc cần làm".into(),
                color: "#5d6b1c".into(),
                group: CalendarGroup::Mine,
                visible: true,
                effective_role: EffectiveRole::Manage,
            },
            Calendar {
                id: "cal-hol".into(),
                name: "Ngày lễ Việt Nam".into(),
                color: "#5d6b1c".into(),
                group: CalendarGroup::Other,
                visible: true,
                effective_role: EffectiveRole::Details,
            },
            Calendar {
                id: "cal-room-sen".into(),
                name: "Phòng Sen".into(),
                color: "#1d6a96".into(),
                group: CalendarGroup::Other,
                visible: false,
                effective_role: EffectiveRole::Busy,
            },
        ];

        let mut occurrences = Vec::new();
        let dec9 = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        let dec_monday = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        Self::push_week_events(&mut occurrences, dec_monday, "dec2026");
        Self::push_month_extras(&mut occurrences);

        // If running live on a different date, also populate the current week so views stay rich.
        let current_monday = today - Duration::days(today.weekday().num_days_from_monday() as i64);
        if current_monday != dec_monday && (today - dec9).num_days().abs() > 14 {
            Self::push_week_events(&mut occurrences, current_monday, "cur");
        }

        Self {
            calendars,
            occurrences,
        }
    }

    fn timed(
        id: &str,
        cal: &str,
        title: &str,
        day: NaiveDate,
        start_hm: (u32, u32),
        end_hm: (u32, u32),
        location: Option<&str>,
    ) -> Occurrence {
        let start = NaiveDateTime::new(
            day,
            NaiveTime::from_hms_opt(start_hm.0, start_hm.1, 0).unwrap(),
        );
        let end = NaiveDateTime::new(day, NaiveTime::from_hms_opt(end_hm.0, end_hm.1, 0).unwrap());
        Occurrence {
            event_id: id.into(),
            instance_key: format!("{id}:{day}"),
            calendar_id: cal.into(),
            title: title.into(),
            when: When::Timed { start, end },
            kind: EventKind::Event,
            busy: true,
            answer: AttendeeAnswer::Yes,
            location: location.map(str::to_string),
        }
    }

    fn allday(id: &str, cal: &str, title: &str, start: NaiveDate, days: i64) -> Occurrence {
        Occurrence {
            event_id: id.into(),
            instance_key: format!("{id}:{start}"),
            calendar_id: cal.into(),
            title: title.into(),
            when: When::AllDay {
                start_date: start,
                end_date_exclusive: start + Duration::days(days),
            },
            kind: EventKind::Event,
            busy: false,
            answer: AttendeeAnswer::Yes,
            location: None,
        }
    }

    fn push_week_events(out: &mut Vec<Occurrence>, mon: NaiveDate, prefix: &str) {
        let tue = mon + Duration::days(1);
        let wed = mon + Duration::days(2);
        let thu = mon + Duration::days(3);
        let fri = mon + Duration::days(4);
        let sat = mon + Duration::days(5);
        let sun = mon + Duration::days(6);

        // All-day strip
        out.push(Self::allday(
            &format!("{prefix}-ad1"),
            "cal-home",
            "Cúng mùng 1",
            wed,
            1,
        ));
        out.push(Self::allday(
            &format!("{prefix}-ad2"),
            "cal-team",
            "Hội thảo UX",
            thu,
            2,
        ));
        out.push(Self::allday(
            &format!("{prefix}-ad3"),
            "cal-home",
            "Về quê Nam Định",
            sat,
            2,
        ));

        // Monday
        out.push(Self::timed(
            &format!("{prefix}-m1"),
            "cal-team",
            "Họp giao ban",
            mon,
            (9, 0),
            (10, 0),
            Some("Phòng Sen"),
        ));
        out.push(Self::timed(
            &format!("{prefix}-m2"),
            "cal-me",
            "Duyệt thiết kế",
            mon,
            (14, 0),
            (15, 30),
            None,
        ));

        // Tuesday
        out.push(Self::timed(
            &format!("{prefix}-t1"),
            "cal-team",
            "Lập kế hoạch quý",
            tue,
            (10, 0),
            (11, 30),
            Some("Phòng Sen"),
        ));
        out.push(Self::timed(
            &format!("{prefix}-t2"),
            "cal-home",
            "Ăn trưa với Chi",
            tue,
            (12, 0),
            (13, 0),
            Some("Phố Huế"),
        ));

        // Wednesday (today in mockup: 09/12/2026)
        out.push(Self::timed(
            &format!("{prefix}-w1"),
            "cal-team",
            "Họp nhanh",
            wed,
            (9, 0),
            (9, 30),
            None,
        ));
        out.push(Self::timed(
            &format!("{prefix}-w2"),
            "cal-team",
            "Demo sprint",
            wed,
            (10, 0),
            (11, 0),
            Some("Google Meet"),
        ));
        out.push(Self::timed(
            &format!("{prefix}-w3"),
            "cal-me",
            "Gọi đối tác An Phát",
            wed,
            (15, 0),
            (16, 0),
            None,
        ));

        // Thursday
        out.push(Self::timed(
            &format!("{prefix}-th1"),
            "cal-me",
            "Phỏng vấn ứng viên",
            thu,
            (8, 30),
            (10, 0),
            Some("Phòng Sen"),
        ));
        out.push(Self::timed(
            &format!("{prefix}-th2"),
            "cal-me",
            "Thời gian tập trung",
            thu,
            (14, 0),
            (17, 0),
            None,
        ));

        // Friday (with overlapping events!)
        out.push(Self::timed(
            &format!("{prefix}-f1"),
            "cal-team",
            "Họp giao ban",
            fri,
            (9, 0),
            (10, 0),
            None,
        ));
        out.push(Self::timed(
            &format!("{prefix}-f2"),
            "cal-me",
            "Rà soát ngân sách",
            fri,
            (10, 0),
            (11, 0),
            None,
        ));
        out.push(Self::timed(
            &format!("{prefix}-f3"),
            "cal-me",
            "Hỗ trợ khách hàng",
            fri,
            (10, 30),
            (11, 30),
            None,
        ));
        out.push(Self::timed(
            &format!("{prefix}-f4"),
            "cal-home",
            "Đón con",
            fri,
            (17, 30),
            (18, 30),
            None,
        ));

        // Saturday & Sunday
        out.push(Self::timed(
            &format!("{prefix}-s1"),
            "cal-home",
            "Lớp bơi của Bống",
            sat,
            (8, 0),
            (9, 30),
            None,
        ));
        out.push(Self::timed(
            &format!("{prefix}-su1"),
            "cal-home",
            "Ăn tối cả nhà",
            sun,
            (18, 0),
            (20, 0),
            None,
        ));
    }

    fn push_month_extras(out: &mut Vec<Occurrence>) {
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();

        // Early Dec 2026
        out.push(Self::timed(
            "dec-30",
            "cal-team",
            "Họp giao ban",
            d(2026, 11, 30),
            (9, 0),
            (10, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-1a",
            "cal-me",
            "Duyệt thiết kế",
            d(2026, 12, 1),
            (10, 0),
            (11, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-1b",
            "cal-team",
            "Lập kế hoạch quý",
            d(2026, 12, 1),
            (14, 0),
            (15, 30),
            None,
        ));
        out.push(Self::timed(
            "dec-2",
            "cal-me",
            "Gọi khách hàng",
            d(2026, 12, 2),
            (14, 0),
            (15, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-3",
            "cal-home",
            "Ăn trưa với Chi",
            d(2026, 12, 3),
            (12, 0),
            (13, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-4a",
            "cal-team",
            "Demo sprint",
            d(2026, 12, 4),
            (10, 0),
            (11, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-4b",
            "cal-me",
            "Thời gian tập trung",
            d(2026, 12, 4),
            (14, 0),
            (16, 0),
            None,
        ));

        // Extra items on Fri Dec 11 to trigger "+N mục khác" in Month view
        out.push(Self::timed(
            "dec-11-extra1",
            "cal-todo",
            "Gửi báo cáo tuần",
            d(2026, 12, 11),
            (15, 0),
            (15, 30),
            None,
        ));
        out.push(Self::timed(
            "dec-11-extra2",
            "cal-room-sen",
            "Đặt phòng Sen",
            d(2026, 12, 11),
            (16, 0),
            (17, 0),
            None,
        ));

        // Mid & Late Dec 2026
        for day in [14, 21, 28] {
            out.push(Self::timed(
                &format!("dec-gb-{day}"),
                "cal-team",
                "Họp giao ban",
                d(2026, 12, day),
                (9, 0),
                (10, 0),
                None,
            ));
        }
        out.push(Self::timed(
            "dec-16",
            "cal-team",
            "Demo sprint",
            d(2026, 12, 16),
            (10, 0),
            (11, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-18a",
            "cal-team",
            "Họp giao ban",
            d(2026, 12, 18),
            (9, 0),
            (10, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-18b",
            "cal-team",
            "Tiệc cuối năm",
            d(2026, 12, 18),
            (18, 30),
            (21, 0),
            Some("Quận 1"),
        ));
        out.push(Self::allday(
            "dec-23",
            "cal-home",
            "Cúng rằm",
            d(2026, 12, 23),
            1,
        ));
        out.push(Self::allday(
            "dec-25",
            "cal-me",
            "Liên hoan Giáng sinh",
            d(2026, 12, 25),
            1,
        ));
        out.push(Self::allday(
            "dec-31",
            "cal-team",
            "Chốt sổ năm",
            d(2026, 12, 31),
            1,
        ));
        out.push(Self::allday(
            "jan-1",
            "cal-hol",
            "Tết Dương lịch",
            d(2027, 1, 1),
            1,
        ));
    }
}

impl CalendarSource for InMemoryFixtureSource {
    fn list_calendars(&self) -> Vec<Calendar> {
        self.calendars.clone()
    }

    fn list_occurrences(&self, start: NaiveDate, end: NaiveDate) -> Vec<Occurrence> {
        self.occurrences
            .iter()
            .filter(|o| o.intersects_dates(start, end))
            .cloned()
            .collect()
    }
}
