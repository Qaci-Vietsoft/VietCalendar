use crate::data::{Calendar, EffectiveRole, Occurrence, When};
use crate::fonts::font_bold;
use crate::hours::working_intervals;
use crate::lunar::{LunarDisplayMode, solar_to_lunar};
use crate::people::{PersonAccess, PersonOverlay, person_color};
use crate::theme::{ThemeTokens, chip_text_color};
use crate::views::{
    format_dd_mm_yyyy, layout_day_timed_events, line_in_width, monday_of_week, weekday_full_vi,
    weekday_short_vi,
};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Rect, ScrollArea, Stroke, pos2, vec2,
};
use std::collections::HashMap;
use vietcal_client::Window;

const GUTTER_W: f32 = 56.0;
const DAY_HEADER_H: f32 = 84.0;
const HOUR_H: f32 = 48.0;
const CHIP_RADIUS: u8 = 4;

#[derive(Debug, Clone)]
pub struct DraftSlot {
    pub day: NaiveDate,
    pub start_min: i32,
    pub end_min: i32,
    pub title: String,
    pub color: Color32,
    pub all_day: bool,
}

#[derive(Debug, Clone)]
pub struct MoveEventRequest {
    pub occ: Occurrence,
    pub new_start: NaiveDateTime,
    pub new_end: NaiveDateTime,
}

#[derive(Debug, Clone)]
pub struct ResizeEventRequest {
    pub occ: Occurrence,
    pub new_end: NaiveDateTime,
}

#[derive(Debug, Clone)]
enum ActiveDrag {
    Create {
        anchor_day: NaiveDate,
        anchor_min: i32,
        current_min: i32,
    },
    Move {
        occ: Occurrence,
        orig_day: NaiveDate,
        orig_start_min: i32,
        duration_min: i32,
        grab_offset_min: i32,
        target_day: NaiveDate,
        target_start_min: i32,
        color: Color32,
    },
    Resize {
        occ: Occurrence,
        day: NaiveDate,
        start_min: i32,
        orig_end_min: i32,
        current_end_min: i32,
        color: Color32,
    },
}

#[derive(Default)]
pub struct TimeGridDragState {
    active: Option<ActiveDrag>,
}

#[derive(Default)]
pub struct TimeGridResult {
    pub auto_scroll_consumed: bool,
    pub clicked_event: Option<(Occurrence, Rect)>,
    pub quick_create_slot: Option<(NaiveDate, i32, i32, Rect)>,
    pub move_event: Option<MoveEventRequest>,
    pub resize_event: Option<ResizeEventRequest>,
}

pub struct TimeGridOptions<'a> {
    pub days_count: usize,
    pub anchor_date: NaiveDate,
    pub today: NaiveDate,
    pub now_time: NaiveTime,
    pub lunar_mode: LunarDisplayMode,
    pub auto_scroll_to_now: bool,
    pub draft: Option<&'a DraftSlot>,
    pub overlays: &'a [PersonOverlay],
    /// Time outside these hours is shaded.
    pub working_hours: &'a [Window],
}

pub fn snap_15(minutes: f32) -> i32 {
    ((minutes / 15.0).round() as i32 * 15).clamp(0, 24 * 60)
}

pub fn snap_15_floor(minutes: f32) -> i32 {
    ((minutes / 15.0).floor() as i32 * 15).clamp(0, 24 * 60 - 15)
}

