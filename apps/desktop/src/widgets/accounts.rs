//! Account dialogs: provider chooser, per-provider setup forms and account settings
//! (see `docs/mockups/accounts/`). Linked accounts are one-way: calendars are read into the
//! device and never written back.

use crate::fonts::{font_bold, font_medium};
use crate::local::{AccountGroup, AccountRequest, sync_status_text};
use crate::theme::{ThemeTokens, ds};
use crate::widgets::vs::{VsButtonVariant, VsTone, vs_button, vs_dialog_frame, vs_message};
use egui::{Align2, Color32, Frame, Margin, RichText, Stroke, vec2};
use vietcal_store::AccountId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AccountScreen {
    #[default]
    Closed,
    Choose,
    FEco,
    Google,
    ICloud,
    Outlook,
    Other,
    Settings,
}

#[derive(Default)]
pub struct AccountDialogState {
    pub screen: AccountScreen,
    pub url: String,
    pub username: String,
    pub password: String,
    pub busy: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub confirm_remove: Option<AccountId>,
    pub show_dev_login: bool,
}

impl AccountDialogState {
    pub fn open(&mut self, screen: AccountScreen) {
        self.screen = screen;
        self.url.clear();
        self.username.clear();
        self.password.clear();
        self.busy = false;
        self.error = None;
        self.confirm_remove = None;
    }

    pub fn close(&mut self) {
        self.open(AccountScreen::Closed);
        self.notice = None;
    }

    pub fn is_open(&self) -> bool {
        self.screen != AccountScreen::Closed
    }
}

/// F-Eco sign-in inputs owned by the app, borrowed for the F-Eco screen.
pub struct FecoForm<'a> {
    pub server_url: &'a mut String,
    pub email: &'a mut String,
    pub password: &'a mut String,
    pub busy: bool,
    pub signed_in_as: Option<&'a str>,
    pub error: Option<&'a str>,
    pub status: Option<&'a str>,
}

pub enum AccountDialogAction {
    None,
    Connect(AccountRequest),
    FEcoBrowser,
    FEcoDev,
    FEcoSignOut,
    Refresh(AccountId),
    RefreshAll,
    Remove(AccountId),
    SelectCalendars(AccountId, Vec<String>),
}

const PROVIDERS: [(AccountScreen, &str, &str); 5] = [
    (
        AccountScreen::FEco,
        "F-Eco",
        "Lịch tổ chức, mời họp và chia sẻ",
    ),
    (
        AccountScreen::Google,
        "Google",
        "Địa chỉ iCal bí mật của Google Calendar · Chỉ đọc",
    ),
    (
        AccountScreen::ICloud,
        "Apple iCloud",
        "Kết nối bằng mật khẩu dành riêng cho ứng dụng · Chỉ đọc",
    ),
    (
        AccountScreen::Outlook,
        "Outlook / Microsoft",
        "Đăng ký lịch đã xuất bản · Chỉ đọc",
    ),
    (
        AccountScreen::Other,
        "Lịch khác",
        "Địa chỉ .ics hoặc máy chủ CalDAV · Chỉ đọc",
    ),
];

/// Host name of a calendar URL for use as a default account label (never includes the path/query,
/// which can hold secrets).
pub fn label_from_url(url: &str, fallback: &str) -> String {
    let rest = url.trim().split("://").nth(1).unwrap_or("");
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .rsplit('@')
        .next()
        .unwrap_or("");
    if host.is_empty() {
        fallback.to_string()
    } else {
        host.to_string()
    }
}

fn title_for(screen: AccountScreen) -> &'static str {
    match screen {
        AccountScreen::Closed => "",
        AccountScreen::Choose => "Thêm tài khoản",
        AccountScreen::FEco => "Kết nối F-Eco",
        AccountScreen::Google => "Thêm lịch Google",
        AccountScreen::ICloud => "Kết nối iCloud",
        AccountScreen::Outlook => "Thêm lịch Outlook",
        AccountScreen::Other => "Lịch khác",
        AccountScreen::Settings => "Cài đặt tài khoản",
    }
}

fn field_label(ui: &mut egui::Ui, tokens: &ThemeTokens, text: &str) {
    ui.add_space(8.0);
    ui.label(
        RichText::new(text)
            .font(font_medium(ds::TEXT_SMALL))
            .color(tokens.heading),
    );
    ui.add_space(4.0);
}

