//! D3 dialogs and panels: `.ics` import/export dialog and Bell invitation list.

use crate::cache::{EventRevision, MutationKind, QueuedMutation};
use crate::data::{AttendeeAnswer, Calendar, CalendarSource, EffectiveRole, Occurrence, When};
use crate::icons::{Icon, icon_button};
use crate::theme::ThemeTokens;
use crate::views::format_dd_mm_yyyy;
use egui::{Align2, Color32, CornerRadius, Frame, Key, Margin, Pos2, Rect, RichText, Stroke, vec2};
use std::path::PathBuf;
use vietcal_client::Reply;

#[derive(Debug, Clone, Default)]
pub struct IcsDialogState {
    pub open: bool,
    pub export_calendar_id: String,
    pub import_calendar_id: String,
    pub status: Option<String>,
    pub error: Option<String>,
    pub busy: bool,
    /// Optional override for headless tests (skips native OS file dialog).
    pub pending_export_path: Option<PathBuf>,
    /// Optional override for headless tests (skips native OS file dialog).
    pub pending_import_source: Option<String>,
}

impl IcsDialogState {
    pub fn open_with(&mut self, calendars: &[Calendar]) {
        self.open = true;
        self.status = None;
        self.error = None;
        self.busy = false;
        if self.export_calendar_id.is_empty() {
            self.export_calendar_id = calendars
                .iter()
                .find(|c| c.effective_role != EffectiveRole::Busy)
                .map(|c| c.id.clone())
                .unwrap_or_default();
        }
        if self.import_calendar_id.is_empty() {
            self.import_calendar_id = calendars
                .iter()
                .find(|c| {
                    matches!(
                        c.effective_role,
                        EffectiveRole::Edit | EffectiveRole::Manage
                    )
                })
                .map(|c| c.id.clone())
                .unwrap_or_default();
        }
    }
}

