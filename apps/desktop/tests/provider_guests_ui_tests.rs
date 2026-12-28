use chrono::NaiveDate;
use egui_kittest::{Harness, kittest::Queryable};
use vietcal_client::EventInput;
use vietcalendar_desktop::{
    data::{Calendar, CalendarSource, InMemoryFixtureSource, Occurrence},
    fonts::configure_vietnamese_fonts,
    local::{AccountGroup, AccountSyncState, GroupCalendar, ProviderKind},
    theme::{ThemeMode, ThemeTokens},
    widgets::{
        editor::{EventEditorAction, EventEditorState, show_event_editor},
        popovers::{QuickCreateAction, QuickCreateState, show_quick_create_popover},
    },
};

const GUEST_HINT: &str = "Cần lịch Google hoặc Outlook để mời khách.";

#[test]
fn guest_fields_follow_the_selected_calendar_and_retain_drafts() {
    let day = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
    for kind in [
        ProviderKind::Device,
        ProviderKind::Google,
        ProviderKind::Microsoft,
        ProviderKind::Apple,
        ProviderKind::Ics,
    ] {
        let mut source = InMemoryFixtureSource::new(day);
        let calendars = source.list_calendars();
        let calendar = &calendars[0];
        let group = AccountGroup {
            key: "test".into(),
            account: None,
            label: "Lịch thử nghiệm".into(),
            kind,
            state: AccountSyncState::Local,
            last_success: None,
            unsynced: 0,
            calendars: vec![GroupCalendar {
                id: calendar.id.clone(),
                name: calendar.name.clone(),
                writable: kind != ProviderKind::Ics,
                selected: true,
            }],
        };
        let groups = vec![group];
        let mut quick = QuickCreateState::new(
            day,
            540,
            600,
            egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(80.0, 30.0)),
            calendar.id.clone(),
        );
        quick.title = "Meeting".into();
        quick.guest_input = "draft@example.test".into();
        let mut editor = EventEditorState::from_quick_create(&quick);
        let tokens = ThemeTokens::for_mode(ThemeMode::Light);
        let mut init = false;
        let mut saved = false;
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1200.0, 900.0))
            .build_ui(|ui| {
                if !init {
                    configure_vietnamese_fonts(ui.ctx());
                    init = true;
                }
                saved |= matches!(
                    show_event_editor(
                        ui.ctx(),
                        &tokens,
                        &calendars,
                        &groups,
                        &mut source,
                        "",
                        &mut editor,
                    ),
                    EventEditorAction::Save(_)
                );
            });
        harness.run();
        let can_invite = matches!(kind, ProviderKind::Google | ProviderKind::Microsoft);
        assert_eq!(
            harness.query_by_label(GUEST_HINT).is_none(),
            can_invite,
            "{kind:?}"
        );
        assert!(harness.query_by_label("Thêm khách").is_some());
        harness.get_by_label("Kênh nhắc").click();
        harness.run();
        assert_eq!(
            harness.query_by_label("Email").is_some(),
            kind == ProviderKind::Google,
            "{kind:?}"
        );
        if !can_invite {
            harness.key_press(egui::Key::Escape);
            harness.run();
        }
        drop(harness);
        assert!(!saved);
        assert_eq!(editor.guest_query, "draft@example.test");

        let mut init = false;
        let mut quick_saved = false;
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1200.0, 900.0))
            .build_ui(|ui| {
                if !init {
                    configure_vietnamese_fonts(ui.ctx());
                    init = true;
                }
                quick_saved |= matches!(
                    show_quick_create_popover(ui.ctx(), &tokens, &calendars, &groups, &mut quick,),
                    QuickCreateAction::Save
                );
            });
        harness.run();
        assert_eq!(
            harness.query_by_label(GUEST_HINT).is_none(),
            can_invite,
            "{kind:?}"
        );
        harness.key_press(egui::Key::Enter);
        harness.run();
        drop(harness);
        assert_eq!(quick_saved, can_invite, "{kind:?}");
        let guests = quick.to_event_input("Asia/Ho_Chi_Minh").guests;
        if can_invite {
            assert_eq!(guests[0].email, "draft@example.test");
        } else {
            assert_eq!(quick.guest_input, "draft@example.test");
        }
    }
}

const INVALID: &str = "Email khách chưa đúng, ví dụ ten@congty.vn.";

fn group(kind: ProviderKind, calendar: &Calendar) -> Vec<AccountGroup> {
    vec![AccountGroup {
        key: "test".into(),
        account: None,
        label: "Lịch thử nghiệm".into(),
        kind,
        state: AccountSyncState::Local,
        last_success: None,
        unsynced: 0,
        calendars: vec![GroupCalendar {
            id: calendar.id.clone(),
            name: calendar.name.clone(),
            writable: true,
            selected: true,
        }],
    }]
}