fn text_field(
    ui: &mut egui::Ui,
    value: &mut String,
    hint: &str,
    label: &str,
    password: bool,
    enabled: bool,
) {
    let resp = ui.add_enabled(
        enabled,
        egui::TextEdit::singleline(value)
            .password(password)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .min_size(vec2(0.0, 40.0)),
    );
    let label = label.to_string();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label.clone()));
}

fn muted(ui: &mut egui::Ui, tokens: &ThemeTokens, text: &str) {
    ui.label(
        RichText::new(text)
            .font(font_medium(ds::TEXT_SMALL))
            .color(tokens.muted_fg),
    );
}

fn link_button(ui: &mut egui::Ui, tokens: &ThemeTokens, text: &str) -> bool {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .font(font_medium(ds::TEXT_SMALL))
                .color(tokens.active_nav_fg()),
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE)
        .min_size(vec2(0.0, 40.0)),
    )
    .clicked()
}

/// Back link on the left, primary action on the right. Returns `(back, primary)`.
fn footer(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    back: &str,
    primary: &str,
    primary_enabled: bool,
) -> (bool, bool) {
    ui.add_space(14.0);
    let mut back_clicked = false;
    let mut primary_clicked = false;
    ui.horizontal(|ui| {
        back_clicked = link_button(ui, tokens, back);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(primary_enabled, |ui| {
                primary_clicked =
                    vs_button(ui, tokens, primary, VsButtonVariant::Primary, 0.0, false).clicked();
            });
        });
    });
    (back_clicked, primary_clicked)
}

/// Render the active account dialog. Returns the action chosen this frame.
pub fn show_account_dialog(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    groups: &[AccountGroup],
    feco: FecoForm<'_>,
) -> AccountDialogAction {
    let mut action = AccountDialogAction::None;
    if !state.is_open() {
        return action;
    }

    // Scrim behind the dialog (dims the calendar like the mockups).
    let screen_rect = ctx.content_rect();
    egui::Area::new(egui::Id::NULL.with("account_scrim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen_rect.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen_rect.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_black_alpha(90));
            let _ = resp;
        });

    let mut close = false;
    let mut go_back = false;
    egui::Area::new(egui::Id::NULL.with("account_dialog"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            vs_dialog_frame(tokens)
                .inner_margin(Margin::same(ds::PAD_COMPACT as i8 + 12))
                .show(ui, |ui| {
                    ui.set_width(450.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(title_for(state.screen))
                                .font(font_bold(ds::TEXT_H2))
                                .color(tokens.heading),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::icons::icon_button(
                                ui,
                                32.0,
                                crate::icons::Icon::Close,
                                tokens.muted_fg,
                                tokens.muted_bg,
                                "Đóng",
                            )
                            .clicked()
                            {
                                close = true;
                            }
                        });
                    });
                    ui.add_space(8.0);
                    separator(ui, tokens);

                    if let Some(err) = state.error.clone() {
                        ui.add_space(8.0);
                        vs_message(ui, tokens, VsTone::Error, &err, |_| {});
                    }
                    if let Some(note) = state.notice.clone() {
                        ui.add_space(8.0);
                        vs_message(ui, tokens, VsTone::Ok, &note, |_| {});
                    }

                    match state.screen {
                        AccountScreen::Closed => {}
                        AccountScreen::Choose => show_choose(ui, tokens, state),
                        AccountScreen::FEco => {
                            show_feco(ui, tokens, state, feco, &mut action, &mut go_back)
                        }
                        AccountScreen::Google => {
                            show_google(ui, tokens, state, &mut action, &mut go_back)
                        }
                        AccountScreen::ICloud => {
                            show_icloud(ui, tokens, state, &mut action, &mut go_back)
                        }
                        AccountScreen::Outlook => {
                            show_outlook(ui, tokens, state, &mut action, &mut go_back)
                        }
                        AccountScreen::Other => {
                            show_other(ui, tokens, state, &mut action, &mut go_back)
                        }
                        AccountScreen::Settings => {
                            show_settings(ui, tokens, state, groups, &mut action, &mut close)
                        }
                    }
                });
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if close {
        state.close();
    } else if go_back {
        let target = if state.screen == AccountScreen::Settings {
            AccountScreen::Closed
        } else {
            AccountScreen::Choose
        };
        state.open(target);
    }
    action
}

