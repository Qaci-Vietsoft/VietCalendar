use crate::data::{Calendar, Occurrence, When};
use crate::lunar::{LunarDisplayMode, solar_to_lunar};
use crate::theme::ThemeTokens;
use crate::views::{format_dd_mm_yyyy, weekday_full_vi};
use chrono::{Datelike, Duration, NaiveDate, Timelike};
use egui::{CornerRadius, RichText, ScrollArea, Stroke, vec2};
use std::collections::HashMap;

pub fn show_agenda_view(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    calendars: &HashMap<&str, &Calendar>,
    occurrences: &[Occurrence],
    anchor_date: NaiveDate,
    today: NaiveDate,
    lunar_mode: LunarDisplayMode,
) -> Option<(Occurrence, egui::Rect)> {
    let range_end = anchor_date + Duration::days(30);
    let mut clicked_event = None;

    ScrollArea::vertical()
        .id_salt("agenda_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(8.0);
            let mut any_events = false;
            for offset in 0..=30 {
                let day = anchor_date + Duration::days(offset);
                let mut day_occs: Vec<&Occurrence> = occurrences
                    .iter()
                    .filter(|o| o.intersects_day(day))
                    .collect();
                if day_occs.is_empty() {
                    continue;
                }
                any_events = true;
                day_occs.sort_by_key(|o| match &o.when {
                    When::AllDay { .. } => (0, 0),
                    When::Timed { start, .. } => (1, start.hour() * 60 + start.minute()),
                });

                let is_today = day == today;
                let lunar = solar_to_lunar(day);
                let show_lunar = lunar_mode.is_shown();

                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    let date_text = format!(
                        "{}, {}",
                        weekday_full_vi(day.weekday()),
                        format_dd_mm_yyyy(day)
                    );
                    let title = if is_today {
                        format!("{date_text} · Hôm nay")
                    } else {
                        date_text
                    };
                    ui.label(RichText::new(title).size(14.0).strong().color(if is_today {
                        tokens.accent
                    } else {
                        tokens.ink
                    }));
                    if show_lunar {
                        let mut lunar_rt =
                            RichText::new(format!("· {}", lunar.full_label_with_can_chi()))
                                .size(12.0)
                                .color(if lunar.is_mung_1_or_ram() {
                                    tokens.accent
                                } else {
                                    tokens.muted
                                });
                        if lunar.is_mung_1_or_ram() {
                            lunar_rt = lunar_rt.strong();
                        }
                        ui.label(lunar_rt);
                    }
                });

                ui.add_space(4.0);
                for occ in day_occs {
                    let cal = calendars.get(occ.calendar_id.as_str()).copied();
                    let color = cal
                        .map(|c| tokens.resolve_calendar_color(&c.color))
                        .unwrap_or(tokens.cal_jade);
                    let time_str = match &occ.when {
                        When::AllDay { .. } => "Cả ngày".to_string(),
                        When::Timed { start, end } => format!(
                            "{:02}:{:02} – {:02}:{:02}",
                            start.hour(),
                            start.minute(),
                            end.hour(),
                            end.minute()
                        ),
                    };

                    let row_resp = ui.horizontal(|ui| {
                        ui.add_space(24.0);
                        let (dot_rect, _) =
                            ui.allocate_exact_size(vec2(10.0, 20.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            egui::Rect::from_center_size(dot_rect.center(), vec2(8.0, 8.0)),
                            CornerRadius::same(4),
                            color,
                        );
                        ui.add_sized(
                            vec2(108.0, 20.0),
                            egui::Label::new(
                                RichText::new(time_str).size(12.5).color(tokens.muted),
                            ),
                        );
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(&occ.title).size(13.5).color(tokens.ink),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            clicked_event = Some((occ.clone(), dot_rect));
                        }
                        if let Some(loc) = &occ.location {
                            ui.label(
                                RichText::new(format!("· {loc}"))
                                    .size(12.0)
                                    .color(tokens.faint),
                            );
                        }
                        if let Some(c) = cal {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(16.0);
                                    ui.label(RichText::new(&c.name).size(11.5).color(tokens.faint));
                                },
                            );
                        }
                    });
                    let _ = row_resp;
                }

                ui.add_space(6.0);
                let (sep_rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
                ui.painter().line_segment(
                    [sep_rect.left_center(), sep_rect.right_center()],
                    Stroke::new(1.0, tokens.line),
                );
                ui.add_space(6.0);
            }

            if !any_events {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Không có sự kiện từ {} đến {}",
                            format_dd_mm_yyyy(anchor_date),
                            format_dd_mm_yyyy(range_end)
                        ))
                        .color(tokens.muted),
                    );
                });
            }
        });

    clicked_event
}
