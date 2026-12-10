//! D3 dialogs and panels: `.ics` import/export dialog and Bell invitation list.

use crate::cache::{EventRevision, MutationKind, QueuedMutation};
use crate::data::{AttendeeAnswer, Calendar, CalendarSource, EffectiveRole, Occurrence, When};
use crate::icons::{Icon, icon_button};
use crate::theme::ThemeTokens;
use crate::views::format_dd_mm_yyyy;
use egui::{Align2, Color32, CornerRadius, Frame, Key, Margin, Pos2, Rect, RichText, Stroke, vec2};
use std::path::PathBuf;
use vietcal_client::{BirthdayCalendar, Contact, ContactInput, Reply};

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

    egui::Window::new("Danh bạ & Sinh nhật")
        .id(egui::Id::NULL.with("contacts_birthdays_dialog"))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .fixed_size(vec2(500.0, 480.0))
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

            egui::ScrollArea::vertical()
                .max_height(210.0)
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
