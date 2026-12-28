//! D3 dialogs and panels: `.ics` import/export dialog and Bell invitation list.

use crate::cache::{EventRevision, MutationKind, QueuedMutation};
use crate::data::{AttendeeAnswer, Calendar, CalendarSource, EffectiveRole, Occurrence, When};
use crate::fonts::font_bold;
use crate::icons::{Icon, icon_button};
use crate::theme::{ThemeTokens, ds};
use crate::views::format_dd_mm_yyyy;
use crate::widgets::vs::{
    VsButtonVariant, VsTone, vs_badge, vs_button, vs_chip, vs_dialog_frame, vs_menu_frame,
    vs_message,
};
use egui::{Align2, Color32, CornerRadius, Frame, Key, Margin, Pos2, Rect, RichText, Stroke, vec2};
use std::path::PathBuf;
use vietcal_client::{BirthdayCalendar, Contact, ContactInput, PendingInvitation, Reply};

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
        .frame(vs_dialog_frame(tokens))
        .show(ctx, |ui| {
            ui.set_width(400.0);

            ui.label(
                RichText::new("Xuất lịch (.ics)")
                    .font(font_bold(ds::TEXT_SMALL))
                    .color(tokens.heading),
            );
            ui.add_space(6.0);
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

            ui.add_space(8.0);
            let export_clicked = ui
                .add_enabled_ui(!state.export_calendar_id.is_empty() && !state.busy, |ui| {
                    vs_button(
                        ui,
                        tokens,
                        "Xuất .ics",
                        VsButtonVariant::Primary,
                        112.0,
                        true,
                    )
                    .clicked()
                })
                .inner;
            if export_clicked {
                state.busy = true;
                state.status = None;
                state.error = None;
                source.export_ics(&state.export_calendar_id, ctx);
            }

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(12.0);

            ui.label(
                RichText::new("Nhập lịch (.ics)")
                    .font(font_bold(ds::TEXT_SMALL))
                    .color(tokens.heading),
            );
            ui.add_space(6.0);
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

            ui.add_space(8.0);
            let import_clicked = ui
                .add_enabled_ui(!state.import_calendar_id.is_empty() && !state.busy, |ui| {
                    vs_button(
                        ui,
                        tokens,
                        "Chọn tệp .ics",
                        VsButtonVariant::Secondary,
                        136.0,
                        true,
                    )
                    .clicked()
                })
                .inner;
            if import_clicked {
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
                ui.add_space(10.0);
                vs_message(ui, tokens, VsTone::Ok, status, |_| {});
            }
            if let Some(err) = &state.error {
                ui.add_space(10.0);
                vs_message(ui, tokens, VsTone::Error, err, |_| {});
            }

            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if vs_button(ui, tokens, "Đóng", VsButtonVariant::Secondary, 84.0, true)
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
    Rsvp {
        event_id: String,
        reply: Reply,
    },
    ApprovePending {
        event_id: String,
        trust_sender: bool,
    },
    RejectPending {
        event_id: String,
    },
    Close,
}

pub fn show_bell_panel(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    anchor: Rect,
    invitations: &[Occurrence],
    pending: &[PendingInvitation],
) -> BellPanelAction {
    let mut action = BellPanelAction::None;
    let screen = ctx.content_rect();
    let w = 360.0;
    let min_x = screen.left() + 8.0;
    let max_x = (screen.right() - w - 8.0).max(min_x);
    let pos = Pos2::new(
        if anchor.is_finite() {
            (anchor.right() - w).clamp(min_x, max_x)
        } else {
            max_x
        },
        if anchor.is_finite() {
            anchor.bottom() + 6.0
        } else {
            screen.top() + 8.0
        },
    );

    let area_resp = egui::Area::new(egui::Id::NULL.with("bell_invitations_panel"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            vs_menu_frame(tokens)
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.set_width(w - 32.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Lời mời & Thông báo")
                                .font(font_bold(15.0))
                                .color(tokens.heading),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                28.0,
                                Icon::Close,
                                tokens.muted_fg,
                                tokens.muted_bg,
                                "Đóng",
                            )
                            .clicked()
                            {
                                action = BellPanelAction::Close;
                            }
                        });
                    });
                    ui.add_space(8.0);

                    if !pending.is_empty() {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Chờ duyệt (người gửi lạ)")
                                    .font(font_bold(12.5))
                                    .color(tokens.wait_fg),
                            );
                            vs_badge(ui, tokens, &format!("{} chờ", pending.len()), VsTone::Warn);
                        });
                        ui.add_space(6.0);
                        for p in pending {
                            Frame::new()
                                .fill(tokens.wait_bg)
                                .stroke(Stroke::new(1.0, tokens.warn_line))
                                .corner_radius(ds::RADIUS_SM)
                                .inner_margin(Margin::symmetric(12, 10))
                                .show(ui, |ui| {
                                    ui.set_width(w - 56.0);
                                    ui.label(
                                        RichText::new(&p.title)
                                            .font(font_bold(13.5))
                                            .color(tokens.heading),
                                    );
                                    let sender = if p.organizer_name.is_empty() {
                                        p.organizer_email.clone()
                                    } else {
                                        format!("{} ({})", p.organizer_name, p.organizer_email)
                                    };
                                    ui.label(
                                        RichText::new(format!("Từ: {sender}"))
                                            .size(12.0)
                                            .color(tokens.wait_fg),
                                    );
                                    let trust_id =
                                        ui.scope_id().with(("trust_sender_chk", &p.event_id));
                                    let mut trust = ui
                                        .ctx()
                                        .data_mut(|d| *d.get_temp_mut_or_default::<bool>(trust_id));
                                    if ui
                                        .checkbox(&mut trust, "Luôn tin cậy người gửi này")
                                        .changed()
                                    {
                                        ui.ctx().data_mut(|d| d.insert_temp(trust_id, trust));
                                    }
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        if vs_button(
                                            ui,
                                            tokens,
                                            "Duyệt",
                                            VsButtonVariant::Primary,
                                            72.0,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            action = BellPanelAction::ApprovePending {
                                                event_id: p.event_id.clone(),
                                                trust_sender: trust,
                                            };
                                        }
                                        if vs_button(
                                            ui,
                                            tokens,
                                            "Từ chối",
                                            VsButtonVariant::Danger,
                                            72.0,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            action = BellPanelAction::RejectPending {
                                                event_id: p.event_id.clone(),
                                            };
                                        }
                                    });
                                });
                            ui.add_space(8.0);
                        }
                    }

                    if invitations.is_empty() && pending.is_empty() {
                        ui.label(
                            RichText::new("Không có lời mời nào.")
                                .size(13.0)
                                .color(tokens.muted_fg),
                        );
                    } else if !invitations.is_empty() {
                        for inv in invitations {
                            Frame::new()
                                .fill(tokens.bg)
                                .stroke(Stroke::new(1.0, tokens.border))
                                .corner_radius(ds::RADIUS_SM)
                                .inner_margin(Margin::symmetric(12, 10))
                                .show(ui, |ui| {
                                    ui.set_width(w - 56.0);
                                    let open_resp = ui.add(
                                        egui::Button::new(
                                            RichText::new(&inv.title)
                                                .font(font_bold(13.5))
                                                .color(tokens.heading),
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
                                        RichText::new(when_text).size(12.0).color(tokens.muted_fg),
                                    );
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        for (reply, ans_match, label) in [
                                            (Reply::Yes, AttendeeAnswer::Yes, "Có"),
                                            (Reply::No, AttendeeAnswer::No, "Không"),
                                            (Reply::Maybe, AttendeeAnswer::Maybe, "Có thể"),
                                        ] {
                                            let active = inv.answer == ans_match;
                                            if vs_chip(ui, tokens, label, active, true).clicked() {
                                                action = BellPanelAction::Rsvp {
                                                    event_id: inv.event_id.clone(),
                                                    reply,
                                                };
                                            }
                                        }
                                    });
                                });
                            ui.add_space(8.0);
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
        .frame(vs_dialog_frame(tokens))
        .show(ctx, |ui| {
            ui.set_width(420.0);
            let kind_label = match conflict.kind {
                MutationKind::Create => "Tạo sự kiện",
                MutationKind::Update => "Cập nhật sự kiện",
                MutationKind::Delete => "Xóa sự kiện",
            };
            vs_message(
                ui,
                tokens,
                VsTone::Error,
                &format!("{kind_label} bị xung đột với thay đổi mới hơn trên máy chủ (HTTP 409)."),
                |_| {},
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "Thời điểm lưu ngoại tuyến: {}",
                    conflict.created_at
                ))
                .size(12.5)
                .color(tokens.muted_fg),
            );
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if let Some(ev_id) = &conflict.event_id
                    && ui
                        .add(
                            egui::Button::new(
                                RichText::new("Xem lịch sử")
                                    .font(font_bold(13.0))
                                    .color(tokens.link_color()),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        )
                        .clicked()
                {
                    action = ConflictAction::OpenHistory(ev_id.clone());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if vs_button(
                        ui,
                        tokens,
                        "Giữ bản cục bộ",
                        VsButtonVariant::Primary,
                        120.0,
                        true,
                    )
                    .clicked()
                    {
                        action = ConflictAction::KeepLocal;
                    }
                    ui.add_space(8.0);
                    if vs_button(
                        ui,
                        tokens,
                        "Dùng bản máy chủ",
                        VsButtonVariant::Secondary,
                        132.0,
                        true,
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
        .default_size(vec2(460.0, 400.0))
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(vs_dialog_frame(tokens))
        .show(ctx, |ui| {
            ui.label(
                RichText::new(&state.event_title)
                    .font(font_bold(15.5))
                    .color(tokens.heading),
            );
            ui.add_space(10.0);
            if revisions.is_empty() {
                ui.label(
                    RichText::new("Chưa có phiên bản cục bộ nào được lưu.")
                        .size(13.0)
                        .color(tokens.muted_fg),
                );
            } else {
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for rev in revisions {
                            Frame::new()
                                .fill(tokens.bg)
                                .stroke(Stroke::new(1.0, tokens.border))
                                .corner_radius(ds::RADIUS_SM)
                                .inner_margin(Margin::symmetric(12, 10))
                                .show(ui, |ui| {
                                    ui.set_width(400.0);
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(&rev.event.title)
                                                    .font(font_bold(13.5))
                                                    .color(tokens.heading),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} · {}",
                                                    rev.saved_at, rev.summary
                                                ))
                                                .size(12.0)
                                                .color(tokens.muted_fg),
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let resp = vs_button(
                                                    ui,
                                                    tokens,
                                                    "Khôi phục",
                                                    VsButtonVariant::Primary,
                                                    88.0,
                                                    true,
                                                );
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
                            ui.add_space(6.0);
                        }
                    });
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if vs_button(ui, tokens, "Đóng", VsButtonVariant::Secondary, 84.0, true)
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

#[derive(Debug, Clone)]
pub struct ContactsDialogState {
    pub open: bool,
    pub editing_id: Option<String>,
    pub name: String,
    pub email: String,
    pub has_birthday: bool,
    pub birthday_calendar: BirthdayCalendar,
    pub birthday_day: i64,
    pub birthday_month: i64,
    pub birthday_year: String,
    pub birthday_leap_month: bool,
    pub status: Option<String>,
    pub error: Option<String>,
}

impl Default for ContactsDialogState {
    fn default() -> Self {
        Self {
            open: false,
            editing_id: None,
            name: String::new(),
            email: String::new(),
            has_birthday: false,
            birthday_calendar: BirthdayCalendar::Solar,
            birthday_day: 1,
            birthday_month: 1,
            birthday_year: String::new(),
            birthday_leap_month: false,
            status: None,
            error: None,
        }
    }
}

impl ContactsDialogState {
    pub fn reset_form(&mut self) {
        self.editing_id = None;
        self.name.clear();
        self.email.clear();
        self.has_birthday = false;
        self.birthday_calendar = BirthdayCalendar::Solar;
        self.birthday_day = 1;
        self.birthday_month = 1;
        self.birthday_year.clear();
        self.birthday_leap_month = false;
        self.error = None;
    }

    pub fn load_contact(&mut self, c: &Contact) {
        self.editing_id = Some(c.id.clone());
        self.name = c.name.clone();
        self.email = c.email.clone();
        self.has_birthday = c.birthday_month.is_some() && c.birthday_day.is_some();
        self.birthday_calendar = c.birthday_calendar.unwrap_or(BirthdayCalendar::Solar);
        self.birthday_day = c.birthday_day.unwrap_or(1);
        self.birthday_month = c.birthday_month.unwrap_or(1);
        self.birthday_year = c.birthday_year.map(|y| y.to_string()).unwrap_or_default();
        self.birthday_leap_month = c.birthday_leap_month.unwrap_or(false);
        self.error = None;
    }

    pub fn build_input(&self) -> Result<ContactInput, String> {
        let name = self.name.trim();
        let email = self.email.trim();
        if name.is_empty() {
            return Err("Vui lòng nhập tên liên hệ.".to_string());
        }
        if !email.contains('@') || email.contains(char::is_whitespace) {
            return Err("Email không hợp lệ.".to_string());
        }
        if !self.has_birthday {
            return Ok(ContactInput {
                name: name.to_string(),
                email: email.to_string(),
                birthday_month: None,
                birthday_day: None,
                birthday_year: None,
                birthday_calendar: None,
                birthday_leap_month: None,
            });
        }
        let year = if self.birthday_year.trim().is_empty() {
            None
        } else {
            let y: i64 = self
                .birthday_year
                .trim()
                .parse()
                .map_err(|_| "Năm sinh phải là số (1900–2099).".to_string())?;
            if !(1900..=2099).contains(&y) {
                return Err("Năm sinh phải từ 1900 đến 2099.".to_string());
            }
            Some(y)
        };
        let max_day = match self.birthday_calendar {
            BirthdayCalendar::Lunar => 30,
            BirthdayCalendar::Solar => match self.birthday_month {
                2 => match year {
                    Some(y) if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
                    Some(_) => 28,
                    None => 29,
                },
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            },
        };
        if !(1..=max_day).contains(&self.birthday_day) {
            return Err(format!("Ngày sinh không hợp lệ (1–{max_day})."));
        }
        Ok(ContactInput {
            name: name.to_string(),
            email: email.to_string(),
            birthday_month: Some(self.birthday_month),
            birthday_day: Some(self.birthday_day),
            birthday_year: year,
            birthday_calendar: Some(self.birthday_calendar),
            birthday_leap_month: Some(
                self.birthday_calendar == BirthdayCalendar::Lunar && self.birthday_leap_month,
            ),
        })
    }
}

pub fn format_contact_birthday(c: &Contact) -> Option<String> {
    let (m, d) = (c.birthday_month?, c.birthday_day?);
    let cal = c.birthday_calendar.unwrap_or(BirthdayCalendar::Solar);
    let leap = if cal == BirthdayCalendar::Lunar && c.birthday_leap_month == Some(true) {
        "N"
    } else {
        ""
    };
    let year = c.birthday_year.map(|y| format!("/{y}")).unwrap_or_default();
    let suffix = match cal {
        BirthdayCalendar::Lunar => " âm lịch",
        BirthdayCalendar::Solar => " dương lịch",
    };
    Some(format!("{d}/{m}{leap}{year}{suffix}"))
}

pub fn show_contacts_dialog(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    source: &mut dyn CalendarSource,
    state: &mut ContactsDialogState,
) {
    if !state.open {
        return;
    }
    if let Some(feedback) = source.take_contact_feedback() {
        match feedback {
            Ok(msg) => {
                state.status = Some(msg);
                state.error = None;
                state.reset_form();
            }
            Err(err) => {
                state.error = Some(err);
                state.status = None;
            }
        }
    }

    let mut close = false;
    let mut pending_save: Option<(Option<String>, ContactInput)> = None;
    let mut pending_delete: Option<String> = None;
    let contacts: Vec<Contact> = source.contacts().to_vec();

    // As tall as the list needs, up to the app window.
    let height = (ctx.content_rect().height() - 80.0).max(300.0);
    egui::Window::new("Danh bạ & Sinh nhật")
        .id(egui::Id::NULL.with("contacts_birthdays_dialog"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .fixed_size(vec2(500.0, height))
        .frame(
            Frame::new()
                .fill(tokens.surface_elevated)
                .stroke(Stroke::new(1.0, tokens.line))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(16)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Danh bạ & Sinh nhật")
                        .size(16.0)
                        .strong()
                        .color(tokens.ink),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, 26.0, Icon::Close, tokens.muted, tokens.field, "Đóng")
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
            ui.label(
                RichText::new(
                    "Lưu sinh nhật dương lịch hoặc âm lịch để tự động hiện trên lớp phủ \"Sinh nhật\".",
                )
                .size(12.0)
                .color(tokens.muted),
            );
            ui.add_space(8.0);

            // Form frame
            Frame::new()
                .fill(tokens.field)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    let heading = if state.editing_id.is_some() {
                        "Chỉnh sửa liên hệ"
                    } else {
                        "Thêm liên hệ mới"
                    };
                    ui.label(RichText::new(heading).size(13.0).strong().color(tokens.ink));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Tên:").size(12.5).color(tokens.muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut state.name)
                                .hint_text("Nguyễn Văn A")
                                .desired_width(160.0),
                        );
                        ui.label(RichText::new("Email:").size(12.5).color(tokens.muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut state.email)
                                .hint_text("ten@congty.vn")
                                .desired_width(190.0),
                        );
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut state.has_birthday, "Có sinh nhật");
                        if state.has_birthday {
                            egui::ComboBox::from_id_salt("contact_bday_cal")
                                .selected_text(match state.birthday_calendar {
                                    BirthdayCalendar::Solar => "Dương lịch",
                                    BirthdayCalendar::Lunar => "Âm lịch",
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut state.birthday_calendar,
                                        BirthdayCalendar::Solar,
                                        "Dương lịch",
                                    );
                                    ui.selectable_value(
                                        &mut state.birthday_calendar,
                                        BirthdayCalendar::Lunar,
                                        "Âm lịch",
                                    );
                                });
                            if state.birthday_calendar == BirthdayCalendar::Lunar
                                && state.birthday_day > 30
                            {
                                state.birthday_day = 30;
                            }
                        }
                    });
                    if state.has_birthday {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Ngày:").size(12.5).color(tokens.muted));
                            let max_d = if state.birthday_calendar == BirthdayCalendar::Lunar {
                                30
                            } else {
                                31
                            };
                            ui.add(egui::DragValue::new(&mut state.birthday_day).range(1..=max_d));
                            ui.label(RichText::new("Tháng:").size(12.5).color(tokens.muted));
                            ui.add(egui::DragValue::new(&mut state.birthday_month).range(1..=12));
                            ui.label(RichText::new("Năm sinh:").size(12.5).color(tokens.muted));
                            ui.add(
                                egui::TextEdit::singleline(&mut state.birthday_year)
                                    .hint_text("tùy chọn")
                                    .desired_width(68.0),
                            );
                            if state.birthday_calendar == BirthdayCalendar::Lunar {
                                ui.checkbox(&mut state.birthday_leap_month, "Tháng nhuận");
                            }
                        });
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(if state.editing_id.is_some() {
                                        "Cập nhật"
                                    } else {
                                        "Thêm liên hệ"
                                    })
                                    .size(12.5)
                                    .color(tokens.accent_ink),
                                )
                                .fill(tokens.accent)
                                .corner_radius(CornerRadius::same(14)),
                            )
                            .clicked()
                        {
                            match state.build_input() {
                                Ok(input) => {
                                    pending_save = Some((state.editing_id.clone(), input));
                                }
                                Err(err) => {
                                    state.error = Some(err);
                                    state.status = None;
                                }
                            }
                        }
                        if state.editing_id.is_some()
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Hủy sửa").size(12.5).color(tokens.ink),
                                    )
                                    .fill(tokens.surface)
                                    .stroke(Stroke::new(1.0, tokens.line))
                                    .corner_radius(CornerRadius::same(14)),
                                )
                                .clicked()
                        {
                            state.reset_form();
                        }
                    });
                });

            if let Some(err) = &state.error {
                ui.add_space(4.0);
                ui.label(RichText::new(err).size(12.0).color(tokens.now));
            } else if let Some(msg) = &state.status {
                ui.add_space(4.0);
                ui.label(RichText::new(msg).size(12.0).color(tokens.accent));
            }

            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("Danh bạ cá nhân ({})", contacts.len()))
                    .size(13.0)
                    .strong()
                    .color(tokens.ink),
            );
            ui.add_space(4.0);

            ui.spacing_mut().scroll = egui::style::ScrollStyle {
                foreground_color: true,
                ..egui::style::ScrollStyle::solid()
            };
            egui::ScrollArea::vertical()
                .max_height(ui.available_height())
                .show(ui, |ui| {
                    if contacts.is_empty() {
                        ui.label(
                            RichText::new("Chưa có liên hệ nào.")
                                .size(12.5)
                                .color(tokens.faint),
                        );
                    }
                    for c in &contacts {
                        Frame::new()
                            .fill(tokens.surface)
                            .stroke(Stroke::new(1.0, tokens.line))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(&c.name)
                                                .size(13.0)
                                                .strong()
                                                .color(tokens.ink),
                                        );
                                        let mut sub = c.email.clone();
                                        if let Some(bday) = format_contact_birthday(c) {
                                            sub.push_str(&format!(" · Sinh nhật {bday}"));
                                        }
                                        ui.label(
                                            RichText::new(sub).size(11.5).color(tokens.muted),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Xóa")
                                                            .size(11.5)
                                                            .color(tokens.now),
                                                    )
                                                    .fill(Color32::TRANSPARENT)
                                                    .stroke(Stroke::NONE),
                                                )
                                                .clicked()
                                            {
                                                pending_delete = Some(c.id.clone());
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Sửa")
                                                            .size(11.5)
                                                            .color(tokens.accent),
                                                    )
                                                    .fill(Color32::TRANSPARENT)
                                                    .stroke(Stroke::NONE),
                                                )
                                                .clicked()
                                            {
                                                state.load_contact(c);
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(4.0);
                    }
                });
        });

    if let Some((editing_id, input)) = pending_save {
        if let Some(id) = editing_id {
            source.update_contact(&id, input, ctx);
        } else {
            source.create_contact(input, ctx);
        }
    }
    if let Some(id) = pending_delete {
        if state.editing_id.as_deref() == Some(id.as_str()) {
            state.reset_form();
        }
        source.delete_contact(&id, ctx);
    }
    if close || ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.open = false;
    }
}

