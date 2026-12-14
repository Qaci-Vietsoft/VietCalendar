use chrono::{Datelike, NaiveDate, NaiveTime};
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

// OpenSpec Scenario (calendar-events): Điều hướng lịch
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

// OpenSpec Scenario (lunar-holidays): Toggle lunar display on and off
#[test]
fn lunar_label_toggle_via_button_and_l_shortcut() {
    let dir = std::env::temp_dir().join(format!("vietcal-ui-lunar-persist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| {
            let mut app = test_app();
            app.set_prefs_dir(dir.clone());
            app
        });

    // Default ON: shows lunar dates for every day
    assert_eq!(harness.state().lunar_mode, LunarDisplayMode::EveryDay);
    assert!(
        harness.query_by_label_contains("âm lịch").is_some(),
        "period title should include lunar month when lunar is ON"
    );

    // Toggle off with L shortcut
    harness.key_press(egui::Key::L);
    harness.run();
    assert_eq!(harness.state().lunar_mode, LunarDisplayMode::Hidden);
    assert!(
        harness.query_by_label_contains("âm lịch").is_none(),
        "period title should hide lunar month when lunar is OFF"
    );

    // Persistence: a new app pointing at the same prefs dir loads Hidden
    {
        let mut reloaded = test_app();
        reloaded.set_prefs_dir(dir.clone());
        assert_eq!(reloaded.lunar_mode, LunarDisplayMode::Hidden);
    }

    // Toggle back on with L shortcut -> EveryDay
    harness.key_press(egui::Key::L);
    harness.run();
    assert_eq!(harness.state().lunar_mode, LunarDisplayMode::EveryDay);

    // Toggle off via Moon button
    harness.get_by_label("Bật/tắt lịch âm (L)").click();
    harness.run();
    assert_eq!(harness.state().lunar_mode, LunarDisplayMode::Hidden);

    // Toggle back on via Moon button -> EveryDay
    harness.get_by_label("Bật/tắt lịch âm (L)").click();
    harness.run();
    assert_eq!(harness.state().lunar_mode, LunarDisplayMode::EveryDay);

    // Verify persistence reloaded as EveryDay
    {
        let mut reloaded = test_app();
        reloaded.set_prefs_dir(dir.clone());
        assert_eq!(reloaded.lunar_mode, LunarDisplayMode::EveryDay);
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lunar_toggle_applies_across_month_week_day_and_year_views() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());

    for view in [
        CalendarView::Month,
        CalendarView::Week,
        CalendarView::Day,
        CalendarView::Year,
        CalendarView::Agenda,
    ] {
        harness.state_mut().view = view;
        harness.state_mut().lunar_mode = LunarDisplayMode::EveryDay;
        harness.run();
        assert_eq!(harness.state().lunar_mode, LunarDisplayMode::EveryDay);

        harness.get_by_label("Bật/tắt lịch âm (L)").click();
        harness.run();
        assert_eq!(harness.state().lunar_mode, LunarDisplayMode::Hidden);

        harness.get_by_label("Bật/tắt lịch âm (L)").click();
        harness.run();
        assert_eq!(harness.state().lunar_mode, LunarDisplayMode::EveryDay);
    }
}

