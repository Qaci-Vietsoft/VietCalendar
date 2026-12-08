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
}
