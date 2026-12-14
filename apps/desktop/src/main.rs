#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use vietcal_core::APP_NAME;
use vietcalendar_desktop::VietCalendarApp;
use vietcalendar_desktop::cache::resolve_app_data_dir;
use vietcalendar_desktop::single_instance::{
    LaunchHandover, SingleInstanceOutcome, try_acquire_or_handover,
};

fn native_options() -> eframe::NativeOptions {
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/vietcalendar-icon-128.png"))
            .ok();
    let viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([720.0, 480.0]);
    #[cfg(target_os = "linux")]
    let viewport = viewport.with_app_id("vietcalendar");
    let mut viewport = viewport;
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
    let data_dir = resolve_app_data_dir(None);
    let handover = LaunchHandover::from_env_and_args();
    let primary = match try_acquire_or_handover(&data_dir, &handover) {
        Ok(SingleInstanceOutcome::HandedOff) => return Ok(()),
        Ok(SingleInstanceOutcome::Primary(primary)) => Some(primary),
        Err(err) => {
            eprintln!("[vietcalendar] single-instance check failed: {err}");
            None
        }
    };

    eframe::run_native(
        APP_NAME,
        native_options(),
        Box::new(move |_cc| {
            let mut app = VietCalendarApp::default();
            if let Some(p) = primary {
                app.set_single_instance(p);
            }
            Ok(Box::new(app))
        }),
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
