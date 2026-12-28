use crate::data::{Calendar, Occurrence, When};
use crate::fonts::font_bold;
use crate::lunar::{LunarDisplayMode, holiday_day_type, holiday_labels, solar_to_lunar};
use crate::people::{PersonAccess, PersonOverlay, person_color};
use crate::theme::{ThemeTokens, chip_text_color};
use crate::views::{line_in_width, month_grid_days, weekday_short_vi};
use chrono::{Datelike, NaiveDate, Timelike, Weekday};
use egui::{Align2, CornerRadius, FontId, Rect, Stroke, pos2, vec2};
use std::collections::HashMap;

#[derive(Default)]
pub struct MonthViewResult {
    pub clicked_date: Option<NaiveDate>,
    pub clicked_event: Option<(Occurrence, Rect)>,
}

#[allow(clippy::too_many_arguments)]
pub fn show_month_view(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    calendars: &HashMap<&str, &Calendar>,
    occurrences: &[Occurrence],
    overlays: &[PersonOverlay],
    anchor_date: NaiveDate,
    today: NaiveDate,
    lunar_mode: LunarDisplayMode,
) -> MonthViewResult {
    let mut result = MonthViewResult::default();
    let avail = ui.available_size();
    let avail_w = avail.x.max(320.0);
    let avail_h = avail.y.max(300.0);
    let col_w = avail_w / 7.0;
    let line_stroke = Stroke::new(1.0, tokens.line);

    // Weekday header row (24px)
    let (wd_rect, _) = ui.allocate_exact_size(vec2(avail_w, 24.0), egui::Sense::hover());
    {
        let p = ui.painter_at(wd_rect);
        let weekdays = [
            Weekday::Mon,
            Weekday::Tue,
            Weekday::Wed,
            Weekday::Thu,
            Weekday::Fri,
            Weekday::Sat,
            Weekday::Sun,
        ];
        for (i, wd) in weekdays.iter().enumerate() {
            let x = wd_rect.left() + i as f32 * col_w;
            if i > 0 {
                p.line_segment(
                    [pos2(x, wd_rect.top()), pos2(x, wd_rect.bottom())],
                    line_stroke,
                );
            }
            p.text(
                pos2(x + col_w * 0.5, wd_rect.center().y),
                Align2::CENTER_CENTER,
                weekday_short_vi(*wd),
                FontId::proportional(11.0),
                tokens.muted,
            );
        }
        p.line_segment([wd_rect.left_bottom(), wd_rect.right_bottom()], line_stroke);
    }

    let days = month_grid_days(anchor_date.year(), anchor_date.month());
    let rows = days.len() / 7;
    let grid_h = (avail_h - 24.0).max(rows as f32 * 80.0);
    let row_h = grid_h / rows as f32;

    let (grid_rect, _) = ui.allocate_exact_size(vec2(avail_w, grid_h), egui::Sense::hover());
    let p = ui.painter_at(grid_rect);

    for (idx, &day) in days.iter().enumerate() {
        let r = idx / 7;
        let c = idx % 7;
        let cell_rect = Rect::from_min_size(
            pos2(
                grid_rect.left() + c as f32 * col_w,
                grid_rect.top() + r as f32 * row_h,
            ),
            vec2(col_w, row_h),
        );

        if c > 0 {
            p.line_segment([cell_rect.left_top(), cell_rect.left_bottom()], line_stroke);
        }
        p.line_segment(
            [cell_rect.left_bottom(), cell_rect.right_bottom()],
            line_stroke,
        );

        let is_today = day == today;
        let in_month = day.month() == anchor_date.month() && day.year() == anchor_date.year();

        // Registered before the chips and tooltips, which are on top and take their own pointer.
        let cell = ui.interact(
            cell_rect,
            ui.scope_id().with(("month_cell", day)),
            egui::Sense::click(),
        );
        if cell.clicked() {
            result.clicked_date = Some(day);
        }

        // Day number top-center
        let num_center = pos2(cell_rect.center().x, cell_rect.top() + 14.0);
        if is_today {
            p.circle_filled(num_center, 12.0, tokens.accent);
        }
        let num_text = if day.day() == 1 {
            format!("1 thg {}", day.month())
        } else {
            day.day().to_string()
        };
        let num_color = if is_today {
            tokens.accent_ink
        } else if in_month {
            tokens.ink
        } else {
            tokens.faint
        };
        p.text(
            num_center,
            Align2::CENTER_CENTER,
            num_text,
            FontId::proportional(12.0),
            num_color,
        );

        // Lunar label on right of cell top
        let lunar = solar_to_lunar(day);
        if lunar_mode.is_shown() {
            let emphasized = lunar.is_mung_1_or_ram();
            let lunar_font = if emphasized {
                font_bold(10.5)
            } else {
                FontId::proportional(10.0)
            };
            let lunar_color = if emphasized {
                if in_month {
                    tokens.accent
                } else {
                    tokens.accent.gamma_multiply(0.6)
                }
            } else if in_month {
                tokens.muted
            } else {
                tokens.faint.gamma_multiply(0.55)
            };
            p.text(
                pos2(cell_rect.right() - 6.0, cell_rect.top() + 14.0),
                Align2::RIGHT_CENTER,
                lunar.short_label(),
                lunar_font,
                lunar_color,
            );
        }
        let holidays = holiday_labels(day);
        let tip = if holidays.is_empty() {
            lunar.full_label_with_can_chi()
        } else {
            format!(
                "{} · {}",
                holidays.join(", "),
                lunar.full_label_with_can_chi()
            )
        };
        let header_tip_rect = egui::Rect::from_min_max(
            cell_rect.min,
            pos2(cell_rect.right(), cell_rect.top() + 26.0),
        );
        ui.interact(
            header_tip_rect,
            ui.scope_id().with(("month_lunar_tip", day)),
            egui::Sense::hover(),
        )
        .on_hover_text(tip);

        let has_holiday = if let Some(first_holiday) = holidays.first() {
            let color = match holiday_day_type(day) {
                Some("workingDay") => tokens.wait_fg,
                _ => tokens.danger_fg,
            };
            let label_clip = egui::Rect::from_min_max(
                pos2(cell_rect.left() + 4.0, cell_rect.top() + 24.0),
                pos2(cell_rect.right() - 4.0, cell_rect.top() + 40.0),
            );
            p.with_clip_rect(label_clip).text(
                pos2(cell_rect.left() + 6.0, cell_rect.top() + 26.0),
                Align2::LEFT_TOP,
                *first_holiday,
                FontId::proportional(10.0),
                color,
            );
            true
        } else {
            false
        };

        // Day events (all-day first, then timed) — own + detailed colleague events + grey busy blocks
        enum MonthItem<'a> {
            Event(&'a Occurrence, Option<egui::Color32>),
            Busy {
                person_id: &'a str,
                idx: usize,
                start_min: u32,
            },
        }
        let mut day_items: Vec<MonthItem<'_>> = occurrences
            .iter()
            .filter(|o| o.intersects_day(day))
            .map(|o| MonthItem::Event(o, None))
            .collect();
        let day_start = day.and_hms_opt(0, 0, 0).unwrap();
        let day_end = (day + chrono::Duration::days(1))
            .and_hms_opt(0, 0, 0)
            .unwrap();
        for ov in overlays.iter().filter(|ov| ov.person.shown) {
            if ov.access == PersonAccess::Details {
                let col = person_color(tokens, ov.person.color_index);
                for o in &ov.events {
                    if o.intersects_day(day) {
                        day_items.push(MonthItem::Event(o, Some(col)));
                    }
                }
            }
            for (b_idx, &(bs, be)) in ov.busy.iter().enumerate() {
                if be > day_start && bs < day_end {
                    let cs = bs.max(day_start);
                    day_items.push(MonthItem::Busy {
                        person_id: ov.person.id.as_str(),
                        idx: b_idx,
                        start_min: cs.hour() * 60 + cs.minute(),
                    });
                }
            }
        }
        day_items.sort_by_key(|item| match item {
            MonthItem::Event(o, _) => match &o.when {
                When::AllDay { .. } => (0, 0),
                When::Timed { start, .. } => (1, start.hour() * 60 + start.minute()),
            },
            MonthItem::Busy { start_min, .. } => (1, *start_min),
        });

        let item_h = 20.0;
        let start_y = cell_rect.top() + if has_holiday { 42.0 } else { 28.0 };
        let max_slots = ((cell_rect.height() - 32.0) / (item_h + 2.0))
            .floor()
            .max(1.0) as usize;
        let has_overflow = day_items.len() > max_slots;
        let visible_count = if has_overflow {
            max_slots.saturating_sub(1)
        } else {
            day_items.len()
        };

        let busy_bg = egui::Color32::from_rgb(0x64, 0x74, 0x8b);
        let cell_clip = p.with_clip_rect(cell_rect.shrink2(vec2(2.0, 2.0)));
        for (slot, item) in day_items.iter().take(visible_count).enumerate() {
            let y = start_y + slot as f32 * (item_h + 2.0);
            let item_rect = Rect::from_min_size(
                pos2(cell_rect.left() + 4.0, y),
                vec2((col_w - 10.0).max(12.0), item_h),
            );
            match item {
                MonthItem::Event(occ, override_color) => {
                    let bg = override_color.unwrap_or_else(|| {
                        calendars
                            .get(occ.calendar_id.as_str())
                            .map(|cal| tokens.resolve_calendar_color(&cal.color))
                            .unwrap_or(tokens.cal_jade)
                    });
                    if occ.is_all_day() {
                        cell_clip.rect_filled(item_rect, CornerRadius::same(4), bg);
                        line_in_width(
                            &cell_clip,
                            pos2(item_rect.left() + 6.0, item_rect.center().y),
                            item_rect.width() - 10.0,
                            &occ.title,
                            11.5,
                            chip_text_color(bg),
                        );
                    } else {
                        let cy = y + item_h * 0.5;
                        cell_clip.circle_filled(pos2(cell_rect.left() + 10.0, cy), 4.0, bg);
                        let time_str = match &occ.when {
                            When::Timed { start, .. } => {
                                format!("{:02}:{:02} ", start.hour(), start.minute())
                            }
                            _ => String::new(),
                        };
                        let label = format!("{time_str}{}", occ.title);
                        line_in_width(
                            &cell_clip,
                            pos2(cell_rect.left() + 18.0, cy),
                            item_rect.right() - cell_rect.left() - 18.0,
                            &label,
                            11.5,
                            tokens.ink,
                        );
                    }
                    let item_resp = ui
                        .interact(
                            item_rect,
                            ui.scope_id().with((
                                "month_occ",
                                day,
                                &occ.calendar_id,
                                &occ.event_id,
                                &occ.instance_key,
                                slot,
                            )),
                            egui::Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    item_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, &occ.title)
                    });
                    if item_resp.clicked() {
                        result.clicked_event = Some(((*occ).clone(), item_rect));
                    }
                }
                MonthItem::Busy { person_id, idx, .. } => {
                    cell_clip.rect_filled(item_rect, CornerRadius::same(4), busy_bg);
                    cell_clip.text(
                        pos2(item_rect.left() + 6.0, item_rect.center().y),
                        Align2::LEFT_CENTER,
                        "Bận",
                        FontId::proportional(11.5),
                        egui::Color32::WHITE,
                    );
                    let resp = ui.interact(
                        item_rect,
                        ui.scope_id().with(("month_busy", day, *person_id, *idx)),
                        egui::Sense::hover(),
                    );
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Bận"));
                    if resp.hovered() {
                        resp.on_hover_text("Bận");
                    }
                }
            }
        }

        if has_overflow {
            let hidden = day_items.len() - visible_count;
            let y = start_y + visible_count as f32 * (item_h + 2.0);
            cell_clip.text(
                pos2(cell_rect.left() + 10.0, y + item_h * 0.5),
                Align2::LEFT_CENTER,
                format!("+{hidden} mục khác"),
                FontId::proportional(11.5),
                tokens.muted,
            );
        }
    }

    result
}
