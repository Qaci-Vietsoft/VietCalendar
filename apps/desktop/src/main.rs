#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use vietcal_core::APP_NAME;

#[derive(Default)]
struct VietCalendarApp;

impl eframe::App for VietCalendarApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.centered_and_justified(|ui| {
                ui.heading(APP_NAME);
            });
        });
    }
}

fn native_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([720.0, 480.0]),
        centered: true,
        ..Default::default()
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        APP_NAME,
        native_options(),
        Box::new(|_cc| Ok(Box::new(VietCalendarApp))),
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