fn separator(ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, tokens.border),
    );
}

fn show_choose(ui: &mut egui::Ui, tokens: &ThemeTokens, state: &mut AccountDialogState) {
    for (screen, title, subtitle) in PROVIDERS {
        let (rect, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), 60.0), egui::Sense::click());
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, ds::RADIUS_SM, tokens.muted_bg);
        }
        ui.painter().text(
            egui::pos2(rect.left() + 4.0, rect.top() + 18.0),
            Align2::LEFT_CENTER,
            title,
            font_bold(ds::TEXT_BODY),
            tokens.heading,
        );
        ui.painter().text(
            egui::pos2(rect.left() + 4.0, rect.top() + 40.0),
            Align2::LEFT_CENTER,
            subtitle,
            font_medium(13.0),
            tokens.muted_fg,
        );
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
        if resp.clicked() {
            state.open(screen);
        }
        separator(ui, tokens);
    }
}

fn show_feco(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    feco: FecoForm<'_>,
    action: &mut AccountDialogAction,
    go_back: &mut bool,
) {
    ui.add_space(8.0);
    if let Some(who) = feco.signed_in_as {
        vs_message(
            ui,
            tokens,
            VsTone::Ok,
            &format!("Đã kết nối F-Eco: {who}"),
            |_| {},
        );
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            *go_back |= link_button(ui, tokens, "Quay lại");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if vs_button(
                    ui,
                    tokens,
                    "Đăng xuất F-Eco",
                    VsButtonVariant::DangerOutline,
                    0.0,
                    false,
                )
                .clicked()
                {
                    *action = AccountDialogAction::FEcoSignOut;
                }
            });
        });
        return;
    }
    ui.label(
        RichText::new("Đăng nhập để mời đồng nghiệp, chia sẻ lịch và đặt phòng họp.")
            .font(font_medium(ds::TEXT_BODY_UI))
            .color(tokens.fg),
    );
    if let Some(err) = feco.error {
        ui.add_space(8.0);
        vs_message(ui, tokens, VsTone::Error, err, |_| {});
    }
    if let Some(status) = feco.status {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spinner();
            muted(ui, tokens, status);
        });
    }
    field_label(ui, tokens, "Máy chủ");
    text_field(
        ui,
        feco.server_url,
        "http://127.0.0.1:3000",
        "Máy chủ F-Eco",
        false,
        !feco.busy,
    );
    let (back, primary) = footer(ui, tokens, "Quay lại", "Đăng nhập F-Eco", !feco.busy);
    *go_back |= back;
    if primary {
        *action = AccountDialogAction::FEcoBrowser;
    }

    ui.add_space(6.0);
    if link_button(
        ui,
        tokens,
        if state.show_dev_login {
            "Ẩn đăng nhập nội bộ (Dev)"
        } else {
            "Đăng nhập nội bộ (Dev)"
        },
    ) {
        state.show_dev_login = !state.show_dev_login;
    }
    if state.show_dev_login {
        field_label(ui, tokens, "Email");
        text_field(
            ui,
            feco.email,
            "admin@vietcalendar.local",
            "Email",
            false,
            !feco.busy,
        );
        field_label(ui, tokens, "Mật khẩu");
        text_field(ui, feco.password, "Mật khẩu", "Mật khẩu", true, !feco.busy);
        ui.add_space(8.0);
        let can = !feco.busy && !feco.email.trim().is_empty();
        ui.add_enabled_ui(can, |ui| {
            if vs_button(
                ui,
                tokens,
                "Đăng nhập",
                VsButtonVariant::Secondary,
                0.0,
                false,
            )
            .clicked()
            {
                *action = AccountDialogAction::FEcoDev;
            }
        });
    }
}