pub fn show_ics_dialog(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    calendars: &[Calendar],
    source: &mut dyn CalendarSource,
    state: &mut IcsDialogState,
) {
    if !state.open {
        return;
    }

    if let Some(res) = source.take_ics_export() {
        state.busy = false;
        match res {
            Ok((cal_id, ics_text)) => {
                let cal_name = calendars
                    .iter()
                    .find(|c| c.id == cal_id)
                    .map(|c| c.name.as_str())
                    .unwrap_or("lich");
                let default_name = format!("{}.ics", sanitize_filename(cal_name));
                let target_path = state.pending_export_path.take().or_else(|| {
                    rfd::FileDialog::new()
                        .set_file_name(&default_name)
                        .add_filter("iCalendar", &["ics"])
                        .save_file()
                });
                if let Some(path) = target_path {
                    match std::fs::write(&path, ics_text) {
                        Ok(()) => {
                            state.status = Some(format!(
                                "Đã xuất tệp {}",
                                path.file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or(&default_name)
                            ));
                            state.error = None;
                        }
                        Err(e) => {
                            state.error = Some(format!("Không thể ghi tệp: {e}"));
                        }
                    }
                }
            }
            Err(err) => {
                state.error = Some(err);
            }
        }
    }

    if let Some(res) = source.take_ics_import() {
        state.busy = false;
        match res {
            Ok(imp) => {
                state.status = Some(format!(
                    "Đã nhập {} sự kiện (bỏ qua {}).",
                    imp.created, imp.skipped
                ));
                state.error = None;
            }
            Err(err) => {
                state.error = Some(err);
            }
        }
    }

    let readable: Vec<&Calendar> = calendars
        .iter()
        .filter(|c| c.effective_role != EffectiveRole::Busy)
        .collect();
    let writable: Vec<&Calendar> = calendars
        .iter()
        .filter(|c| {
            matches!(
                c.effective_role,
                EffectiveRole::Edit | EffectiveRole::Manage
            )
        })
        .collect();

    let mut close = false;
    egui::Window::new("Nhập / xuất .ics")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            Frame::new()
                .fill(tokens.surface)
                .stroke(Stroke::new(1.0, tokens.line))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.set_width(380.0);

            ui.label(
                RichText::new("Xuất lịch (.ics)")
                    .size(14.0)
                    .color(tokens.ink),
            );
            ui.add_space(4.0);
            let export_name = readable
                .iter()
                .find(|c| c.id == state.export_calendar_id)
                .map(|c| c.name.as_str())
                .unwrap_or("Chọn lịch");
            let exp_cb = egui::ComboBox::from_id_salt("ics_export_cal")
                .selected_text(export_name)
                .show_ui(ui, |ui| {
                    for c in &readable {
                        ui.selectable_value(&mut state.export_calendar_id, c.id.clone(), &c.name);
                    }
                });
            exp_cb
                .response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Lịch xuất"));

            ui.add_space(6.0);
            let export_btn = egui::Button::new(
                RichText::new("Xuất .ics")
                    .size(13.0)
                    .color(tokens.accent_ink),
            )
            .fill(tokens.accent)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(16))
            .min_size(vec2(96.0, 30.0));
            if ui
                .add_enabled(
                    !state.export_calendar_id.is_empty() && !state.busy,
                    export_btn,
                )
                .clicked()
            {
                state.busy = true;
                state.status = None;
                state.error = None;
                source.export_ics(&state.export_calendar_id, ctx);
            }

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(10.0);

            ui.label(
                RichText::new("Nhập lịch (.ics)")
                    .size(14.0)
                    .color(tokens.ink),
            );
            ui.add_space(4.0);
            let import_name = writable
                .iter()
                .find(|c| c.id == state.import_calendar_id)
                .map(|c| c.name.as_str())
                .unwrap_or("Chọn lịch");
            let imp_cb = egui::ComboBox::from_id_salt("ics_import_cal")
                .selected_text(import_name)
                .show_ui(ui, |ui| {
                    for c in &writable {
                        ui.selectable_value(&mut state.import_calendar_id, c.id.clone(), &c.name);
                    }
                });
            imp_cb
                .response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Lịch nhập"));

            ui.add_space(6.0);
            let import_btn =
                egui::Button::new(RichText::new("Chọn tệp .ics").size(13.0).color(tokens.ink))
                    .fill(tokens.field)
                    .stroke(Stroke::new(1.0, tokens.line))
                    .corner_radius(CornerRadius::same(16))
                    .min_size(vec2(116.0, 30.0));
            if ui
                .add_enabled(
                    !state.import_calendar_id.is_empty() && !state.busy,
                    import_btn,
                )
                .clicked()
            {
                let content = state.pending_import_source.take().or_else(|| {
                    let path = rfd::FileDialog::new()
                        .add_filter("iCalendar", &["ics"])
                        .pick_file()?;
                    std::fs::read_to_string(path).ok()
                });
                if let Some(ics_text) = content {
                    state.busy = true;
                    state.status = None;
                    state.error = None;
                    source.import_ics(&state.import_calendar_id, ics_text, ctx);
                }
            }

            if let Some(status) = &state.status {
                ui.add_space(8.0);
                ui.label(RichText::new(status).size(12.5).color(tokens.accent));
            }
            if let Some(err) = &state.error {
                ui.add_space(8.0);
                ui.label(RichText::new(err).size(12.5).color(tokens.now));
            }

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Đóng").size(13.0).color(tokens.ink))
                                .fill(tokens.field)
                                .stroke(Stroke::new(1.0, tokens.line))
                                .corner_radius(CornerRadius::same(16))
                                .min_size(vec2(72.0, 30.0)),
                        )
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
        });

    if close || ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.open = false;
    }
}

pub enum BellPanelAction {
    None,
    OpenEvent(Occurrence),
    Rsvp { event_id: String, reply: Reply },
    Close,
}