const SAMPLE_TIMETABLE: &str = "\
Môn học,Thứ,Bắt đầu,Kết thúc,Từ ngày,Đến ngày,Phòng
Giải tích 1,T2,07:30,09:30,2026-12-07,2026-12-28,B1-204
Lập trình Rust,T4,13:30,15:30,2026-12-07,2026-12-28,C2-101
";

#[derive(Debug, Clone, Default)]
pub struct TimetableDialogState {
    pub open: bool,
    pub calendar_id: String,
    pub content: String,
    pub default_term_start: String,
    pub default_term_end: String,
    pub status: Option<String>,
    pub error: Option<String>,
    pub busy: bool,
}

impl TimetableDialogState {
    pub fn open_with(&mut self, calendars: &[Calendar]) {
        self.open = true;
        self.status = None;
        self.error = None;
        self.busy = false;
        if self.calendar_id.is_empty()
            || !calendars.iter().any(|c| {
                c.id == self.calendar_id
                    && matches!(
                        c.effective_role,
                        EffectiveRole::Edit | EffectiveRole::Manage
                    )
            })
        {
            self.calendar_id = calendars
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

pub fn show_timetable_dialog(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    calendars: &[Calendar],
    source: &mut dyn CalendarSource,
    state: &mut TimetableDialogState,
) {
    if !state.open {
        return;
    }

    if let Some(res) = source.take_timetable_import() {
        state.busy = false;
        match res {
            Ok(imp) => {
                state.status = Some(format!(
                    "Đã nhập {} buổi học lặp hằng tuần (bỏ qua {} dòng lỗi).",
                    imp.created, imp.skipped
                ));
                state.error = None;
            }
            Err(err) => {
                state.error = Some(err);
            }
        }
    }

    let writable: Vec<&Calendar> = calendars
        .iter()
        .filter(|c| {
            matches!(
                c.effective_role,
                EffectiveRole::Edit | EffectiveRole::Manage
            )
        })
        .collect();

    let default_start = vietcal_core::timetable::parse_date_flex(&state.default_term_start);
    let default_end = vietcal_core::timetable::parse_date_flex(&state.default_term_end);
    let preview =
        vietcal_core::timetable::parse_timetable(&state.content, default_start, default_end);

    let mut close = false;
    egui::Window::new("Nhập thời khóa biểu")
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
            ui.set_width(580.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Lịch đích:").size(13.0).color(tokens.ink));
                let cal_name = writable
                    .iter()
                    .find(|c| c.id == state.calendar_id)
                    .map(|c| c.name.as_str())
                    .unwrap_or("Không có lịch có quyền ghi");
                let tt_cb = egui::ComboBox::from_id_salt("tt_target_cal")
                    .selected_text(cal_name)
                    .width(240.0)
                    .show_ui(ui, |ui| {
                        for cal in &writable {
                            ui.selectable_value(&mut state.calendar_id, cal.id.clone(), &cal.name);
                        }
                    });
                tt_cb.response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Lịch đích thời khóa biểu")
                });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Học kỳ mặc định (nếu bảng chưa có):")
                        .size(12.0)
                        .color(tokens.muted),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut state.default_term_start)
                        .hint_text("Từ (YYYY-MM-DD)")
                        .desired_width(118.0),
                );
                ui.label(RichText::new("→").size(12.0).color(tokens.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut state.default_term_end)
                        .hint_text("Đến (YYYY-MM-DD)")
                        .desired_width(118.0),
                );
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Chọn tệp TKB (.csv/.tsv)").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Thời khóa biểu", &["csv", "tsv", "txt"])
                        .pick_file()
                {
                    match std::fs::read_to_string(&path) {
                        Ok(txt) => {
                            state.content = txt;
                            state.error = None;
                        }
                        Err(e) => {
                            state.error = Some(format!("Không thể đọc tệp: {e}"));
                        }
                    }
                }
                if ui.button("Dán ví dụ").clicked() {
                    state.content = SAMPLE_TIMETABLE.to_string();
                    state.error = None;
                }
                if !state.content.is_empty() && ui.button("Xóa nội dung").clicked() {
                    state.content.clear();
                    state.status = None;
                    state.error = None;
                }
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new("Dán thời khóa biểu (CSV/TSV: Môn học, Thứ, Bắt đầu, Kết thúc, Từ ngày, Đến ngày, Phòng):")
                    .size(12.0)
                    .color(tokens.muted),
            );
            let edit_resp = egui::ScrollArea::vertical()
                .id_salt("tt_input_scroll")
                .max_height(110.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut state.content)
                            .hint_text("Giải tích 1,T2,07:30,09:30,2026-12-07,2026-12-28,B1-204")
                            .desired_width(560.0)
                            .desired_rows(4),
                    )
                })
                .inner;
            edit_resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Nội dung thời khóa biểu")
            });

            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "Xem trước: {} hợp lệ · {} lỗi",
                    preview.valid_count, preview.invalid_count
                ))
                .size(12.5)
                .color(if preview.invalid_count > 0 {
                    tokens.now
                } else {
                    tokens.accent
                }),
            );

            egui::ScrollArea::vertical()
                .id_salt("tt_preview_scroll")
                .max_height(160.0)
                .show(ui, |ui| {
                    if preview.entries.is_empty() {
                        ui.label(
                            RichText::new("Chưa có dòng thời khóa biểu nào.")
                                .size(12.0)
                                .color(tokens.muted),
                        );
                    }
                    for entry in &preview.entries {
                        let stroke_color = if entry.valid {
                            tokens.line
                        } else {
                            tokens.now
                        };
                        Frame::new()
                            .fill(tokens.field)
                            .stroke(Stroke::new(1.0, stroke_color))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(8, 5))
                            .show(ui, |ui| {
                                ui.set_width(550.0);
                                let title = if entry.subject.is_empty() {
                                    format!("Dòng {} (thiếu tên môn)", entry.row_number)
                                } else {
                                    entry.subject.clone()
                                };
                                let time_str = format!(
                                    "{} · {}–{} · {} → {}",
                                    entry.weekday_label.as_deref().unwrap_or("?"),
                                    entry.start_time.as_deref().unwrap_or("?"),
                                    entry.end_time.as_deref().unwrap_or("?"),
                                    entry.term_start.as_deref().unwrap_or("?"),
                                    entry.term_end.as_deref().unwrap_or("?"),
                                );
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(title).size(12.5).color(tokens.ink));
                                    ui.label(RichText::new(time_str).size(11.5).color(tokens.muted));
                                });
                                if !entry.errors.is_empty() {
                                    ui.label(
                                        RichText::new(format!("Lỗi: {}", entry.errors.join("; ")))
                                            .size(11.5)
                                            .color(tokens.now),
                                    );
                                }
                            });
                        ui.add_space(4.0);
                    }
                });

            if let Some(st) = &state.status {
                ui.add_space(6.0);
                ui.label(RichText::new(st).size(12.5).color(tokens.accent));
            }
            if let Some(err) = &state.error {
                ui.add_space(6.0);
                ui.label(RichText::new(err).size(12.5).color(tokens.now));
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_import = !state.busy
                        && preview.valid_count > 0
                        && !state.calendar_id.is_empty();
                    let import_btn = egui::Button::new(
                        RichText::new(format!("Nhập {} buổi học", preview.valid_count))
                            .size(13.0)
                            .color(Color32::WHITE),
                    )
                    .fill(if can_import {
                        tokens.accent
                    } else {
                        tokens.muted
                    })
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(16))
                    .min_size(vec2(140.0, 32.0));
                    if ui.add_enabled(can_import, import_btn).clicked() {
                        state.busy = true;
                        state.status = None;
                        state.error = None;
                        let input = vietcal_client::TimetableImportInput {
                            content: state.content.clone(),
                            default_term_start: default_start
                                .map(|d| d.format("%Y-%m-%d").to_string()),
                            default_term_end: default_end.map(|d| d.format("%Y-%m-%d").to_string()),
                            timezone: Some("Asia/Ho_Chi_Minh".to_string()),
                            dry_run: Some(false),
                        };
                        source.import_timetable(&state.calendar_id, input, ctx);
                    }
                    ui.add_space(6.0);
                    if ui.button("Đóng").clicked() {
                        close = true;
                    }
                });
            });
        });

    if close || ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.open = false;
    }
}