fn show_google(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    action: &mut AccountDialogAction,
    go_back: &mut bool,
) {
    ui.add_space(8.0);
    ui.label(
        RichText::new(
            "Trong phần tích hợp lịch của Google, sao chép địa chỉ bí mật ở định dạng iCal.",
        )
        .font(font_medium(ds::TEXT_BODY_UI))
        .color(tokens.fg),
    );
    field_label(ui, tokens, "Địa chỉ iCal bí mật");
    text_field(
        ui,
        &mut state.url,
        "Dán địa chỉ riêng tư",
        "Địa chỉ iCal bí mật",
        true,
        !state.busy,
    );
    ui.add_space(12.0);
    vs_message(
        ui,
        tokens,
        VsTone::Info,
        "Chỉ đọc · Các thay đổi trên Google sẽ xuất hiện sau lần làm mới.",
        |_| {},
    );
    let enabled = !state.busy && !state.url.trim().is_empty();
    let (back, primary) = footer(
        ui,
        tokens,
        "Quay lại",
        if state.busy {
            "Đang thêm…"
        } else {
            "Thêm lịch"
        },
        enabled,
    );
    *go_back |= back;
    if primary {
        state.busy = true;
        state.error = None;
        *action = AccountDialogAction::Connect(AccountRequest::GoogleFeed {
            label: "Google".to_string(),
            url: state.url.trim().to_string(),
        });
    }
}

fn show_icloud(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    action: &mut AccountDialogAction,
    go_back: &mut bool,
) {
    ui.add_space(8.0);
    ui.label(
        RichText::new("VietCalendar sẽ tìm các lịch iCloud mà tài khoản này có thể truy cập.")
            .font(font_medium(ds::TEXT_BODY_UI))
            .color(tokens.fg),
    );
    field_label(ui, tokens, "Tài khoản Apple");
    text_field(
        ui,
        &mut state.username,
        "ten@icloud.com",
        "Tài khoản Apple",
        false,
        !state.busy,
    );
    field_label(ui, tokens, "Mật khẩu dành riêng cho ứng dụng");
    text_field(
        ui,
        &mut state.password,
        "xxxx-xxxx-xxxx-xxxx",
        "Mật khẩu dành riêng cho ứng dụng",
        true,
        !state.busy,
    );
    ui.add_space(6.0);
    muted(
        ui,
        tokens,
        "Tạo mật khẩu tại phần Đăng nhập và bảo mật của Tài khoản Apple.",
    );
    let enabled = !state.busy && !state.username.trim().is_empty() && !state.password.is_empty();
    let (back, primary) = footer(
        ui,
        tokens,
        "Quay lại",
        if state.busy {
            "Đang tìm…"
        } else {
            "Tìm lịch"
        },
        enabled,
    );
    *go_back |= back;
    if primary {
        state.busy = true;
        state.error = None;
        *action = AccountDialogAction::Connect(AccountRequest::ICloud {
            username: state.username.trim().to_string(),
            app_password: state.password.clone(),
        });
    }
}

fn show_outlook(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    action: &mut AccountDialogAction,
    go_back: &mut bool,
) {
    ui.add_space(8.0);
    ui.label(
        RichText::new("Trong Outlook, xuất bản lịch rồi sao chép liên kết ICS.")
            .font(font_medium(ds::TEXT_BODY_UI))
            .color(tokens.fg),
    );
    field_label(ui, tokens, "Địa chỉ lịch đã xuất bản");
    text_field(
        ui,
        &mut state.url,
        "https://outlook.office365.com/owa/calendar/…/calendar.ics",
        "Địa chỉ lịch đã xuất bản",
        true,
        !state.busy,
    );
    ui.add_space(12.0);
    vs_message(
        ui,
        tokens,
        VsTone::Info,
        "Chỉ đọc · Chỉnh sửa sự kiện trong Outlook.",
        |_| {},
    );
    let enabled = !state.busy && !state.url.trim().is_empty();
    let (back, primary) = footer(
        ui,
        tokens,
        "Quay lại",
        if state.busy {
            "Đang thêm…"
        } else {
            "Thêm lịch"
        },
        enabled,
    );
    *go_back |= back;
    if primary {
        state.busy = true;
        state.error = None;
        *action = AccountDialogAction::Connect(AccountRequest::OutlookFeed {
            label: "Outlook".to_string(),
            url: state.url.trim().to_string(),
        });
    }
}

