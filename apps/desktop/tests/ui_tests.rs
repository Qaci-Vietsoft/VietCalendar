use chrono::{NaiveDate, NaiveTime};
use egui_kittest::{Harness, kittest::Queryable};
use vietcalendar_desktop::VietCalendarApp;
use vietcalendar_desktop::lunar::LunarDisplayMode;
use vietcalendar_desktop::theme::ThemeMode;
use vietcalendar_desktop::views::CalendarView;

fn test_app() -> VietCalendarApp {
    VietCalendarApp::new(
        NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
        NaiveTime::from_hms_opt(10, 20, 0).unwrap(),
    )
}

#[test]
fn view_switching_via_dropdown_and_shortcuts() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());

    assert_eq!(harness.state().view, CalendarView::Week);

    // Open view dropdown and switch to Tháng
    harness.get_by_label("Tuần").click();
    harness.run();
    harness.get_by_label("Tháng").click();
    harness.run();
    assert_eq!(harness.state().view, CalendarView::Month);

    // Switch via dropdown to Ngày
    harness.get_by_label("Tháng").click();
    harness.run();
    harness.get_by_label("Ngày").click();
    harness.run();
    assert_eq!(harness.state().view, CalendarView::Day);

    // Switch via keyboard shortcuts: A -> Agenda, Y -> Year, W -> Week
    harness.key_press(egui::Key::A);
    harness.run();
    assert_eq!(harness.state().view, CalendarView::Agenda);

    harness.key_press(egui::Key::Y);
    harness.run();
    assert_eq!(harness.state().view, CalendarView::Year);

    harness.key_press(egui::Key::W);
    harness.run();
    assert_eq!(harness.state().view, CalendarView::Week);
}

#[test]
fn theme_toggle_via_settings_menu() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());

    assert_eq!(harness.state().theme_mode, ThemeMode::Light);

    // Settings icon button has tooltip "Cài đặt" -> AccessKit label/description
    // Let's toggle via keyboard or find button by tooltip
    harness.get_by_label("Cài đặt").click();
    harness.run();
    harness.get_by_label("Chuyển sang chế độ Tối").click();
    harness.run();
    assert_eq!(harness.state().theme_mode, ThemeMode::Dark);

    harness.get_by_label("Cài đặt").click();
    harness.run();
    harness.get_by_label("Chuyển sang chế độ Sáng").click();
    harness.run();
    assert_eq!(harness.state().theme_mode, ThemeMode::Light);
}

#[test]
fn lunar_label_toggle_via_button_and_l_shortcut() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());

    assert_eq!(harness.state().lunar_mode, LunarDisplayMode::Mung1AndRam);

    // Toggle off with L shortcut
    harness.key_press(egui::Key::L);
    harness.run();
    assert_eq!(harness.state().lunar_mode, LunarDisplayMode::Hidden);

    // Toggle back on with L shortcut
    harness.key_press(egui::Key::L);
    harness.run();
    assert_eq!(harness.state().lunar_mode, LunarDisplayMode::Mung1AndRam);

    // Toggle off via Moon button
    harness.get_by_label("Bật/tắt lịch âm (L)").click();
    harness.run();
    assert_eq!(harness.state().lunar_mode, LunarDisplayMode::Hidden);
}

#[test]
fn quick_create_via_shortcut_and_enter_and_undo() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());

    let dec9 = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
    let initial_count = harness.state().occurrence_count(dec9, dec9);

    // Press C to open Quick-create popover (auto-focused on title)
    harness.key_press(egui::Key::C);
    harness.run();
    assert!(harness.state().has_quick_create());

    // Esc cancels without creating
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!harness.state().has_quick_create());
    assert_eq!(harness.state().occurrence_count(dec9, dec9), initial_count);

    // Open again, type Vietnamese title into auto-focused field, press Enter to save
    harness.key_press(egui::Key::C);
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("Họp kế hoạch Tết".to_string()));
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();

    assert!(!harness.state().has_quick_create());
    assert_eq!(
        harness.state().occurrence_count(dec9, dec9),
        initial_count + 1
    );
    assert_eq!(harness.state().undo_count(), 1);

    // Undo via "Hoàn tác" button in snackbar
    harness.get_by_label("Hoàn tác").click();
    harness.run();
    assert_eq!(harness.state().occurrence_count(dec9, dec9), initial_count);
    assert_eq!(harness.state().undo_count(), 0);
}

#[test]
fn editor_save_recurring_event_with_scope_dialog() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());

    // Click recurring event "Họp giao ban" to open event popover
    harness
        .get_all_by_label("Họp giao ban")
        .next()
        .unwrap()
        .click();
    harness.run();
    assert!(harness.state().has_event_popover());

    // Click Edit ("Sửa") to open full Event Editor
    harness.get_by_label("Sửa").click();
    harness.run();
    assert!(harness.state().has_event_editor());

    // Update title (auto-focused) and save -> triggers Scope dialog for recurring event
    harness
        .input_mut()
        .events
        .push(egui::Event::Text(" (Cập nhật)".to_string()));
    harness.run();
    harness.get_by_label("Lưu").click();
    harness.run();
    assert!(harness.state().has_scope_dialog());

    // Pick "Sự kiện này và các sự kiện sau" and confirm
    harness
        .get_by_label("Sự kiện này và các sự kiện sau")
        .click();
    harness.run();
    harness.get_by_label("Xác nhận").click();
    harness.run();

    assert!(!harness.state().has_scope_dialog());
    assert!(!harness.state().has_event_editor());
    assert_eq!(harness.state().undo_count(), 1);
    assert!(harness.query_by_label("Họp giao ban (Cập nhật)").is_some());
}

