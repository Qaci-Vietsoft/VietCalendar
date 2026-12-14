#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use vietcal_core::APP_NAME;
use vietcalendar_desktop::VietCalendarApp;
use vietcalendar_desktop::cache::resolve_app_data_dir;
use vietcalendar_desktop::single_instance::{
    LaunchHandover, SingleInstanceOutcome, try_acquire_or_handover,
};

fn resolve_power_preference(
    vietcal_gpu: Option<&str>,
    wgpu_env: Option<eframe::wgpu::PowerPreference>,
) -> eframe::wgpu::PowerPreference {
    match vietcal_gpu
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("high" | "high-performance" | "high_performance" | "discrete") => {
            eframe::wgpu::PowerPreference::HighPerformance
        }
        Some("low" | "low-power" | "low_power" | "integrated") => {
            eframe::wgpu::PowerPreference::LowPower
        }
        _ => wgpu_env.unwrap_or(eframe::wgpu::PowerPreference::LowPower),
    }
}

fn native_options_with_power_preference(
    power_preference: eframe::wgpu::PowerPreference,
) -> eframe::NativeOptions {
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
    let mut options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(ref mut create_new) =
        options.wgpu_options.wgpu_setup
    {
        create_new.power_preference = power_preference;
    }
    options
}

fn native_options() -> eframe::NativeOptions {
    let power_preference = resolve_power_preference(
        std::env::var("VIETCAL_GPU").ok().as_deref(),
        eframe::wgpu::PowerPreference::from_env(),
    );
    native_options_with_power_preference(power_preference)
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
    use eframe::egui_wgpu::WgpuSetup;
    use eframe::wgpu::PowerPreference;

    #[test]
    fn window_title_matches_app_name() {
        let options = native_options_with_power_preference(PowerPreference::LowPower);
        assert_eq!(options.viewport.title.as_deref(), Some("VietCalendar"));
    }

    #[test]
    fn wgpu_options_use_requested_power_preference() {
        let options = native_options_with_power_preference(PowerPreference::LowPower);
        match options.wgpu_options.wgpu_setup {
            WgpuSetup::CreateNew(setup) => {
                assert_eq!(setup.power_preference, PowerPreference::LowPower);
            }
            WgpuSetup::Existing(_) => panic!("expected WgpuSetup::CreateNew"),
        }
    }

    #[test]
    fn resolve_power_preference_defaults_to_low_power_and_honors_vietcal_gpu() {
        assert_eq!(
            resolve_power_preference(None, None),
            PowerPreference::LowPower
        );
        assert_eq!(
            resolve_power_preference(Some("high"), None),
            PowerPreference::HighPerformance
        );
        assert_eq!(
            resolve_power_preference(Some("HIGH"), Some(PowerPreference::LowPower)),
            PowerPreference::HighPerformance
        );
        assert_eq!(
            resolve_power_preference(Some("low"), Some(PowerPreference::HighPerformance)),
            PowerPreference::LowPower
        );
        assert_eq!(
            resolve_power_preference(None, Some(PowerPreference::HighPerformance)),
            PowerPreference::HighPerformance
        );
        assert_eq!(
            resolve_power_preference(Some("unknown"), None),
            PowerPreference::LowPower
        );
    }
}