// OpenSpec Scenario (egui-desktop-client): Navigate via sidebar mini calendar
#[test]
fn sidebar_mini_calendar_navigation_preserves_view_mode() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());

    let dec9 = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
    assert_eq!(harness.state().anchor_date, dec9);
    assert_eq!(harness.state().mini_month_date, dec9);

    // Switch to Month view and click a date in the mini calendar -> stays in Month view
    harness.state_mut().view = CalendarView::Month;
    harness.run();

    harness.get_by_label("Ngày 23/12/2026").click();
    harness.run();
    assert_eq!(
        harness.state().anchor_date,
        NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()
    );
    assert_eq!(harness.state().view, CalendarView::Month);

    // Browse next month with › without changing anchor_date yet
    harness.get_by_label("Tháng sau").click();
    harness.run();
    assert_eq!(harness.state().mini_month_date.year(), 2027);
    assert_eq!(harness.state().mini_month_date.month(), 1);
    assert_eq!(
        harness.state().anchor_date,
        NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()
    );

    // Switch to Week view and click a date in January 2027 -> navigates & stays in Week view
    harness.state_mut().view = CalendarView::Week;
    harness.run();
    harness.get_by_label("Ngày 15/01/2027").click();
    harness.run();
    assert_eq!(
        harness.state().anchor_date,
        NaiveDate::from_ymd_opt(2027, 1, 15).unwrap()
    );
    assert_eq!(harness.state().view, CalendarView::Week);

    // Browse previous month with ‹ and click a date in Day view -> stays in Day view
    harness.state_mut().view = CalendarView::Day;
    harness.run();
    harness.get_by_label("Tháng trước").click();
    harness.run();
    assert_eq!(harness.state().mini_month_date.year(), 2026);
    assert_eq!(harness.state().mini_month_date.month(), 12);

    harness.get_by_label("Ngày 01/12/2026").click();
    harness.run();
    assert_eq!(
        harness.state().anchor_date,
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
    );
    assert_eq!(harness.state().view, CalendarView::Day);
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
fn guest_autocomplete_vietnamese_no_diacritics_and_save() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.run();

    // Open Quick-create -> Thêm tùy chọn -> Editor
    harness.key_press(egui::Key::C);
    harness.run();
    harness.get_by_label("Thêm tùy chọn").click();
    harness.run();
    harness.run();

    // Type Vietnamese name without diacritics: "tran ha" -> matches "Trần Thu Hà"
    let guest_input = harness.get_by_label("Thêm khách");
    guest_input.click();
    harness.run();
    harness.get_by_label("Thêm khách").type_text("tran ha");
    harness.run();
    harness
        .get_by_label("Trần Thu Hà · ha@vietcalendar.local")
        .click();
    harness.run();

    // Guest chip added
    assert!(harness.query_by_label("Trần Thu Hà").is_some());
}

// OpenSpec Scenario (invitations-rsvp): Áp dụng giờ được đề xuất
#[test]
fn rsvp_propose_time_organizer_view_and_invitation_list() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.run();

    // Open Bell invitation list
    harness.get_by_label("Thông báo & Lời mời").click();
    harness.run();
    assert!(harness.query_by_label("Lời mời & Thông báo").is_some());
    assert!(harness.query_by_label("Mở lời mời: Demo sprint").is_some());

    // Click "Mở lời mời: Demo sprint" in invitation list -> opens EventPopover with organizer/guest responses + RSVP footer
    harness.get_by_label("Mở lời mời: Demo sprint").click();
    harness.run();
    assert!(harness.query_by_label("3 khách · 2 đồng ý").is_some());
    assert!(harness.query_by_label("Bạn tham gia?").is_some());

    // Enter note and click "Có thể"
    harness.get_by_label("Ghi chú trả lời").click();
    harness.run();
    harness
        .get_by_label("Ghi chú trả lời")
        .type_text("Mình tham gia trễ 10 phút");
    harness.run();
    harness.get_all_by_label("Có thể").last().unwrap().click();
    harness.run();
    harness.run();
    assert!(harness.query_all_by_label("Đã trả lời: Có thể").count() >= 1);

    // Propose another time
    harness.get_by_label("Đề xuất giờ khác").click();
    harness.run();
    harness.get_by_label("Gửi").click();
    harness.run();
    harness.run();
    assert!(
        harness
            .query_all_by_label("Đã gửi đề xuất thời gian khác.")
            .count()
            >= 1
    );
}

