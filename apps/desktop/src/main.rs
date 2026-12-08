#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use vietcal_core::APP_NAME;
use vietcalendar_desktop::VietCalendarApp;

fn native_options() -> eframe::NativeOptions {
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/vietcalendar-icon-128.png"))
            .ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([720.0, 480.0]);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        APP_NAME,
        native_options(),
        Box::new(|_cc| Ok(Box::new(VietCalendarApp::default()))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_title_matches_app_name() {
        let options = native_options();
        assert_eq!(options.viewport.title.as_deref(), Some("VietCalendar"));
    }
}
