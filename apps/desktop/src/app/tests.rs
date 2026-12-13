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
