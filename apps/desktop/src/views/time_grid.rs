use crate::data::{Calendar, Occurrence, When};
use crate::lunar::{LunarDisplayMode, solar_to_lunar};
use crate::theme::{ThemeTokens, chip_text_color};
use crate::views::{
    format_dd_mm_yyyy, layout_day_timed_events, monday_of_week, weekday_full_vi, weekday_short_vi,
};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Timelike};
use egui::{Align2, CornerRadius, FontId, Rect, ScrollArea, Stroke, pos2, vec2};
use std::collections::HashMap;

const GUTTER_W: f32 = 56.0;
const DAY_HEADER_H: f32 = 84.0;
const HOUR_H: f32 = 48.0;
const CHIP_RADIUS: u8 = 4;

pub struct TimeGridOptions {
    pub days_count: usize,
    pub anchor_date: NaiveDate,
    pub today: NaiveDate,
    pub now_time: NaiveTime,
    pub lunar_mode: LunarDisplayMode,
    pub auto_scroll_to_now: bool,
}

/// Renders either the Week (7-column) or Day (1-column) time grid.
/// Returns `true` if the auto-scroll request was consumed.
pub fn show_time_grid(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    calendars: &HashMap<&str, &Calendar>,
    occurrences: &[Occurrence],
    opts: &TimeGridOptions,
) -> bool {
    let start_day = if opts.days_count == 7 {
        monday_of_week(opts.anchor_date)
    } else {
        opts.anchor_date
    };
    let days: Vec<NaiveDate> = (0..opts.days_count)
        .map(|i| start_day + Duration::days(i as i64))
        .collect();

    let avail_w = ui.available_width().max(320.0);
    let col_w = ((avail_w - GUTTER_W) / days.len() as f32).max(60.0);
    let line_stroke = Stroke::new(1.0, tokens.line);

    // 1. Day header row (fixed)
    let (header_rect, _) =
        ui.allocate_exact_size(vec2(avail_w, DAY_HEADER_H), egui::Sense::hover());
    {
        let p = ui.painter_at(header_rect);
        p.text(
            pos2(
                header_rect.left() + GUTTER_W - 8.0,
                header_rect.bottom() - 4.0,
            ),
            Align2::RIGHT_BOTTOM,
            "GMT+7",
            FontId::proportional(10.0),
            tokens.faint,
        );

        for (i, &day) in days.iter().enumerate() {
            let col_left = header_rect.left() + GUTTER_W + i as f32 * col_w;
            let col_rect =
                Rect::from_min_size(pos2(col_left, header_rect.top()), vec2(col_w, DAY_HEADER_H));
            p.line_segment([col_rect.left_top(), col_rect.left_bottom()], line_stroke);

            let is_today = day == opts.today;
            let wd_label = if days.len() == 1 {
                format!(
                    "{}, {}",
                    weekday_full_vi(day.weekday()),
                    format_dd_mm_yyyy(day)
                )
            } else {
                weekday_short_vi(day.weekday()).to_string()
            };

            let wd_color = if is_today {
                tokens.accent
            } else {
                tokens.muted
            };
            p.text(
                pos2(col_rect.center().x, col_rect.top() + 8.0),
                Align2::CENTER_TOP,
                wd_label,
                FontId::proportional(11.0),
                wd_color,
            );

            let num_center = pos2(col_rect.center().x, col_rect.top() + 44.0);
            if is_today {
                p.circle_filled(num_center, 20.0, tokens.accent);
            }
            let num_color = if is_today {
                tokens.accent_ink
            } else {
                tokens.ink
            };
            p.text(
                num_center,
                Align2::CENTER_CENTER,
                day.day().to_string(),
                FontId::proportional(22.0),
                num_color,
            );

            let lunar = solar_to_lunar(day);
            let show_lunar = match opts.lunar_mode {
                LunarDisplayMode::Mung1AndRam => lunar.is_mung_1_or_ram() || days.len() == 1,
                LunarDisplayMode::EveryDay => true,
                LunarDisplayMode::Hidden => false,
            };
            if show_lunar {
                let lun_text = if days.len() == 1 {
                    lunar.full_label()
                } else {
                    lunar.short_label(true)
                };
                p.text(
                    pos2(col_rect.center().x, col_rect.bottom() - 4.0),
                    Align2::CENTER_BOTTOM,
                    lun_text,
                    FontId::proportional(10.0),
                    tokens.faint,
                );
            }
        }
    }

    // 2. All-day strip (fixed)
    let mut allday_per_col: Vec<Vec<&Occurrence>> = vec![Vec::new(); days.len()];
    for occ in occurrences {
        if occ.is_all_day() {
            for (i, &day) in days.iter().enumerate() {
                if occ.intersects_day(day) {
                    allday_per_col[i].push(occ);
                }
            }
        }
    }
    let max_allday = allday_per_col.iter().map(Vec::len).max().unwrap_or(0);
    let allday_h = (max_allday.max(1) as f32 * 24.0 + 4.0).max(28.0);
    let (allday_rect, _) = ui.allocate_exact_size(vec2(avail_w, allday_h), egui::Sense::hover());
    {
        let p = ui.painter_at(allday_rect);
        for (i, items) in allday_per_col.iter().enumerate() {
            let col_left = allday_rect.left() + GUTTER_W + i as f32 * col_w;
            p.line_segment(
                [
                    pos2(col_left, allday_rect.top()),
                    pos2(col_left, allday_rect.bottom()),
                ],
                line_stroke,
            );
            for (row, occ) in items.iter().enumerate() {
                let chip_rect = Rect::from_min_size(
                    pos2(col_left + 2.0, allday_rect.top() + 2.0 + row as f32 * 22.0),
                    vec2((col_w - 8.0).max(16.0), 20.0),
                );
                let bg = calendars
                    .get(occ.calendar_id.as_str())
                    .map(|c| tokens.resolve_calendar_color(&c.color))
                    .unwrap_or(tokens.cal_jade);
                let fg = chip_text_color(bg);
                p.rect_filled(chip_rect, CornerRadius::same(CHIP_RADIUS), bg);
                p.text(
                    pos2(chip_rect.left() + 6.0, chip_rect.center().y),
                    Align2::LEFT_CENTER,
                    &occ.title,
                    FontId::proportional(12.0),
                    fg,
                );
            }
        }
        p.line_segment(
            [allday_rect.left_bottom(), allday_rect.right_bottom()],
            line_stroke,
        );
    }

    // 3. Scrollable 24-hour time grid
    let total_grid_h = 24.0 * HOUR_H;
    let now_minutes = opts.now_time.hour() as f32 * 60.0 + opts.now_time.minute() as f32;
    let target_scroll_y = ((now_minutes / 60.0 - 3.0).max(0.0) * HOUR_H).min(total_grid_h - 200.0);

    let mut scroll = ScrollArea::vertical()
        .id_salt(("time_grid_scroll", days.len()))
        .auto_shrink([false, false]);
    if opts.auto_scroll_to_now {
        scroll = scroll.vertical_scroll_offset(target_scroll_y);
    }

    scroll.show(ui, |ui| {
        let (grid_rect, _) =
            ui.allocate_exact_size(vec2(avail_w, total_grid_h), egui::Sense::hover());
        let p = ui.painter_at(grid_rect);

        // Hour labels and horizontal 1px lines
        for hour in 0..24 {
            let y = grid_rect.top() + hour as f32 * HOUR_H;
            if hour > 0 {
                p.text(
                    pos2(grid_rect.left() + GUTTER_W - 8.0, y),
                    Align2::RIGHT_CENTER,
                    format!("{hour:02}:00"),
                    FontId::proportional(10.0),
                    tokens.faint,
                );
                p.line_segment(
                    [
                        pos2(grid_rect.left() + GUTTER_W, y),
                        pos2(grid_rect.right(), y),
                    ],
                    line_stroke,
                );
            }
        }

        // Day columns & timed event chips
        for (i, &day) in days.iter().enumerate() {
            let col_left = grid_rect.left() + GUTTER_W + i as f32 * col_w;
            p.line_segment(
                [
                    pos2(col_left, grid_rect.top()),
                    pos2(col_left, grid_rect.bottom()),
                ],
                line_stroke,
            );

            let positioned = layout_day_timed_events(occurrences, day);
            let usable_w = (col_w - 8.0).max(16.0);
            for pe in positioned {
                let top = grid_rect.top() + (pe.start_min / 60.0) * HOUR_H;
                let h = ((pe.end_min - pe.start_min) / 60.0 * HOUR_H - 1.0).max(18.0);
                let slot_w = usable_w / pe.col_count as f32;
                let left = col_left + pe.col as f32 * slot_w + 1.0;
                let chip_rect =
                    Rect::from_min_size(pos2(left, top), vec2((slot_w - 1.0).max(10.0), h));

                let bg = calendars
                    .get(pe.occ.calendar_id.as_str())
                    .map(|c| tokens.resolve_calendar_color(&c.color))
                    .unwrap_or(tokens.cal_jade);
                let fg = chip_text_color(bg);

                p.rect_filled(chip_rect, CornerRadius::same(CHIP_RADIUS), bg);
                // 1px surface-colored border separating overlaps
                p.rect_stroke(
                    chip_rect,
                    CornerRadius::same(CHIP_RADIUS),
                    Stroke::new(1.0, tokens.surface),
                    egui::StrokeKind::Inside,
                );

                let time_label = format_time_range(&pe.occ.when);
                let chip_p = p.with_clip_rect(chip_rect.shrink2(vec2(4.0, 2.0)));
                if h < 36.0 {
                    let inline = format!("{}  {}", pe.occ.title, time_label);
                    chip_p.text(
                        pos2(chip_rect.left() + 6.0, chip_rect.center().y),
                        Align2::LEFT_CENTER,
                        inline,
                        FontId::proportional(11.5),
                        fg,
                    );
                } else {
                    chip_p.text(
                        pos2(chip_rect.left() + 6.0, chip_rect.top() + 3.0),
                        Align2::LEFT_TOP,
                        &pe.occ.title,
                        FontId::proportional(12.0),
                        fg,
                    );
                    chip_p.text(
                        pos2(chip_rect.left() + 6.0, chip_rect.top() + 19.0),
                        Align2::LEFT_TOP,
                        time_label,
                        FontId::proportional(10.5),
                        fg,
                    );
                }

                // Hover tooltip for full details
                let resp = ui.interact(
                    chip_rect,
                    ui.scope_id().with(&pe.occ.instance_key),
                    egui::Sense::hover(),
                );
                if resp.hovered() {
                    resp.on_hover_ui(|ui| {
                        ui.label(egui::RichText::new(&pe.occ.title).strong());
                        ui.label(format_time_range(&pe.occ.when));
                        if let Some(loc) = &pe.occ.location {
                            ui.label(loc);
                        }
                    });
                }
            }

            // Now line on today's column
            if day == opts.today {
                let now_y = grid_rect.top() + (now_minutes / 60.0) * HOUR_H;
                let now_stroke = Stroke::new(2.0, tokens.now);
                p.line_segment(
                    [pos2(col_left, now_y), pos2(col_left + col_w, now_y)],
                    now_stroke,
                );
                p.circle_filled(pos2(col_left, now_y), 5.5, tokens.now);
            }
        }
    });

    opts.auto_scroll_to_now
}

fn format_time_range(when: &When) -> String {
    match when {
        When::AllDay { .. } => "Cả ngày".to_string(),
        When::Timed { start, end } => {
            format!(
                "{:02}:{:02} – {:02}:{:02}",
                start.hour(),
                start.minute(),
                end.hour(),
                end.minute()
            )
        }
    }
}