#[test]
fn pending_stranger_invitation_approval_and_trust() {
    let mut source = vietcalendar_desktop::data::InMemoryFixtureSource::new(
        NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
    );
    source.push_pending_invitation(vietcal_client::PendingInvitation {
        event_id: "stranger-ev-1".into(),
        title: "Họp từ người lạ".into(),
        when: vietcal_client::When::Timed(vietcal_client::Timed {
            start: "2026-12-09T14:00:00+07:00".into(),
            end: "2026-12-09T15:00:00+07:00".into(),
            timezone: "Asia/Ho_Chi_Minh".into(),
        }),
        location: None,
        organizer_email: "stranger@external.example".into(),
        organizer_name: "Người Lạ".into(),
        approval_status: "pending".into(),
    });
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            VietCalendarApp::with_source(
                NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
                NaiveTime::from_hms_opt(10, 20, 0).unwrap(),
                Box::new(source),
            )
        });
    harness.run();

    // Pending invitation is NOT on calendar grid yet, but banner is visible
    assert!(harness.query_by_label("Xem & duyệt").is_some());
    harness.get_by_label("Xem & duyệt").click();
    harness.run();

    assert!(harness.query_by_label("Họp từ người lạ").is_some());
    assert!(
        harness
            .query_by_label("Luôn tin cậy người gửi này")
            .is_some()
    );
    harness.get_by_label("Luôn tin cậy người gửi này").click();
    harness.run();
    harness.get_by_label("Duyệt").click();
    harness.run();

    // Pending banner disappears and event appears
    assert!(harness.query_by_label("Xem & duyệt").is_none());
    assert!(harness.query_all_by_label("Họp từ người lạ").count() >= 1);
}

// OpenSpec Scenario (availability): So sánh quyền xem chi tiết, rảnh/bận và không có quyền
#[test]
fn tim_nguoi_overlay_details_and_busy() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.run();

    // Search "tran ha" without diacritics and add Trần Thu Hà (details access)
    harness.get_by_label("Tìm người").click();
    harness.run();
    harness.get_by_label("Tìm người").type_text("tran ha");
    harness.run();
    harness.get_by_label("Trần Thu Hà · Sản phẩm").click();
    harness.run();
    assert_eq!(harness.state().followed_people.len(), 1);
    assert!(harness.query_by_label("Họp khách hàng").is_some());

    // Search "minh" and add Lê Quang Minh (busy-only access)
    harness.get_by_label("Tìm người").click();
    harness.run();
    harness.get_by_label("Tìm người").type_text("minh");
    harness.run();
    harness.get_by_label("Lê Quang Minh · Kỹ thuật").click();
    harness.run();
    assert_eq!(harness.state().followed_people.len(), 2);
    assert!(harness.query_by_label("Lê Quang Minh · Bận").is_some());

    // Remove Lê Quang Minh
    harness.get_by_label("Bỏ Lê Quang Minh").click();
    harness.run();
    assert_eq!(harness.state().followed_people.len(), 1);
}

// OpenSpec Scenario (resources-rooms): Đặt trùng và đặt liền kề
#[test]
fn room_picker_shows_conflict_when_overlapping() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.run();

    // Open Quick-create -> Thêm tùy chọn -> Editor at 10:00–11:00 (overlaps Demo sprint in Phòng Sen)
    harness.key_press(egui::Key::C);
    harness.run();
    harness.get_by_label("Thêm tùy chọn").click();
    harness.run();
    harness.run();

    if let Some(ed) = &mut harness.state_mut().event_editor {
        ed.start_time = "10:00".to_string();
        ed.end_time = "11:00".to_string();
    }
    harness.get_by_label("+ Chọn phòng").click();
    harness.run();
    harness.run();
    assert!(
        harness
            .state()
            .event_editor
            .as_ref()
            .unwrap()
            .room_picker_open,
        "room_picker_open should be true"
    );

    harness.get_by_label("Phòng Sen").click();
    harness.run();
    harness.run();

    assert!(
        harness
            .query_by_label("Cảnh báo trùng phòng: Phòng Sen đang bận trong khung giờ này.")
            .is_some()
    );
}

// OpenSpec Scenario (calendar-events): Xuất rồi nhập sự kiện được hỗ trợ
#[test]
fn ics_export_and_import_round_trip() {
    let temp_dir = std::env::temp_dir();
    let ics_path = temp_dir.join(format!("vietcal-d3-roundtrip-{}.ics", std::process::id()));
    let _ = std::fs::remove_file(&ics_path);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.run();

    // Open Settings -> Nhập / xuất .ics
    harness.get_by_label("Cài đặt").click();
    harness.run();
    harness.get_by_label("Nhập / xuất .ics").click();
    harness.run();
    assert!(harness.state().ics_dialog.open);

    // Export default calendar ("Nguyễn Minh An") to temp_path
    harness.state_mut().ics_dialog.pending_export_path = Some(ics_path.clone());
    harness.get_by_label("Xuất .ics").click();
    harness.run();
    harness.run();

    let exported = std::fs::read_to_string(&ics_path).expect("exported ics file");
    assert!(exported.contains("BEGIN:VCALENDAR"));
    assert!(exported.contains("BEGIN:VEVENT"));

    // Import back
    harness.state_mut().ics_dialog.pending_import_source = Some(exported);
    harness.get_by_label("Chọn tệp .ics").click();
    harness.run();
    harness.run();

    let status = harness
        .state()
        .ics_dialog
        .status
        .clone()
        .unwrap_or_default();
    assert!(status.contains("Đã nhập"), "unexpected status: {status}");
    let _ = std::fs::remove_file(&ics_path);
}