#[test]
fn drag_and_resize_snap_15_min_and_undo() {
    use vietcalendar_desktop::views::time_grid::{snap_15, snap_15_floor};

    assert_eq!(snap_15(52.0), 45);
    assert_eq!(snap_15(55.0), 60);
    assert_eq!(snap_15_floor(29.0), 15);
    assert_eq!(snap_15_floor(0.0), 0);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());

    // Find "Demo sprint" (Wed Dec 9, 10:00 - 11:00) and drag it down by 48px (1 hour)
    let rect = harness.get_by_label("Demo sprint").rect();
    let start_pos = rect.center();
    let end_pos = egui::pos2(start_pos.x, start_pos.y + 48.0);
    harness.input_mut().events.extend([
        egui::Event::PointerMoved(start_pos),
        egui::Event::PointerButton {
            pos: start_pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(end_pos));
    harness.run();
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: end_pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();

    assert_eq!(harness.state().undo_count(), 1);

    // Undo with Ctrl/Cmd+Z
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();
    assert_eq!(harness.state().undo_count(), 0);
}

#[test]
fn shortcuts_manual_and_first_run_tour() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());

    let start_date = harness.state().anchor_date;

    // Navigation shortcuts: n/p and j/k
    harness.key_press(egui::Key::N);
    harness.run();
    assert_eq!(
        harness.state().anchor_date,
        start_date + chrono::Duration::days(7)
    );
    harness.key_press(egui::Key::P);
    harness.run();
    assert_eq!(harness.state().anchor_date, start_date);

    harness.key_press(egui::Key::J);
    harness.run();
    assert_eq!(
        harness.state().anchor_date,
        start_date + chrono::Duration::days(7)
    );
    harness.key_press(egui::Key::K);
    harness.run();
    assert_eq!(harness.state().anchor_date, start_date);

    // '?' opens Shortcuts dialog, Esc closes
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("?".to_string()));
    harness.run();
    assert!(harness.state().shortcuts_open);
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!harness.state().shortcuts_open);

    // Help menu -> Offline Vietnamese Manual -> search "âm lịch"
    harness.get_by_label("Trợ giúp (?)").click();
    harness.run();
    harness.get_by_label("Hướng dẫn sử dụng").click();
    harness.run();
    assert!(harness.state().manual.open);
    harness.get_by_label("Tìm:").type_text("âm lịch");
    harness.run();
    harness.get_by_label("Lịch âm và ngày lễ").click();
    harness.run();
    assert_eq!(harness.state().manual.slug, "lich-am");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!harness.state().manual.open);

    // Help menu -> First-run Tour (4 steps)
    harness.get_by_label("Trợ giúp (?)").click();
    harness.run();
    harness.get_by_label("Xem lại giới thiệu").click();
    harness.run();
    assert!(harness.state().tour.open);
    assert_eq!(harness.state().tour.step, 0);
    harness.get_by_label("Tiếp").click();
    harness.run();
    assert_eq!(harness.state().tour.step, 1);
    harness.get_by_label("Tiếp").click();
    harness.run();
    assert_eq!(harness.state().tour.step, 2);
    harness.get_by_label("Tiếp").click();
    harness.run();
    assert_eq!(harness.state().tour.step, 3);
    harness.get_by_label("Xong").click();
    harness.run();
    assert!(!harness.state().tour.open);
}

#[test]
#[ignore = "requires GPU/Vulkan/GL adapter; run locally to regenerate apps/desktop/screenshots/*.png"]
fn generate_ui_v2_screenshots() {
    let out_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("screenshots");
    std::fs::create_dir_all(&out_dir).expect("create screenshots dir");

    let cases = [
        ("week-light.png", CalendarView::Week, ThemeMode::Light),
        ("week-dark.png", CalendarView::Week, ThemeMode::Dark),
        ("month-light.png", CalendarView::Month, ThemeMode::Light),
        ("month-dark.png", CalendarView::Month, ThemeMode::Dark),
    ];

    for (filename, view, theme) in cases {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .build_eframe(move |_cc| {
                let mut app = test_app();
                app.view = view;
                app.theme_mode = theme;
                app
            });
        harness.run();
        harness.run();
        let img = harness.render().expect("render wgpu screenshot");
        img.save(out_dir.join(filename))
            .expect("save screenshot png");
    }

    // D2 quick-create screenshot
    let mut qc_harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    qc_harness.key_press(egui::Key::C);
    qc_harness.run();
    qc_harness
        .input_mut()
        .events
        .push(egui::Event::Text("Họp kế hoạch Tết".to_string()));
    qc_harness.run();
    let img = qc_harness.render().expect("render quick-create screenshot");
    img.save(out_dir.join("quick-create-light.png"))
        .expect("save quick-create-light.png");
}