pub fn show_bell_panel(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    anchor: Rect,
    invitations: &[Occurrence],
) -> BellPanelAction {
    let mut action = BellPanelAction::None;
    let screen = ctx.content_rect();
    let w = 360.0;
    let pos = Pos2::new(
        (anchor.right() - w).clamp(8.0, (screen.right() - w - 8.0).max(8.0)),
        anchor.bottom() + 6.0,
    );

    let area_resp = egui::Area::new(egui::Id::NULL.with("bell_invitations_panel"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            Frame::new()
                .fill(tokens.surface)
                .stroke(Stroke::new(1.0, tokens.line))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width(w - 28.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Lời mời & Thông báo")
                                .size(14.5)
                                .color(tokens.ink),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                28.0,
                                Icon::Close,
                                tokens.muted,
                                tokens.field,
                                "Đóng",
                            )
                            .clicked()
                            {
                                action = BellPanelAction::Close;
                            }
                        });
                    });
                    ui.add_space(6.0);

                    if invitations.is_empty() {
                        ui.label(
                            RichText::new("Không có lời mời nào.")
                                .size(13.0)
                                .color(tokens.muted),
                        );
                    } else {
                        for inv in invitations {
                            Frame::new()
                                .fill(tokens.field)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.set_width(w - 48.0);
                                    let open_resp = ui.add(
                                        egui::Button::new(
                                            RichText::new(&inv.title).size(13.5).color(tokens.ink),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE),
                                    );
                                    open_resp.widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::Role::Button,
                                            true,
                                            format!("Mở lời mời: {}", inv.title),
                                        )
                                    });
                                    if open_resp.clicked() {
                                        action = BellPanelAction::OpenEvent(inv.clone());
                                    }
                                    let when_text = match &inv.when {
                                        When::AllDay { start_date, .. } => {
                                            format!("{} · Cả ngày", format_dd_mm_yyyy(*start_date))
                                        }
                                        When::Timed { start, end } => format!(
                                            "{} · {}–{}",
                                            format_dd_mm_yyyy(start.date()),
                                            start.format("%H:%M"),
                                            end.format("%H:%M")
                                        ),
                                    };
                                    ui.label(
                                        RichText::new(when_text).size(12.0).color(tokens.muted),
                                    );
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        for (reply, ans_match, label) in [
                                            (Reply::Yes, AttendeeAnswer::Yes, "Có"),
                                            (Reply::No, AttendeeAnswer::No, "Không"),
                                            (Reply::Maybe, AttendeeAnswer::Maybe, "Có thể"),
                                        ] {
                                            let active = inv.answer == ans_match;
                                            let btn = egui::Button::new(
                                                RichText::new(label).size(12.0).color(if active {
                                                    tokens.accent_ink
                                                } else {
                                                    tokens.ink
                                                }),
                                            )
                                            .fill(if active {
                                                tokens.accent
                                            } else {
                                                tokens.surface
                                            })
                                            .stroke(Stroke::new(1.0, tokens.line))
                                            .corner_radius(CornerRadius::same(12));
                                            if ui.add(btn).clicked() {
                                                action = BellPanelAction::Rsvp {
                                                    event_id: inv.event_id.clone(),
                                                    reply,
                                                };
                                            }
                                        }
                                    });
                                });
                            ui.add_space(6.0);
                        }
                    }
                });
        });

    if matches!(action, BellPanelAction::None) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            action = BellPanelAction::Close;
        } else if ctx.input(|i| i.pointer.any_click()) {
            let pos_click = ctx.input(|i| i.pointer.interact_pos()).unwrap_or_default();
            if !area_resp.response.rect.contains(pos_click) && !anchor.contains(pos_click) {
                action = BellPanelAction::Close;
            }
        }
    }

    action
}

fn sanitize_filename(name: &str) -> String {
    let out: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "lich".to_string()
    } else {
        trimmed.to_string()
    }
}

pub enum ConflictAction {
    None,
    KeepLocal,
    UseServer,
    OpenHistory(String),
}