#[derive(Debug, Clone)]
pub struct SubscriptionDialogState {
    pub open: bool,
    pub name: String,
    pub url: String,
    pub color: String,
    pub status: Option<String>,
    pub error: Option<String>,
    pub busy: bool,
}

impl Default for SubscriptionDialogState {
    fn default() -> Self {
        Self {
            open: false,
            name: String::new(),
            url: String::new(),
            color: "#2b6cb0".to_string(),
            status: None,
            error: None,
            busy: false,
        }
    }
}

impl SubscriptionDialogState {
    pub fn open_fresh(&mut self) {
        self.open = true;
        self.status = None;
        self.error = None;
        self.busy = false;
    }
}

pub fn show_subscription_dialog(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    source: &mut dyn CalendarSource,
    state: &mut SubscriptionDialogState,
) {
    if !state.open {
        return;
    }

    if let Some(res) = source.take_subscription_feedback() {
        state.busy = false;
        match res {
            Ok(msg) => {
                state.status = Some(msg);
                state.error = None;
                state.name.clear();
                state.url.clear();
            }
            Err(err) => {
                state.error = Some(err);
            }
        }
    }

    let subs: Vec<vietcal_client::CalendarSubscription> = source.subscriptions().to_vec();
    let mut refresh_id: Option<String> = None;
    let mut delete_id: Option<String> = None;
    let mut close = false;

    egui::Window::new("Đăng ký lịch (.ics)")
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
            ui.set_width(480.0);

            ui.label(
                RichText::new("Thêm đăng ký lịch chỉ đọc từ đường dẫn .ics (HTTP/HTTPS)")
                    .size(13.0)
                    .color(tokens.ink),
            );
            ui.add_space(6.0);

            ui.label(RichText::new("Tên lịch").size(12.0).color(tokens.muted));
            let name_resp = ui.add(
                egui::TextEdit::singleline(&mut state.name)
                    .hint_text("Ví dụ: Lịch thi học kỳ")
                    .desired_width(450.0),
            );
            name_resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Tên lịch đăng ký")
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new("Đường dẫn feed .ics")
                    .size(12.0)
                    .color(tokens.muted),
            );
            let url_resp = ui.add(
                egui::TextEdit::singleline(&mut state.url)
                    .hint_text("https://example.edu.vn/schedule.ics")
                    .desired_width(450.0),
            );
            url_resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Đường dẫn feed .ics")
            });

            ui.add_space(8.0);
            let can_sub =
                !state.busy && !state.name.trim().is_empty() && !state.url.trim().is_empty();
            if ui
                .add_enabled(
                    can_sub,
                    egui::Button::new(
                        RichText::new("Đăng ký lịch")
                            .size(13.0)
                            .color(Color32::WHITE),
                    )
                    .fill(if can_sub { tokens.accent } else { tokens.muted })
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(16))
                    .min_size(vec2(120.0, 30.0)),
                )
                .clicked()
            {
                match vietcal_core::meeting::validate_meeting_url(&state.url) {
                    Ok(valid_url) => {
                        state.busy = true;
                        state.status = None;
                        state.error = None;
                        source.create_subscription(
                            vietcal_client::CalendarSubscriptionInput {
                                name: state.name.trim().to_string(),
                                url: valid_url,
                                color: Some(state.color.clone()),
                                refresh_interval_minutes: Some(60),
                            },
                            ctx,
                        );
                    }
                    Err(_) => {
                        state.error = Some(
                            "Đường dẫn feed phải bắt đầu bằng http:// hoặc https://.".to_string(),
                        );
                    }
                }
            }

            if let Some(st) = &state.status {
                ui.add_space(6.0);
                ui.label(RichText::new(st).size(12.5).color(tokens.accent));
            }
            if let Some(err) = &state.error {
                ui.add_space(6.0);
                ui.label(RichText::new(err).size(12.5).color(tokens.now));
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("Lịch đã đăng ký ({})", subs.len()))
                    .size(13.0)
                    .color(tokens.ink),
            );
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .id_salt("subs_list_scroll")
                .max_height(180.0)
                .show(ui, |ui| {
                    if subs.is_empty() {
                        ui.label(
                            RichText::new("Chưa có lịch đăng ký nào.")
                                .size(12.0)
                                .color(tokens.muted),
                        );
                    }
                    for sub in &subs {
                        Frame::new()
                            .fill(tokens.field)
                            .stroke(Stroke::new(
                                1.0,
                                if sub.last_status == "error" {
                                    tokens.now
                                } else {
                                    tokens.line
                                },
                            ))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.set_width(450.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{} (chỉ đọc)", sub.name))
                                            .size(13.0)
                                            .color(tokens.ink),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Hủy").clicked() {
                                                delete_id = Some(sub.calendar_id.clone());
                                            }
                                            if ui.small_button("Làm mới").clicked() {
                                                refresh_id = Some(sub.calendar_id.clone());
                                            }
                                        },
                                    );
                                });
                                ui.label(RichText::new(&sub.url).size(11.0).color(tokens.muted));
                                if sub.last_status == "error" {
                                    ui.label(
                                        RichText::new(format!(
                                            "Lỗi làm mới (giữ bản cũ): {}",
                                            sub.last_error.as_deref().unwrap_or("Không rõ lỗi")
                                        ))
                                        .size(11.5)
                                        .color(tokens.now),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new(format!(
                                            "Trạng thái: Đã đồng bộ · tự làm mới mỗi {} phút",
                                            sub.refresh_interval_minutes
                                        ))
                                        .size(11.5)
                                        .color(tokens.accent),
                                    );
                                }
                            });
                        ui.add_space(4.0);
                    }
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Đóng").clicked() {
                        close = true;
                    }
                });
            });
        });

    if let Some(id) = refresh_id {
        state.busy = true;
        source.refresh_subscription(&id, ctx);
    }
    if let Some(id) = delete_id {
        state.busy = true;
        source.delete_subscription(&id, ctx);
    }
    if close || ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.open = false;
    }
}