/// Renders either the Week (7-column) or Day (1-column) time grid.
pub fn show_time_grid(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    calendars: &HashMap<&str, &Calendar>,
    occurrences: &[Occurrence],
    opts: &TimeGridOptions<'_>,
    drag_state: &mut TimeGridDragState,
) -> TimeGridResult {
    let mut result = TimeGridResult {
        auto_scroll_consumed: opts.auto_scroll_to_now,
        ..Default::default()
    };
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
            if opts.lunar_mode.is_shown() {
                let lun_text = if days.len() == 1 {
                    lunar.full_label_with_can_chi()
                } else {
                    lunar.short_label()
                };
                let emphasized = lunar.is_mung_1_or_ram();
                let lun_font = if emphasized {
                    font_bold(10.5)
                } else {
                    FontId::proportional(10.0)
                };
                let lun_color = if emphasized {
                    tokens.accent
                } else {
                    tokens.muted
                };
                p.text(
                    pos2(col_rect.center().x, col_rect.bottom() - 4.0),
                    Align2::CENTER_BOTTOM,
                    lun_text,
                    lun_font,
                    lun_color,
                );
            }
            ui.interact(
                col_rect,
                ui.scope_id().with(("day_hdr_tip", day)),
                egui::Sense::hover(),
            )
            .on_hover_text(lunar.full_label_with_can_chi());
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
                line_in_width(
                    &p,
                    pos2(chip_rect.left() + 6.0, chip_rect.center().y),
                    chip_rect.width() - 10.0,
                    &occ.title,
                    12.0,
                    fg,
                );
                let resp = ui.interact(
                    chip_rect,
                    ui.scope_id().with((
                        "allday",
                        &occ.calendar_id,
                        &occ.event_id,
                        &occ.instance_key,
                        days[i],
                        row,
                    )),
                    egui::Sense::click(),
                );
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, &occ.title)
                });
                if resp.clicked() {
                    result.clicked_event = Some(((*occ).clone(), chip_rect));
                }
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
        .scroll_source(egui::scroll_area::ScrollSource {
            mouse_wheel: true,
            drag: egui::scroll_area::DragScroll::Never,
            scroll_bar: true,
        })
        .auto_shrink([false, false]);
    if opts.auto_scroll_to_now {
        scroll = scroll.vertical_scroll_offset(target_scroll_y);
    }

    scroll.show(ui, |ui| {
        let (grid_rect, grid_resp) =
            ui.allocate_exact_size(vec2(avail_w, total_grid_h), egui::Sense::click_and_drag());
        let p = ui.painter_at(grid_rect);

        let pos_to_day_min = |pos: egui::Pos2| -> Option<(NaiveDate, f32)> {
            let rel_x = pos.x - (grid_rect.left() + GUTTER_W);
            if rel_x < 0.0 {
                return None;
            }
            let col_idx = (rel_x / col_w).floor() as usize;
            let day = *days.get(col_idx)?;
            let min = ((pos.y - grid_rect.top()) / HOUR_H) * 60.0;
            Some((day, min.clamp(0.0, 24.0 * 60.0)))
        };

        // Quiet shade outside working hours, under the grid lines and events.
        let shade = tokens.muted_bg.gamma_multiply(0.6);
        for (i, &day) in days.iter().enumerate() {
            let left = grid_rect.left() + GUTTER_W + i as f32 * col_w;
            let y = |time: NaiveDateTime| {
                let minutes = (time - day.and_time(NaiveTime::MIN)).num_minutes();
                grid_rect.top() + (minutes as f32 / 60.0) * HOUR_H
            };
            let mut windows = working_intervals(opts.working_hours, day);
            windows.sort();
            let mut top = grid_rect.top();
            for (open, close) in windows
                .into_iter()
                .map(|(open, close)| (y(open), y(close)))
                .chain([(grid_rect.bottom(), grid_rect.bottom())])
            {
                if open > top {
                    let outside = Rect::from_min_max(pos2(left, top), pos2(left + col_w, open));
                    p.rect_filled(outside, CornerRadius::ZERO, shade);
                }
                top = top.max(close);
            }
        }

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

            let active_overlays: Vec<&PersonOverlay> = opts
                .overlays
                .iter()
                .filter(|o| o.person.shown && o.access != PersonAccess::None)
                .collect();
            let group_count = 1 + active_overlays.len();
            let usable_w = (col_w - 8.0).max(16.0);
            let my_usable_w = usable_w / group_count as f32;

            let positioned = layout_day_timed_events(occurrences, day);
            for pe in positioned {
                let top = grid_rect.top() + (pe.start_min / 60.0) * HOUR_H;
                let h = ((pe.end_min - pe.start_min) / 60.0 * HOUR_H - 1.0).max(18.0);
                let slot_w = my_usable_w / pe.col_count as f32;
                let left = col_left + pe.col as f32 * slot_w + 1.0;
                let chip_rect =
                    Rect::from_min_size(pos2(left, top), vec2((slot_w - 1.0).max(10.0), h));

                let is_being_dragged = match &drag_state.active {
                    Some(ActiveDrag::Move { occ, .. }) | Some(ActiveDrag::Resize { occ, .. }) => {
                        occ.instance_key == pe.occ.instance_key
                    }
                    _ => false,
                };

                let bg_base = calendars
                    .get(pe.occ.calendar_id.as_str())
                    .map(|c| tokens.resolve_calendar_color(&c.color))
                    .unwrap_or(tokens.cal_jade);
                let bg = if is_being_dragged {
                    bg_base.gamma_multiply(0.35)
                } else {
                    bg_base
                };
                let fg = chip_text_color(bg_base);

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

                let editable = calendars.get(pe.occ.calendar_id.as_str()).is_some_and(|c| {
                    matches!(
                        c.effective_role,
                        EffectiveRole::Edit | EffectiveRole::Manage
                    )
                });

                let resp = ui.interact(
                    chip_rect,
                    ui.scope_id().with((
                        "timed",
                        &pe.occ.calendar_id,
                        &pe.occ.event_id,
                        &pe.occ.instance_key,
                        day,
                    )),
                    egui::Sense::click_and_drag(),
                );
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, &pe.occ.title)
                });

                let resize_zone = Rect::from_min_max(
                    pos2(
                        chip_rect.left(),
                        (chip_rect.bottom() - 6.0).max(chip_rect.top()),
                    ),
                    chip_rect.right_bottom(),
                );
                if editable
                    && resp.hovered()
                    && ui
                        .ctx()
                        .pointer_hover_pos()
                        .is_some_and(|pos| resize_zone.contains(pos))
                {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                }

                if editable && resp.drag_started() {
                    let press_pos = ui
                        .input(|inp| inp.pointer.press_origin())
                        .or_else(|| resp.interact_pointer_pos());
                    let is_resize = press_pos.is_some_and(|pos| resize_zone.contains(pos));
                    let start_min = pe.start_min.round() as i32;
                    let end_min = pe.end_min.round() as i32;
                    if is_resize {
                        drag_state.active = Some(ActiveDrag::Resize {
                            occ: pe.occ.clone(),
                            day,
                            start_min,
                            orig_end_min: end_min,
                            current_end_min: end_min,
                            color: bg_base,
                        });
                    } else {
                        let cursor_min = press_pos
                            .and_then(pos_to_day_min)
                            .map(|(_, m)| snap_15_floor(m))
                            .unwrap_or(start_min);
                        let grab_offset_min = (cursor_min - start_min).max(0);
                        drag_state.active = Some(ActiveDrag::Move {
                            occ: pe.occ.clone(),
                            orig_day: day,
                            orig_start_min: start_min,
                            duration_min: (end_min - start_min).max(15),
                            grab_offset_min,
                            target_day: day,
                            target_start_min: start_min,
                            color: bg_base,
                        });
                    }
                } else if resp.clicked() {
                    result.clicked_event = Some((pe.occ.clone(), chip_rect));
                }

                if resp.hovered() && drag_state.active.is_none() {
                    resp.on_hover_ui(|ui| {
                        ui.label(egui::RichText::new(&pe.occ.title).strong());
                        ui.label(format_time_range(&pe.occ.when));
                        if let Some(loc) = &pe.occ.location {
                            ui.label(loc);
                        }
                    });
                }
            }

            // Side-by-side colleague overlay columns ("Tìm người")
            for (ov_idx, ov) in active_overlays.iter().enumerate() {
                let ov_color = person_color(tokens, ov.person.color_index);
                let ov_left = col_left + (ov_idx + 1) as f32 * my_usable_w + 1.0;
                let ov_w = (my_usable_w - 2.0).max(10.0);

                // Detailed events (solid chips in person's colour, read-only)
                let ov_positioned = layout_day_timed_events(&ov.events, day);
                for pe in ov_positioned {
                    let top = grid_rect.top() + (pe.start_min / 60.0) * HOUR_H;
                    let h = ((pe.end_min - pe.start_min) / 60.0 * HOUR_H - 1.0).max(18.0);
                    let slot_w = ov_w / pe.col_count as f32;
                    let left = ov_left + pe.col as f32 * slot_w;
                    let chip_rect =
                        Rect::from_min_size(pos2(left, top), vec2((slot_w - 1.0).max(8.0), h));
                    let fg = chip_text_color(ov_color);
                    p.rect_filled(chip_rect, CornerRadius::same(CHIP_RADIUS), ov_color);
                    p.rect_stroke(
                        chip_rect,
                        CornerRadius::same(CHIP_RADIUS),
                        Stroke::new(1.0, tokens.surface),
                        egui::StrokeKind::Inside,
                    );
                    let cp = p.with_clip_rect(chip_rect.shrink2(vec2(3.0, 2.0)));
                    cp.text(
                        pos2(chip_rect.left() + 5.0, chip_rect.top() + 3.0),
                        Align2::LEFT_TOP,
                        &pe.occ.title,
                        FontId::proportional(11.5),
                        fg,
                    );
                    let resp = ui.interact(
                        chip_rect,
                        ui.scope_id().with((
                            "ov_ev",
                            &ov.person.id,
                            &pe.occ.calendar_id,
                            &pe.occ.event_id,
                            &pe.occ.instance_key,
                            day,
                        )),
                        egui::Sense::click(),
                    );
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, &pe.occ.title)
                    });
                    if resp.clicked() {
                        result.clicked_event = Some((pe.occ.clone(), chip_rect));
                    }
                    if resp.hovered() {
                        resp.on_hover_ui(|ui| {
                            ui.label(egui::RichText::new(&pe.occ.title).strong());
                            ui.label(&ov.person.name);
                            ui.label(format_time_range(&pe.occ.when));
                        });
                    }
                }

                // Busy blocks: neutral grey with only "Bận", including in tooltips.
                let busy_fill = match tokens.mode {
                    crate::theme::ThemeMode::Light => Color32::from_rgb(0xe2, 0xe8, 0xf0),
                    crate::theme::ThemeMode::Dark => Color32::from_rgb(0x33, 0x41, 0x55),
                };
                let busy_border = Color32::from_rgb(0x64, 0x74, 0x8b);
                let busy_text = match tokens.mode {
                    crate::theme::ThemeMode::Light => Color32::from_rgb(0x33, 0x41, 0x55),
                    crate::theme::ThemeMode::Dark => Color32::from_rgb(0xe2, 0xe8, 0xf0),
                };
                let day_start = day.and_hms_opt(0, 0, 0).unwrap();
                let day_end = (day + Duration::days(1)).and_hms_opt(0, 0, 0).unwrap();
                for (b_idx, &(bs, be)) in ov.busy.iter().enumerate() {
                    if be <= day_start || bs >= day_end {
                        continue;
                    }
                    let cs = bs.max(day_start);
                    let ce = be.min(day_end);
                    let s_min = (cs - day_start).num_minutes() as f32;
                    let e_min = ((ce - day_start).num_minutes() as f32).max(s_min + 15.0);
                    let top = grid_rect.top() + (s_min / 60.0) * HOUR_H;
                    let h = ((e_min - s_min) / 60.0 * HOUR_H - 1.0).max(18.0);
                    let busy_rect = Rect::from_min_size(pos2(ov_left, top), vec2(ov_w, h));
                    p.rect_filled(busy_rect, CornerRadius::same(CHIP_RADIUS), busy_fill);
                    p.rect_stroke(
                        busy_rect,
                        CornerRadius::same(CHIP_RADIUS),
                        Stroke::new(1.0, busy_border),
                        egui::StrokeKind::Inside,
                    );
                    let cp = p.with_clip_rect(busy_rect.shrink2(vec2(3.0, 2.0)));
                    cp.text(
                        pos2(busy_rect.left() + 5.0, busy_rect.top() + 3.0),
                        Align2::LEFT_TOP,
                        "Bận",
                        FontId::proportional(11.5),
                        busy_text,
                    );
                    let resp = ui.interact(
                        busy_rect,
                        ui.scope_id().with(("ov_busy", &ov.person.id, b_idx, day)),
                        egui::Sense::hover(),
                    );
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Bận"));
                    if resp.hovered() {
                        resp.on_hover_text("Bận");
                    }
                }
            }

            // Instant outlined draft block while Quick-create is open
            if let Some(draft) = opts.draft
                && !draft.all_day
                && draft.day == day
            {
                let top = grid_rect.top() + (draft.start_min as f32 / 60.0) * HOUR_H;
                let h = (((draft.end_min - draft.start_min).max(15) as f32) / 60.0 * HOUR_H - 1.0)
                    .max(18.0);
                let draft_rect = Rect::from_min_size(
                    pos2(col_left + 2.0, top),
                    vec2((col_w - 8.0).max(16.0), h),
                );
                p.rect_filled(
                    draft_rect,
                    CornerRadius::same(CHIP_RADIUS),
                    draft.color.gamma_multiply(0.16),
                );
                p.rect_stroke(
                    draft_rect,
                    CornerRadius::same(CHIP_RADIUS),
                    Stroke::new(2.0, draft.color),
                    egui::StrokeKind::Inside,
                );
                let label = if draft.title.trim().is_empty() {
                    "(Chưa có tiêu đề)"
                } else {
                    draft.title.trim()
                };
                let time_lbl = format_min_range(draft.start_min, draft.end_min);
                let dp = p.with_clip_rect(draft_rect.shrink2(vec2(4.0, 2.0)));
                dp.text(
                    pos2(draft_rect.left() + 6.0, draft_rect.top() + 3.0),
                    Align2::LEFT_TOP,
                    label,
                    FontId::proportional(12.0),
                    tokens.ink,
                );
                if h >= 36.0 {
                    dp.text(
                        pos2(draft_rect.left() + 6.0, draft_rect.top() + 19.0),
                        Align2::LEFT_TOP,
                        time_lbl,
                        FontId::proportional(10.5),
                        tokens.muted,
                    );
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

        // Empty-grid drag-to-create or click-to-create
        if drag_state.active.is_none() {
            if grid_resp.drag_started() {
                if let Some(pos) = ui
                    .input(|inp| inp.pointer.press_origin())
                    .or_else(|| grid_resp.interact_pointer_pos())
                    && let Some((day, min)) = pos_to_day_min(pos)
                {
                    let anchor_min = snap_15_floor(min);
                    drag_state.active = Some(ActiveDrag::Create {
                        anchor_day: day,
                        anchor_min,
                        current_min: (anchor_min + 30).min(24 * 60),
                    });
                }
            } else if grid_resp.clicked()
                && let Some(pos) = grid_resp.interact_pointer_pos()
                && let Some((day, min)) = pos_to_day_min(pos)
            {
                let start_min = snap_15_floor(min);
                let end_min = (start_min + 60).min(24 * 60);
                let col_idx = (day - start_day).num_days() as usize;
                let col_left = grid_rect.left() + GUTTER_W + col_idx as f32 * col_w;
                let top = grid_rect.top() + (start_min as f32 / 60.0) * HOUR_H;
                let h = ((end_min - start_min) as f32 / 60.0) * HOUR_H;
                let slot_rect = Rect::from_min_size(
                    pos2(col_left + 2.0, top),
                    vec2((col_w - 8.0).max(16.0), h),
                );
                result.quick_create_slot = Some((day, start_min, end_min, slot_rect));
            }
        }

        // Active drag update, ghost rendering, and drop completion
        let pointer_pos = ui.input(|inp| inp.pointer.latest_pos());
        let primary_down = ui.input(|inp| inp.pointer.primary_down());
        if let Some(active) = &mut drag_state.active {
            if let Some(pos) = pointer_pos {
                match active {
                    ActiveDrag::Create {
                        anchor_day,
                        anchor_min,
                        current_min,
                    } => {
                        if let Some((_, m)) = pos_to_day_min(pos) {
                            *current_min = snap_15(m);
                        }
                        let (s, e) = normalize_drag_range(*anchor_min, *current_min);
                        if let Some(col_idx) = days.iter().position(|d| d == anchor_day) {
                            let col_left = grid_rect.left() + GUTTER_W + col_idx as f32 * col_w;
                            let top = grid_rect.top() + (s as f32 / 60.0) * HOUR_H;
                            let h = (((e - s).max(15) as f32) / 60.0 * HOUR_H).max(18.0);
                            let preview_rect = Rect::from_min_size(
                                pos2(col_left + 2.0, top),
                                vec2((col_w - 8.0).max(16.0), h),
                            );
                            p.rect_filled(
                                preview_rect,
                                CornerRadius::same(CHIP_RADIUS),
                                tokens.accent.gamma_multiply(0.22),
                            );
                            p.rect_stroke(
                                preview_rect,
                                CornerRadius::same(CHIP_RADIUS),
                                Stroke::new(1.5, tokens.accent),
                                egui::StrokeKind::Inside,
                            );
                            p.text(
                                pos2(preview_rect.left() + 6.0, preview_rect.top() + 4.0),
                                Align2::LEFT_TOP,
                                format_min_range(s, e),
                                FontId::proportional(11.0),
                                tokens.accent,
                            );
                        }
                    }
                    ActiveDrag::Move {
                        occ,
                        duration_min,
                        grab_offset_min,
                        target_day,
                        target_start_min,
                        color,
                        ..
                    } => {
                        if let Some((d, m)) = pos_to_day_min(pos) {
                            *target_day = d;
                            let raw_start = snap_15(m) - *grab_offset_min;
                            *target_start_min = raw_start.clamp(0, 24 * 60 - *duration_min);
                        }
                        if let Some(col_idx) = days.iter().position(|d| d == target_day) {
                            let col_left = grid_rect.left() + GUTTER_W + col_idx as f32 * col_w;
                            let top = grid_rect.top() + (*target_start_min as f32 / 60.0) * HOUR_H;
                            let h = (*duration_min as f32 / 60.0 * HOUR_H - 1.0).max(18.0);
                            let lifted = Rect::from_min_size(
                                pos2(col_left + 2.0, top),
                                vec2((col_w - 8.0).max(16.0), h),
                            );
                            p.rect_filled(lifted, CornerRadius::same(CHIP_RADIUS), *color);
                            p.rect_stroke(
                                lifted,
                                CornerRadius::same(CHIP_RADIUS),
                                Stroke::new(1.5, tokens.ink),
                                egui::StrokeKind::Inside,
                            );
                            let fg = chip_text_color(*color);
                            let lp = p.with_clip_rect(lifted.shrink2(vec2(4.0, 2.0)));
                            lp.text(
                                pos2(lifted.left() + 6.0, lifted.top() + 3.0),
                                Align2::LEFT_TOP,
                                &occ.title,
                                FontId::proportional(12.0),
                                fg,
                            );
                            lp.text(
                                pos2(lifted.left() + 6.0, lifted.top() + 18.0),
                                Align2::LEFT_TOP,
                                format_min_range(
                                    *target_start_min,
                                    *target_start_min + *duration_min,
                                ),
                                FontId::proportional(10.5),
                                fg,
                            );
                        }
                    }
                    ActiveDrag::Resize {
                        occ,
                        day,
                        start_min,
                        current_end_min,
                        color,
                        ..
                    } => {
                        if let Some((_, m)) = pos_to_day_min(pos) {
                            *current_end_min = snap_15(m).max(*start_min + 15).min(24 * 60);
                        }
                        if let Some(col_idx) = days.iter().position(|d| d == day) {
                            let col_left = grid_rect.left() + GUTTER_W + col_idx as f32 * col_w;
                            let top = grid_rect.top() + (*start_min as f32 / 60.0) * HOUR_H;
                            let h = ((*current_end_min - *start_min) as f32 / 60.0 * HOUR_H - 1.0)
                                .max(18.0);
                            let ghost = Rect::from_min_size(
                                pos2(col_left + 2.0, top),
                                vec2((col_w - 8.0).max(16.0), h),
                            );
                            p.rect_filled(
                                ghost,
                                CornerRadius::same(CHIP_RADIUS),
                                color.gamma_multiply(0.85),
                            );
                            p.rect_stroke(
                                ghost,
                                CornerRadius::same(CHIP_RADIUS),
                                Stroke::new(1.5, tokens.ink),
                                egui::StrokeKind::Inside,
                            );
                            let fg = chip_text_color(*color);
                            let lp = p.with_clip_rect(ghost.shrink2(vec2(4.0, 2.0)));
                            lp.text(
                                pos2(ghost.left() + 6.0, ghost.top() + 3.0),
                                Align2::LEFT_TOP,
                                &occ.title,
                                FontId::proportional(12.0),
                                fg,
                            );
                            lp.text(
                                pos2(ghost.left() + 6.0, ghost.top() + 18.0),
                                Align2::LEFT_TOP,
                                format_min_range(*start_min, *current_end_min),
                                FontId::proportional(10.5),
                                fg,
                            );
                        }
                    }
                }
            }

            if !primary_down {
                let finished = drag_state.active.take().unwrap();
                match finished {
                    ActiveDrag::Create {
                        anchor_day,
                        anchor_min,
                        current_min,
                    } => {
                        let (s, e) = normalize_drag_range(anchor_min, current_min);
                        if let Some(col_idx) = days.iter().position(|d| *d == anchor_day) {
                            let col_left = grid_rect.left() + GUTTER_W + col_idx as f32 * col_w;
                            let top = grid_rect.top() + (s as f32 / 60.0) * HOUR_H;
                            let h = ((e - s) as f32 / 60.0) * HOUR_H;
                            let slot_rect = Rect::from_min_size(
                                pos2(col_left + 2.0, top),
                                vec2((col_w - 8.0).max(16.0), h),
                            );
                            result.quick_create_slot = Some((anchor_day, s, e, slot_rect));
                        }
                    }
                    ActiveDrag::Move {
                        occ,
                        orig_day,
                        orig_start_min,
                        duration_min,
                        target_day,
                        target_start_min,
                        ..
                    } => {
                        if target_day != orig_day || target_start_min != orig_start_min {
                            let new_start = min_to_datetime(target_day, target_start_min);
                            let new_end = new_start + Duration::minutes(duration_min as i64);
                            result.move_event = Some(MoveEventRequest {
                                occ,
                                new_start,
                                new_end,
                            });
                        }
                    }
                    ActiveDrag::Resize {
                        occ,
                        day,
                        orig_end_min,
                        current_end_min,
                        ..
                    } => {
                        if current_end_min != orig_end_min {
                            let new_end = min_to_datetime(day, current_end_min);
                            result.resize_event = Some(ResizeEventRequest { occ, new_end });
                        }
                    }
                }
            }
        }
    });

    result
}

fn normalize_drag_range(anchor_min: i32, current_min: i32) -> (i32, i32) {
    if (current_min - anchor_min).abs() < 15 {
        (anchor_min, (anchor_min + 60).min(24 * 60))
    } else if current_min >= anchor_min {
        (anchor_min, current_min.min(24 * 60))
    } else {
        (current_min.max(0), anchor_min)
    }
}

fn min_to_datetime(day: NaiveDate, minutes: i32) -> NaiveDateTime {
    let clamped = minutes.clamp(0, 24 * 60);
    let extra_days = clamped / (24 * 60);
    let rem = clamped % (24 * 60);
    let date = day + Duration::days(extra_days as i64);
    let time = NaiveTime::from_hms_opt((rem / 60) as u32, (rem % 60) as u32, 0).unwrap();
    NaiveDateTime::new(date, time)
}

fn format_min_range(start_min: i32, end_min: i32) -> String {
    let sh = (start_min / 60).clamp(0, 24);
    let sm = start_min % 60;
    let eh = (end_min / 60).clamp(0, 24);
    let em = end_min % 60;
    format!("{sh:02}:{sm:02} – {eh:02}:{em:02}")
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