fn show_other(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    action: &mut AccountDialogAction,
    go_back: &mut bool,
) {
    ui.add_space(8.0);
    field_label(ui, tokens, "URL lịch .ics (chỉ đọc) hoặc máy chủ CalDAV");
    text_field(
        ui,
        &mut state.url,
        "https://",
        "URL lịch hoặc máy chủ CalDAV",
        true,
        !state.busy,
    );
    field_label(
        ui,
        tokens,
        "Tên tài khoản CalDAV (bỏ trống nếu là địa chỉ .ics)",
    );
    text_field(
        ui,
        &mut state.username,
        "Tên đăng nhập",
        "Tên tài khoản CalDAV",
        false,
        !state.busy,
    );
    field_label(ui, tokens, "Mật khẩu CalDAV");
    text_field(
        ui,
        &mut state.password,
        "Mật khẩu",
        "Mật khẩu CalDAV",
        true,
        !state.busy,
    );
    let enabled = !state.busy && !state.url.trim().is_empty();
    let (back, primary) = footer(
        ui,
        tokens,
        "Quay lại",
        if state.busy {
            "Đang tìm…"
        } else {
            "Tìm lịch"
        },
        enabled,
    );
    *go_back |= back;
    if primary {
        state.busy = true;
        state.error = None;
        let url = state.url.trim().to_string();
        *action = AccountDialogAction::Connect(if state.username.trim().is_empty() {
            AccountRequest::Feed {
                label: label_from_url(&url, "Lịch .ics"),
                url,
            }
        } else {
            AccountRequest::CalDav {
                server: url,
                username: state.username.trim().to_string(),
                password: state.password.clone(),
            }
        });
    }
}

fn show_settings(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    groups: &[AccountGroup],
    action: &mut AccountDialogAction,
    close: &mut bool,
) {
    for group in groups {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(&group.label)
                        .font(font_bold(ds::TEXT_BODY))
                        .color(tokens.heading),
                );
                let status = sync_status_text(group);
                let line = if group.is_device() {
                    format!("Cá nhân · {status}")
                } else {
                    status
                };
                ui.label(
                    RichText::new(line)
                        .font(font_medium(13.0))
                        .color(tokens.muted_fg),
                );
            });
            if !group.is_device() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if vs_button(ui, tokens, "Gỡ", VsButtonVariant::DangerOutline, 0.0, true)
                        .clicked()
                    {
                        state.confirm_remove = Some(group.id);
                    }
                    if vs_button(ui, tokens, "Làm mới", VsButtonVariant::Secondary, 0.0, true)
                        .clicked()
                    {
                        *action = AccountDialogAction::Refresh(group.id);
                    }
                });
            }
        });
        if matches!(
            group.provider,
            crate::local::AccountProvider::ICloud | crate::local::AccountProvider::CalDav
        ) && !group.calendars.is_empty()
        {
            ui.add_space(4.0);
            let mut chosen: Vec<String> = group
                .calendars
                .iter()
                .filter(|(_, _, on)| *on)
                .map(|(id, _, _)| id.clone())
                .collect();
            let mut changed = false;
            for (id, name, on) in &group.calendars {
                let mut checked = *on;
                if ui.checkbox(&mut checked, name).changed() {
                    changed = true;
                    if checked {
                        chosen.push(id.clone());
                    } else {
                        chosen.retain(|c| c != id);
                    }
                }
            }
            if changed {
                *action = AccountDialogAction::SelectCalendars(group.id, chosen);
            }
        }
        if state.confirm_remove == Some(group.id) {
            ui.add_space(6.0);
            vs_message(
                ui,
                tokens,
                VsTone::Warn,
                &format!(
                    "Gỡ {}? Các lịch và dữ liệu đã lưu của tài khoản này sẽ bị xóa khỏi máy.",
                    group.label
                ),
                |_| {},
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if vs_button(
                    ui,
                    tokens,
                    "Gỡ tài khoản",
                    VsButtonVariant::Danger,
                    0.0,
                    true,
                )
                .clicked()
                {
                    *action = AccountDialogAction::Remove(group.id);
                    state.confirm_remove = None;
                }
                if vs_button(ui, tokens, "Giữ lại", VsButtonVariant::Secondary, 0.0, true).clicked()
                {
                    state.confirm_remove = None;
                }
            });
        }
        ui.add_space(6.0);
        separator(ui, tokens);
    }
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        if link_button(ui, tokens, "Quay lại") {
            *close = true;
        }
        if groups.iter().any(|g| !g.is_device()) && link_button(ui, tokens, "Làm mới tất cả")
        {
            *action = AccountDialogAction::RefreshAll;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if vs_button(
                ui,
                tokens,
                "Thêm tài khoản",
                VsButtonVariant::Primary,
                0.0,
                false,
            )
            .clicked()
            {
                state.open(AccountScreen::Choose);
            }
        });
    });
    let _ = Frame::NONE;
}