#[test]
fn notification_click_focuses_target_event_popover() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.run();

    let sender = harness.state().alarm_manager.click_sender();
    sender
        .send(vietcalendar_desktop::notifications::NotificationClick {
            event_id: "dec2026-w2".to_string(),
            instance_key: "dec2026-w2:2026-12-09".to_string(),
        })
        .unwrap();
    harness.run();
    harness.run();

    assert!(harness.query_all_by_label("Demo sprint").count() >= 1);
    assert!(harness.query_by_label("Bạn tham gia?").is_some());
}

// OpenSpec Scenario (egui-desktop-client): Khôi phục phiên bản cục bộ trước đó
#[test]
fn history_viewer_and_restore_reverts_event_title() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.run();

    // Open "Demo sprint" popover -> Sửa -> rename to "Demo sprint v2" -> Lưu
    harness.get_by_label("Demo sprint").click();
    harness.run();
    harness.get_by_label("Sửa").click();
    harness.run();
    harness.run();
    if let Some(ed) = &mut harness.state_mut().event_editor {
        ed.title = "Demo sprint v2".to_string();
    }
    harness.get_by_label("Lưu").click();
    harness.run();
    assert!(harness.query_by_label("Demo sprint v2").is_some());

    // Open "Demo sprint v2" -> Lịch sử -> Khôi phục phiên bản: Demo sprint
    harness.get_by_label("Demo sprint v2").click();
    harness.run();
    harness.get_by_label("Lịch sử").click();
    harness.run();
    harness.run();
    harness
        .get_by_label("Khôi phục phiên bản: Demo sprint")
        .click();
    harness.run();
    assert!(harness.query_all_by_label("Demo sprint").count() >= 1);
}

#[test]
fn deep_link_opens_target_event_popover() {
    use vietcalendar_desktop::app::{DeepLinkTarget, parse_deep_link};

    assert_eq!(
        parse_deep_link("vietcalendar://event/dec2026-w2?instanceKey=dec2026-w2:2026-12-09"),
        Some(DeepLinkTarget {
            event_id: "dec2026-w2".to_string(),
            instance_key: Some("dec2026-w2:2026-12-09".to_string()),
        })
    );
    assert_eq!(parse_deep_link("https://example.com"), None);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.run();

    assert!(
        harness
            .state_mut()
            .open_deep_link("vietcalendar://event/dec2026-w2?instanceKey=dec2026-w2:2026-12-09")
    );
    harness.run();
    harness.run();
    assert!(harness.query_by_label("Bạn tham gia?").is_some());
}

