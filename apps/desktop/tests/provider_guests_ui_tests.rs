use chrono::NaiveDate;
use egui_kittest::{Harness, kittest::Queryable};
use vietcalendar_desktop::{
    data::{CalendarSource, InMemoryFixtureSource},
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
        if !can_invite {
            harness.key_press(egui::Key::Enter);
            harness.run();
        }
        drop(harness);
        assert!(!quick_saved);
        assert_eq!(quick.guest_input, "draft@example.test");
    }
}
