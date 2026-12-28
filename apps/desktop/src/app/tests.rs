use super::*;
use egui_kittest::{Harness, kittest::Queryable};

const FECO_MISSING_ENV_ERROR: &str = "Thiếu biến môi trường F-Eco (FECO_CLIENT_ID, FECO_ISSUER_URL, FECO_SERVER_URL). Dùng đăng nhập nội bộ bên dưới cho máy chủ cục bộ.";

fn sign_in_app() -> VietCalendarApp {
    let today = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
    let mut app = VietCalendarApp::new(today, NaiveTime::from_hms_opt(10, 20, 0).unwrap());
    app.auth_state = AuthUiState::SignIn;
    app
}

fn server_label_x(harness: &Harness<'_, VietCalendarApp>) -> f32 {
    harness.get_by_label("Máy chủ").rect().min.x
}

/// Regression: after pressing "Đăng nhập bằng F-Eco" the sign-in card was pushed to the right.
#[test]
fn sign_in_card_stays_centered_after_feco_error() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| sign_in_app());
    harness.run();
    let before = server_label_x(&harness);

    harness.state_mut().auth_error = Some(FECO_MISSING_ENV_ERROR.to_string());
    harness.run();
    let after = server_label_x(&harness);

    assert!(
        (after - before).abs() < 0.5,
        "sign-in card moved horizontally: x {before} -> {after}"
    );
}

#[test]
fn sign_in_card_stays_centered_while_feco_login_is_pending() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| sign_in_app());
    harness.run();
    let before = server_label_x(&harness);

    let state = harness.state_mut();
    state.auth_state = AuthUiState::Submitting;
    state.auth_status = Some(
        "Cần cấp quyền F-Eco — đang mở trình duyệt để hoàn tất đăng nhập, vui lòng quay lại ứng dụng sau khi xác nhận.".to_string(),
    );
    harness.run_steps(10);
    let after = server_label_x(&harness);

    assert!(
        (after - before).abs() < 0.5,
        "sign-in card moved horizontally: x {before} -> {after}"
    );
}

#[test]
fn clock_repaint_delay_aligns_to_next_minute_boundary() {
    let at_zero = NaiveTime::from_hms_opt(10, 20, 0).unwrap();
    assert_eq!(
        next_clock_repaint_delay(at_zero),
        std::time::Duration::from_millis(60_050)
    );

    let at_half = NaiveTime::from_hms_opt(10, 20, 30).unwrap();
    assert_eq!(
        next_clock_repaint_delay(at_half),
        std::time::Duration::from_millis(30_050)
    );

    let at_end = NaiveTime::from_hms_opt(10, 20, 59).unwrap();
    assert_eq!(
        next_clock_repaint_delay(at_end),
        std::time::Duration::from_millis(1_050)
    );
}

#[test]
fn sign_out_leaves_a_session_with_queued_edits_intact() {
    struct PendingEdits;
    impl CalendarSource for PendingEdits {
        fn list_calendars(&self) -> Vec<Calendar> {
            Vec::new()
        }
        fn list_occurrences(&self, _start: NaiveDate, _end: NaiveDate) -> Vec<Occurrence> {
            Vec::new()
        }
        fn pending_mutations_count(&self) -> usize {
            1
        }
    }

    let mut app = sign_in_app();
    let tokens = std::sync::Arc::new(crate::auth::InMemoryTokenStore::with_token("saved-token"));
    app.token_store = tokens.clone();
    app.source = Box::new(PendingEdits);
    app.sign_out();

    assert_eq!(tokens.load_refresh_token().as_deref(), Some("saved-token"));
    assert_eq!(
        app.status_hint.as_deref(),
        Some("Tài khoản còn thay đổi chưa đồng bộ.")
    );
}