#[test]
fn overlapping_all_day_and_timed_chips_have_unique_widget_ids() {
    use std::collections::HashMap;
    use vietcalendar_desktop::data::{
        AttendeeAnswer, Calendar, CalendarGroup, EffectiveRole, EventKind, Occurrence, When,
    };
    use vietcalendar_desktop::lunar::LunarDisplayMode;
    use vietcalendar_desktop::theme::{ThemeMode, ThemeTokens};
    use vietcalendar_desktop::views::time_grid::{
        TimeGridDragState, TimeGridOptions, show_time_grid,
    };

    let day = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
    let cal_a = Calendar {
        id: "cal-a".into(),
        name: "Lịch của Quản trị".into(),
        color: "#0f6e5c".into(),
        group: CalendarGroup::Mine,
        visible: true,
        effective_role: EffectiveRole::Manage,
        owner_id: "u1".into(),
        resource_id: None,
    };
    let cal_b = Calendar {
        id: "cal-b".into(),
        name: "Phòng Sen".into(),
        color: "#7e22ce".into(),
        group: CalendarGroup::Other,
        visible: true,
        effective_role: EffectiveRole::Details,
        owner_id: "u2".into(),
        resource_id: None,
    };

    let occurrences = vec![
        Occurrence {
            event_id: "ev-allday-1".into(),
            instance_key: "2026-12-11".into(),
            calendar_id: "cal-a".into(),
            title: "Sự kiện cả ngày A".into(),
            when: When::AllDay {
                start_date: day,
                end_date_exclusive: day + chrono::Duration::days(1),
            },
            kind: EventKind::Event,
            busy: false,
            is_invited: false,
            answer: AttendeeAnswer::Yes,
            location: None,
        },
        Occurrence {
            event_id: "ev-allday-2".into(),
            instance_key: "2026-12-11".into(),
            calendar_id: "cal-b".into(),
            title: "Sự kiện cả ngày B".into(),
            when: When::AllDay {
                start_date: day,
                end_date_exclusive: day + chrono::Duration::days(1),
            },
            kind: EventKind::Event,
            busy: false,
            is_invited: false,
            answer: AttendeeAnswer::Yes,
            location: None,
        },
        Occurrence {
            event_id: "ev-timed-1".into(),
            instance_key: "2026-12-11T03:00:00Z".into(),
            calendar_id: "cal-a".into(),
            title: "Họp giao ban A".into(),
            when: When::Timed {
                start: day.and_hms_opt(10, 0, 0).unwrap(),
                end: day.and_hms_opt(11, 0, 0).unwrap(),
            },
            kind: EventKind::Event,
            busy: true,
            is_invited: false,
            answer: AttendeeAnswer::Yes,
            location: None,
        },
        Occurrence {
            event_id: "ev-timed-1".into(),
            instance_key: "2026-12-11T03:00:00Z".into(),
            calendar_id: "cal-b".into(),
            title: "Họp giao ban B".into(),
            when: When::Timed {
                start: day.and_hms_opt(10, 0, 0).unwrap(),
                end: day.and_hms_opt(11, 0, 0).unwrap(),
            },
            kind: EventKind::Event,
            busy: true,
            is_invited: false,
            answer: AttendeeAnswer::Yes,
            location: None,
        },
    ];

    let mut drag = TimeGridDragState::default();
    let mut fonts_set = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui(move |ui| {
            if !fonts_set {
                vietcalendar_desktop::fonts::configure_vietnamese_fonts(ui.ctx());
                fonts_set = true;
            }
            let tokens = ThemeTokens::for_mode(ThemeMode::Light);
            let mut cal_map = HashMap::new();
            cal_map.insert(cal_a.id.as_str(), &cal_a);
            cal_map.insert(cal_b.id.as_str(), &cal_b);
            let opts = TimeGridOptions {
                days_count: 1,
                anchor_date: day,
                today: day,
                now_time: chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                lunar_mode: LunarDisplayMode::EveryDay,
                auto_scroll_to_now: false,
                draft: None,
                overlays: &[],
            };
            show_time_grid(ui, &tokens, &cal_map, &occurrences, &opts, &mut drag);
        });
    harness.run();

    // All overlapping chips sharing the same instance_key must remain uniquely accessible.
    assert!(harness.query_by_label("Sự kiện cả ngày A").is_some());
    assert!(harness.query_by_label("Sự kiện cả ngày B").is_some());
    assert!(harness.query_by_label("Họp giao ban A").is_some());
    assert!(harness.query_by_label("Họp giao ban B").is_some());
}