pub fn show_conflict_dialog(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    conflict: &QueuedMutation,
) -> ConflictAction {
    let mut action = ConflictAction::None;
    egui::Window::new("Xung đột đồng bộ (409)")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            Frame::new()
                .fill(tokens.surface)
                .stroke(Stroke::new(1.0, tokens.now))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.set_width(400.0);
            let kind_label = match conflict.kind {
                MutationKind::Create => "Tạo sự kiện",
                MutationKind::Update => "Cập nhật sự kiện",
                MutationKind::Delete => "Xóa sự kiện",
            };
            ui.label(
                RichText::new(format!(
                    "{kind_label} bị xung đột với thay đổi mới hơn trên máy chủ (HTTP 409)."
                ))
                .size(13.5)
                .color(tokens.ink),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "Thời điểm lưu ngoại tuyến: {}",
                    conflict.created_at
                ))
                .size(12.0)
                .color(tokens.muted),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if let Some(ev_id) = &conflict.event_id
                    && ui
                        .add(
                            egui::Button::new(
                                RichText::new("Xem lịch sử").size(12.5).color(tokens.accent),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        )
                        .clicked()
                {
                    action = ConflictAction::OpenHistory(ev_id.clone());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Giữ bản cục bộ")
                                    .size(13.0)
                                    .color(tokens.accent_ink),
                            )
                            .fill(tokens.accent)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(16)),
                        )
                        .clicked()
                    {
                        action = ConflictAction::KeepLocal;
                    }
                    ui.add_space(6.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Dùng bản máy chủ")
                                    .size(13.0)
                                    .color(tokens.ink),
                            )
                            .fill(tokens.field)
                            .stroke(Stroke::new(1.0, tokens.line))
                            .corner_radius(CornerRadius::same(16)),
                        )
                        .clicked()
                    {
                        action = ConflictAction::UseServer;
                    }
                });
            });
        });
    action
}

#[derive(Debug, Clone, Default)]
pub struct HistoryDialogState {
    pub open: bool,
    pub event_id: String,
    pub event_title: String,
}

pub enum HistoryAction {
    None,
    Restore(Box<EventRevision>),
    Close,
}

pub fn show_history_dialog(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    state: &HistoryDialogState,
    revisions: &[EventRevision],
) -> HistoryAction {
    if !state.open {
        return HistoryAction::None;
    }
    let mut action = HistoryAction::None;
    egui::Window::new("Lịch sử phiên bản")
        .collapsible(false)
        .resizable(true)
        .default_size(vec2(440.0, 380.0))
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            Frame::new()
                .fill(tokens.surface)
                .stroke(Stroke::new(1.0, tokens.line))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.label(
                RichText::new(&state.event_title)
                    .size(15.0)
                    .color(tokens.ink),
            );
            ui.add_space(8.0);
            if revisions.is_empty() {
                ui.label(
                    RichText::new("Chưa có phiên bản cục bộ nào được lưu.")
                        .size(13.0)
                        .color(tokens.muted),
                );
            } else {
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for rev in revisions {
                            Frame::new()
                                .fill(tokens.field)
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.set_width(390.0);
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(&rev.event.title)
                                                    .size(13.5)
                                                    .color(tokens.ink),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} · {}",
                                                    rev.saved_at, rev.summary
                                                ))
                                                .size(11.5)
                                                .color(tokens.muted),
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let btn = egui::Button::new(
                                                    RichText::new("Khôi phục")
                                                        .size(12.5)
                                                        .color(tokens.accent_ink),
                                                )
                                                .fill(tokens.accent)
                                                .stroke(Stroke::NONE)
                                                .corner_radius(CornerRadius::same(14));
                                                let resp = ui.add(btn);
                                                resp.widget_info(|| {
                                                    egui::WidgetInfo::labeled(
                                                        egui::Role::Button,
                                                        true,
                                                        format!(
                                                            "Khôi phục phiên bản: {}",
                                                            rev.event.title
                                                        ),
                                                    )
                                                });
                                                if resp.clicked() {
                                                    action = HistoryAction::Restore(Box::new(
                                                        rev.clone(),
                                                    ));
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    });
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Đóng").size(13.0).color(tokens.ink))
                                .fill(tokens.field)
                                .stroke(Stroke::new(1.0, tokens.line))
                                .corner_radius(CornerRadius::same(16)),
                        )
                        .clicked()
                    {
                        action = HistoryAction::Close;
                    }
                });
            });
        });
    if matches!(action, HistoryAction::None) && ctx.input(|i| i.key_pressed(Key::Escape)) {
        action = HistoryAction::Close;
    }
    action
}
