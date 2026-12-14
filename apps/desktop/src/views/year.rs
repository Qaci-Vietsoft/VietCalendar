use crate::fonts::font_bold;
use crate::lunar::{LunarDisplayMode, solar_to_lunar};
use crate::theme::ThemeTokens;
use crate::views::month_grid_days;
use chrono::{Datelike, NaiveDate};
use egui::{Align2, CornerRadius, FontId, Rect, ScrollArea, pos2, vec2};

pub fn show_year_view(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    anchor_date: NaiveDate,
    today: NaiveDate,
    lunar_mode: LunarDisplayMode,
) -> Option<NaiveDate> {
    let mut clicked_date = None;
    let year = anchor_date.year();

    ScrollArea::vertical()
        .id_salt("year_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = ui.available_width().max(480.0);
            let cols = if avail_w >= 860.0 { 4 } else { 3 };
            let pad = 16.0;
            let show_lunar = lunar_mode.is_shown();
            let card_w = ((avail_w - pad * (cols as f32 + 1.0)) / cols as f32).max(168.0);
            let cell_h = if show_lunar { 28.0 } else { 22.0 };
            let card_h = 48.0 + 6.0 * cell_h + 6.0;

            ui.add_space(12.0);
            for row in 0..(12 / cols) {
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    for col in 0..cols {
                        let month = (row * cols + col + 1) as u32;
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(card_w, card_h), egui::Sense::hover());
                        let p = ui.painter_at(rect);

                        p.text(
                            pos2(rect.left() + 6.0, rect.top() + 8.0),
                            Align2::LEFT_TOP,
                            format!("Tháng {month}"),
                            FontId::proportional(13.0),
                            tokens.ink,
                        );

                        let cell_w = card_w / 7.0;
                        let header_y = rect.top() + 34.0;
                        for (i, wd) in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"]
                            .iter()
                            .enumerate()
                        {
                            p.text(
                                pos2(rect.left() + (i as f32 + 0.5) * cell_w, header_y),
                                Align2::CENTER_CENTER,
                                *wd,
                                FontId::proportional(10.0),
                                tokens.muted,
                            );
                        }

                        let days = month_grid_days(year, month);
                        let start_y = rect.top() + 48.0;
                        for (idx, &day) in days.iter().enumerate() {
                            let r = idx / 7;
                            let c = idx % 7;
                            let center = pos2(
                                rect.left() + (c as f32 + 0.5) * cell_w,
                                start_y + (r as f32 + 0.5) * cell_h,
                            );
                            let in_month = day.month() == month;
                            let is_today = day == today;
                            let lunar = solar_to_lunar(day);

                            if show_lunar {
                                if is_today {
                                    let pill = Rect::from_center_size(
                                        center,
                                        vec2((cell_w - 2.0).min(28.0), cell_h - 2.0),
                                    );
                                    p.rect_filled(pill, CornerRadius::same(6), tokens.accent);
                                }
                                let solar_color = if is_today {
                                    tokens.accent_ink
                                } else if in_month {
                                    tokens.ink
                                } else {
                                    tokens.faint.gamma_multiply(0.55)
                                };
                                p.text(
                                    pos2(center.x, center.y - 5.0),
                                    Align2::CENTER_CENTER,
                                    day.day().to_string(),
                                    if is_today {
                                        font_bold(11.0)
                                    } else {
                                        FontId::proportional(11.0)
                                    },
                                    solar_color,
                                );
                                if in_month {
                                    let emphasized = lunar.is_mung_1_or_ram();
                                    let lun_color = if is_today {
                                        tokens.accent_ink.gamma_multiply(0.88)
                                    } else if emphasized {
                                        tokens.accent
                                    } else {
                                        tokens.muted
                                    };
                                    let lun_font = if emphasized {
                                        font_bold(8.5)
                                    } else {
                                        FontId::proportional(8.5)
                                    };
                                    p.text(
                                        pos2(center.x, center.y + 7.5),
                                        Align2::CENTER_CENTER,
                                        lunar.mini_label(),
                                        lun_font,
                                        lun_color,
                                    );
                                }
                            } else {
                                if is_today {
                                    p.circle_filled(center, 9.5, tokens.accent);
                                }
                                let color = if is_today {
                                    tokens.accent_ink
                                } else if in_month {
                                    tokens.ink
                                } else {
                                    tokens.faint.gamma_multiply(0.55)
                                };
                                p.text(
                                    center,
                                    Align2::CENTER_CENTER,
                                    day.day().to_string(),
                                    FontId::proportional(11.0),
                                    color,
                                );
                            }

                            let day_rect =
                                egui::Rect::from_center_size(center, vec2(cell_w, cell_h));
                            let resp = ui
                                .interact(
                                    day_rect,
                                    ui.scope_id().with(("year_day", month, idx)),
                                    egui::Sense::click(),
                                )
                                .on_hover_text(lunar.full_label_with_can_chi());
                            if resp.clicked() {
                                clicked_date = Some(day);
                            }
                        }

                        ui.add_space(pad);
                    }
                });
                ui.add_space(8.0);
            }
        });

    clicked_date
}