#[test]
fn same_day_birthdays_and_timed_events_have_unique_widget_ids() {
    use std::collections::HashMap;
    use vietcalendar_desktop::data::{
        AttendeeAnswer, BIRTHDAYS_CALENDAR_ID, Calendar, CalendarGroup, EffectiveRole, EventKind,
        Occurrence, When, birthdays_calendar,
    };
    use vietcalendar_desktop::lunar::LunarDisplayMode;
    use vietcalendar_desktop::theme::{ThemeMode, ThemeTokens};
    use vietcalendar_desktop::views::time_grid::{
        TimeGridDragState, TimeGridOptions, show_time_grid,
    };

    let day = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
    let cal_a = Calendar {
        id: "cal-a".into(),
        name: "Lịch A".into(),
        color: "#0f6e5c".into(),
        group: CalendarGroup::Mine,
        visible: true,
        effective_role: EffectiveRole::Manage,
        owner_id: "u1".into(),
        resource_id: None,
    };
    let cal_b = Calendar {
        id: "cal-b".into(),
        name: "Phòng Sen".into(),
        color: "#7e22ce".into(),
        group: CalendarGroup::Other,
        visible: true,
        effective_role: EffectiveRole::Details,
        owner_id: "u2".into(),
        resource_id: None,
    };
    let cal_bday = birthdays_calendar();

    let occurrences = vec![
        Occurrence {
            event_id: "ev-allday".into(),
            instance_key: "2026-12-10".into(),
            calendar_id: "cal-a".into(),
            title: "Gặp mặt nhóm".into(),
            when: When::AllDay {
                start_date: day,
                end_date_exclusive: day + chrono::Duration::days(1),
            },
            kind: EventKind::Event,
            busy: false,
            is_invited: false,
            answer: AttendeeAnswer::Yes,
            location: None,
        },
        Occurrence {
            event_id: "birthday:c1".into(),
            instance_key: "2026-12-10".into(),
            calendar_id: BIRTHDAYS_CALENDAR_ID.into(),
            title: "Sinh nhật Minh Châu".into(),
            when: When::AllDay {
                start_date: day,
                end_date_exclusive: day + chrono::Duration::days(1),
            },
            kind: EventKind::Event,
            busy: false,
            is_invited: false,
            answer: AttendeeAnswer::Yes,
            location: None,
        },
        Occurrence {
            event_id: "birthday:c2".into(),
            instance_key: "2026-12-10".into(),
            calendar_id: BIRTHDAYS_CALENDAR_ID.into(),
            title: "Sinh nhật Hoàng Nam".into(),
            when: When::AllDay {
                start_date: day,
                end_date_exclusive: day + chrono::Duration::days(1),
            },
            kind: EventKind::Event,
            busy: false,
            is_invited: false,
            answer: AttendeeAnswer::Yes,
            location: None,
        },
        Occurrence {
            event_id: "ev-timed-1".into(),
            instance_key: "2026-12-10T03:00:00Z".into(),
            calendar_id: "cal-a".into(),
            title: "Họp giao ban A".into(),
            when: When::Timed {
                start: day.and_hms_opt(10, 0, 0).unwrap(),
                end: day.and_hms_opt(11, 0, 0).unwrap(),
            },
            kind: EventKind::Event,
            busy: true,
            is_invited: false,
            answer: AttendeeAnswer::Yes,
            location: None,
        },
        Occurrence {
            event_id: "ev-timed-1".into(),
            instance_key: "2026-12-10T03:00:00Z".into(),
            calendar_id: "cal-b".into(),
            title: "Họp giao ban B".into(),
            when: When::Timed {
                start: day.and_hms_opt(10, 0, 0).unwrap(),
                end: day.and_hms_opt(11, 0, 0).unwrap(),
            },
            kind: EventKind::Event,
            busy: true,
            is_invited: false,
            answer: AttendeeAnswer::Yes,
            location: None,
        },
    ];

    let mut drag = TimeGridDragState::default();
    let mut fonts_set = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui(move |ui| {
            if !fonts_set {
                vietcalendar_desktop::fonts::configure_vietnamese_fonts(ui.ctx());
                fonts_set = true;
            }
            let tokens = ThemeTokens::for_mode(ThemeMode::Light);
            let mut cal_map = HashMap::new();
            cal_map.insert(cal_a.id.as_str(), &cal_a);
            cal_map.insert(cal_b.id.as_str(), &cal_b);
            cal_map.insert(cal_bday.id.as_str(), &cal_bday);
            let opts = TimeGridOptions {
                days_count: 1,
                anchor_date: day,
                today: day,
                now_time: chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                lunar_mode: LunarDisplayMode::EveryDay,
                auto_scroll_to_now: false,
                draft: None,
                overlays: &[],
            };
            show_time_grid(ui, &tokens, &cal_map, &occurrences, &opts, &mut drag);
        });
    harness.run();

    // Every overlapping all-day chip and timed chip sharing instance_key must be uniquely accessible.
    assert!(harness.query_by_label("Gặp mặt nhóm").is_some());
    assert!(harness.query_by_label("Sinh nhật Minh Châu").is_some());
    assert!(harness.query_by_label("Sinh nhật Hoàng Nam").is_some());
    assert!(harness.query_by_label("Họp giao ban A").is_some());
    assert!(harness.query_by_label("Họp giao ban B").is_some());
}