/// Run the editor, press Enter in the guest field if asked, then click "Lưu".
fn save_editor(
    editor: &mut EventEditorState,
    groups: &[AccountGroup],
    source: &mut dyn CalendarSource,
    enter: bool,
) -> (Option<EventInput>, Vec<String>) {
    let calendars = InMemoryFixtureSource::new(day()).list_calendars();
    let tokens = ThemeTokens::for_mode(ThemeMode::Light);
    let (mut init, mut saved) = (false, None);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1200.0, 900.0))
        .build_ui(|ui| {
            if !init {
                configure_vietnamese_fonts(ui.ctx());
                init = true;
            }
            if let EventEditorAction::Save(input) =
                show_event_editor(ui.ctx(), &tokens, &calendars, groups, source, "", editor)
            {
                saved = Some(*input);
            }
        });
    harness.run();
    if enter {
        harness.get_by_label("Thêm khách").focus();
        harness.run();
        harness.key_press(egui::Key::Enter);
    } else {
        let label = if harness.query_by_label("Lưu").is_some() {
            "Lưu"
        } else {
            "Lưu và gửi lời mời"
        };
        harness.get_by_label(label).click();
    }
    harness.run();
    let shown = [INVALID, "Bạn là khách mời nên chỉ đổi được nhắc nhở."]
        .into_iter()
        .filter(|text| harness.query_all_by_label(text).next().is_some())
        .map(str::to_owned)
        .collect();
    drop(harness);
    (saved, shown)
}

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()
}

fn draft(calendar: &Calendar, guest: &str) -> QuickCreateState {
    let mut quick = QuickCreateState::new(
        day(),
        540,
        600,
        egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(80.0, 30.0)),
        calendar.id.clone(),
    );
    quick.title = "Meeting".into();
    quick.guest_input = guest.into();
    quick
}

#[test]
fn a_typed_guest_is_saved_or_explained() {
    let mut source = InMemoryFixtureSource::new(day());
    let calendar = source.list_calendars().remove(0);
    for kind in [ProviderKind::Google, ProviderKind::Microsoft] {
        let groups = group(kind, &calendar);
        let mut editor = EventEditorState::from_quick_create(&draft(&calendar, "Lan@Example.test"));
        let (saved, shown) = save_editor(&mut editor, &groups, &mut source, false);
        assert_eq!(saved.unwrap().guests[0].email, "lan@example.test");
        assert!(shown.is_empty());

        let mut editor = EventEditorState::from_quick_create(&draft(&calendar, "lan@example.test"));
        assert!(
            save_editor(&mut editor, &groups, &mut source, true)
                .0
                .is_none()
        );
        assert_eq!(editor.guests.len(), 1);
        assert_eq!(editor.guest_query, "");

        for typed in ["lan", "lan@", "lan@example", "a@x.test, b@x.test"] {
            let mut editor = EventEditorState::from_quick_create(&draft(&calendar, typed));
            let (saved, shown) = save_editor(&mut editor, &groups, &mut source, false);
            assert!(saved.is_none(), "{typed}");
            assert_eq!(shown, [INVALID]);
            assert_eq!(editor.guest_query, typed);
        }

        let mut quick = draft(&calendar, "lan@");
        let tokens = ThemeTokens::for_mode(ThemeMode::Light);
        let calendars = source.list_calendars();
        let (mut init, mut saved) = (false, false);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1200.0, 900.0))
            .build_ui(|ui| {
                if !init {
                    configure_vietnamese_fonts(ui.ctx());
                    init = true;
                }
                saved |= matches!(
                    show_quick_create_popover(ui.ctx(), &tokens, &calendars, &groups, &mut quick),
                    QuickCreateAction::Save
                );
            });
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        assert!(harness.query_by_label(INVALID).is_some());
        drop(harness);
        assert!(!saved);
        assert_eq!(quick.guest_input, "lan@");
    }
}

/// A source where every event is a meeting the user is only invited to.
struct Invited;

impl CalendarSource for Invited {
    fn list_calendars(&self) -> Vec<Calendar> {
        vec![]
    }
    fn list_occurrences(&self, _: NaiveDate, _: NaiveDate) -> Vec<Occurrence> {
        vec![]
    }
    fn provider_meeting(&self, _: &str, _: &str) -> Option<vietcal_store::MeetingDetails> {
        Some(vietcal_store::MeetingDetails {
            guests: vec![],
            attendees: vec![],
            invitation: None,
            editable: false,
        })
    }
}

#[test]
fn a_guest_can_save_only_reminders() {
    let calendar = InMemoryFixtureSource::new(day()).list_calendars().remove(0);
    let mut value =
        serde_json::to_value(draft(&calendar, "").to_event_input("Asia/Ho_Chi_Minh")).unwrap();
    value["id"] = "meeting".into();
    let event: vietcal_client::Event = serde_json::from_value(value).unwrap();
    let groups = group(ProviderKind::Google, &calendar);

    let mut editor = EventEditorState::from_event(&event, None);
    editor.reminders.push(vietcal_client::Reminder {
        channel: vietcal_client::ReminderChannel::InApp,
        minutes_before: 15,
    });
    let (saved, shown) = save_editor(&mut editor, &groups, &mut Invited, false);
    assert_eq!(saved.unwrap().reminders.len(), 1);
    assert!(shown.is_empty());

    editor.title = "Mine now".into();
    let (saved, shown) = save_editor(&mut editor, &groups, &mut Invited, false);
    assert!(saved.is_none());
    assert_eq!(shown.len(), 1);
}