#[test]
fn phrase_quick_create_previews_then_saves_edited_weekly_event() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    let today = harness.state().today;
    let initial_count = harness.state().occurrence_count(today, today);

    harness.key_press(egui::Key::C);
    harness.run();
    harness.get_by_label("Nhập theo câu").click();
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("hoc tieng Anh 7h toi thu 2,4,6".into()));
    harness.run();
    harness.get_by_label("Xem trước").click();
    harness.run();

    let editor = harness.state().event_editor.as_ref().unwrap();
    assert_eq!(editor.title, "hoc tieng Anh");
    assert_eq!(editor.start_time, "19:00");
    assert_eq!(editor.repeat.rrule, "FREQ=WEEKLY;BYDAY=MO,WE,FR");
    assert_eq!(
        harness.state().occurrence_count(today, today),
        initial_count
    );
    harness.state_mut().event_editor.as_mut().unwrap().title = "Học tiếng Anh với Lan".into();
    harness.get_by_label("Lưu").click();
    harness.run();
    harness.run();

    assert!(harness.state().event_editor.is_none());
    assert_eq!(
        harness.state().occurrence_count(today, today),
        initial_count + 1
    );
    assert_eq!(harness.state().undo_count(), 1);
}

#[test]
fn phrase_quick_create_keeps_invalid_input_available_for_correction() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.key_press(egui::Key::C);
    harness.run();
    harness.get_by_label("Nhập theo câu").click();
    harness.run();

    let phrase = "Họp nhóm ngày 31/2";
    harness
        .input_mut()
        .events
        .push(egui::Event::Text(phrase.into()));
    harness.run();
    harness.get_by_label("Xem trước").click();
    harness.run();

    assert!(harness.state().event_editor.is_none());
    assert!(
        harness
            .query_by_label("Ngày hoặc thứ không hợp lệ. Hãy sửa câu và thử lại.")
            .is_some()
    );
    assert!(harness.query_all_by_value(phrase).next().is_some());
}

#[test]
fn meeting_link_save_join_and_remove_in_desktop_ui() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.run();

    // Open full editor via Tạo -> quick create -> Thêm tùy chọn, or edit existing event
    harness.get_by_label("Demo sprint").click();
    harness.run();
    harness.get_by_label("Sửa").click();
    harness.run();

    // Paste a Google Meet URL and save
    harness.get_by_label("Đường dẫn liên kết họp").click();
    harness.run();
    harness
        .get_by_label("Đường dẫn liên kết họp")
        .type_text("https://meet.google.com/abc-defg-hij");
    harness.run();
    harness.get_by_label("Lưu").click();
    harness.run();

    // Reopen popover and verify "Tham gia" button appears and opens URL
    harness.get_by_label("Demo sprint").click();
    harness.run();
    harness.run();
    harness.get_by_label("Tham gia").click();
    harness.run();
    assert_eq!(
        harness.state().last_opened_meeting_url.as_deref(),
        Some("https://meet.google.com/abc-defg-hij")
    );

    // Edit again and remove meeting URL
    harness.get_by_label("Demo sprint").click();
    harness.run();
    harness.run();
    harness.get_by_label("Sửa").click();
    harness.run();
    harness.get_by_label("Xóa link").click();
    harness.run();
    harness.get_by_label("Lưu").click();
    harness.run();

    // Reopen popover and verify "Tham gia" is gone
    harness.get_by_label("Demo sprint").click();
    harness.run();
    harness.run();
    assert!(harness.query_by_label("Tham gia").is_none());
}

#[test]
fn timetable_dialog_previews_invalid_and_imports_valid_classes() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.run();

    harness.get_by_label("Cài đặt").click();
    harness.run();
    harness.get_by_label("Nhập thời khóa biểu").click();
    harness.run();

    harness.state_mut().timetable_dialog.content = "\
Môn học,Thứ,Bắt đầu,Kết thúc,Từ ngày,Đến ngày,Phòng\n\
Giải tích 1,T2,07:30,09:30,2026-12-07,2026-12-28,B1-204\n\
Môn lỗi giờ,T3,10:00,09:00,2026-12-07,2026-12-28,C1-101\n"
        .to_string();
    harness.run();

    // Preview reports 1 valid, 1 invalid and button imports only 1 valid class
    assert!(harness.query_by_label("Nhập 1 buổi học").is_some());
    harness.get_by_label("Nhập 1 buổi học").click();
    harness.run();
    harness.run();
    assert!(
        harness
            .state()
            .timetable_dialog
            .status
            .as_deref()
            .unwrap_or("")
            .contains("Đã nhập 1 buổi học")
    );
}

#[test]
fn subscription_dialog_adds_read_only_calendar() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.run();

    harness.get_by_label("Cài đặt").click();
    harness.run();
    harness.get_by_label("Đăng ký lịch (.ics)").click();
    harness.run();

    harness.state_mut().subscription_dialog.name = "Lịch thi HK1".to_string();
    harness.state_mut().subscription_dialog.url = "https://example.edu.vn/exam.ics".to_string();
    harness.run();
    harness.get_by_label("Đăng ký lịch").click();
    harness.run();
    harness.run();

    assert!(
        harness
            .state()
            .subscription_dialog
            .status
            .as_deref()
            .unwrap_or("")
            .contains("Đã đăng ký")
    );
}

#[test]
fn create_event_button_can_be_pressed_repeatedly_with_tour_and_close_cycles() {
    let mut app = test_app();
    app.tour.open = true;
    app.tour.step = 0;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| app);
    harness.run();

    for _ in 0..4 {
        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, "Tạo sự kiện")
            .click();
        harness.run();
        assert!(harness.state().has_quick_create());
    }

    // Close via Escape and reopen twice.
    for _ in 0..2 {
        harness.key_press(egui::Key::Escape);
        harness.run();
        assert!(!harness.state().has_quick_create());

        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, "Tạo sự kiện")
            .click();
        harness.run();
        assert!(harness.state().has_quick_create());
    }
}

#[test]
fn create_split_menu_lists_clear_event_kinds_and_opens_selected_kind() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.run();

    harness.get_by_label("Chọn loại cần tạo").click();
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(egui::accesskit::Role::Button, "Sự kiện")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(egui::accesskit::Role::Button, "Giờ tập trung")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(egui::accesskit::Role::Button, "Vắng mặt")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(egui::accesskit::Role::Button, "Lịch hẹn")
            .is_some()
    );

    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Giờ tập trung")
        .click();
    harness.run();
    assert!(harness.state().has_quick_create());
    assert_eq!(
        harness.state().quick_create_kind(),
        Some(vietcal_client::EventKind::Focus)
    );

    // Reopen split menu and pick Vắng mặt.
    harness.get_by_label("Chọn loại cần tạo").click();
    harness.run();
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Vắng mặt")
        .click();
    harness.run();
    assert_eq!(
        harness.state().quick_create_kind(),
        Some(vietcal_client::EventKind::OutOfOffice)
    );

    // Reopen split menu and pick Lịch hẹn.
    harness.get_by_label("Chọn loại cần tạo").click();
    harness.run();
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Lịch hẹn")
        .click();
    harness.run();
    assert!(
        harness
            .state()
            .status_hint
            .as_deref()
            .unwrap_or("")
            .contains("lịch hẹn")
    );
}

// Scenario (calendar-events): clicking a day in the month grid opens the Day view
#[test]
fn month_day_click_opens_day_view() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| test_app());
    harness.state_mut().view = CalendarView::Month;
    harness.run();
    // Click an empty spot inside a grid cell (right of the day number, below the header).
    let pos = egui::pos2(700.0, 400.0);
    harness.event(egui::Event::PointerMoved(pos));
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
    }
    assert_eq!(harness.state().view, CalendarView::Day);
    assert_eq!(
        harness.state().anchor_date.format("%Y-%m").to_string(),
        "2026-12"
    );
}
