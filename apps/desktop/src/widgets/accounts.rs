//! Add-calendar flow, calendar checklist, account / calendar menus, F-Eco sign-in and the
//! "add a person's calendar" dialog (see `docs/mockups/accounts/`).

use crate::data::{Calendar, EffectiveRole};
use crate::fonts::{font_bold, font_medium};
use crate::icons::{Icon, icon_button, paint_icon};
use crate::local::{AccountGroup, AccountRequest, ProviderKind, sync_status_text};
use crate::theme::{ThemeTokens, ds};
use crate::widgets::brand::{Brand, paint_brand};
use crate::widgets::vs::{
    VsButtonVariant, VsTone, vs_button, vs_dialog_frame, vs_menu_frame, vs_message,
};
use egui::{Align2, Color32, Margin, Pos2, RichText, Stroke, pos2, vec2};
use vietcal_client::{Grant, GrantRole, Group, PrincipalType, User};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AccountScreen {
    #[default]
    Closed,
    /// Small chooser under the + button.
    Choose,
    Google,
    Microsoft,
    Apple,
    Other,
    /// Calendar checklist of the account with this group key.
    Checklist(String),
    /// Confirm removing the account with this group key.
    ConfirmRemove(String),
    Feco,
    Person,
    /// Calendar sharing (ACL grants editor) for a manageable VietCalendar server calendar.
    ShareCalendar(String),
}

/// Target of a … menu in the sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuTarget {
    Account(String),
    Calendar(String),
}

#[derive(Default)]
pub struct AccountDialogState {
    pub screen: AccountScreen,
    /// Where the chooser pops up (under the + button).
    pub anchor: Pos2,
    pub url: String,
    pub apple_id: String,
    pub password: String,
    pub busy: bool,
    pub error: Option<String>,
    pub show_dev_login: bool,
    /// Checklist working copy: `(calendar id, checked)`.
    pub checklist: Vec<(String, bool)>,
    pub menu: Option<(MenuTarget, Pos2)>,
    pub person_query: String,
    /// Pass number when the chooser or a menu was opened (ignore that pass's outside click).
    pub opened_at: u64,
    /// Working copy of ACL grants for `AccountScreen::ShareCalendar`.
    pub share_grants: Vec<Grant>,
    pub share_loaded_for: Option<String>,
    pub share_add_principal: String,
    pub share_add_is_group: bool,
    pub share_add_role: Option<GrantRole>,
}

impl AccountDialogState {
    pub fn open(&mut self, screen: AccountScreen) {
        self.screen = screen;
        self.url.clear();
        self.apple_id.clear();
        self.password.clear();
        self.busy = false;
        self.error = None;
        self.menu = None;
        self.share_loaded_for = None;
        self.share_grants.clear();
        self.share_add_principal.clear();
        self.share_add_is_group = false;
        self.share_add_role = Some(GrantRole::Details);
    }

    pub fn open_checklist(&mut self, group: &AccountGroup) {
        self.open(AccountScreen::Checklist(group.key.clone()));
        self.checklist = group
            .calendars
            .iter()
            .map(|c| (c.id.clone(), c.selected))
            .collect();
    }

    pub fn close(&mut self) {
        self.open(AccountScreen::Closed);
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

/// One search result in the add-a-person dialog.
pub struct PersonOption {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub added: bool,
}

pub struct PersonForm<'a> {
    pub signed_in: bool,
    pub options: &'a [PersonOption],
}

pub struct ShareForm<'a> {
    pub calendars: &'a [Calendar],
    pub people: &'a [User],
    pub groups: &'a [Group],
    pub grants: Option<Result<&'a [Grant], &'a str>>,
}

pub enum AccountDialogAction {
    None,
    Connect(AccountRequest),
    FEcoBrowser,
    FEcoDev,
    FEcoSignOut,
    Refresh(String),
    Remove(String),
    /// `(group key, selected calendar ids)`.
    SelectCalendars(String, Vec<String>),
    SetColor(String, String),
    /// Search text changed in the person dialog.
    PersonQuery(String),
    AddPerson(String),
    OpenFeco,
    OpenShareCalendar(String),
    SaveCalendarGrants(String, Vec<Grant>),
}

/// Calendar colours offered by the calendar menu (jade, indigo, terracotta, ocean, plum, olive).
pub const COLOR_CHOICES: [&str; 6] = [
    "#0f6e5c", "#4b55b8", "#a8501f", "#1d6a96", "#8e3f8c", "#5d6b1c",
];

/// Host name of a calendar URL for use as a default label (never the path/query, which can hold
/// secrets).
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

fn title_for(screen: &AccountScreen) -> &'static str {
    match screen {
        AccountScreen::Google => "Thêm lịch Google",
        AccountScreen::Microsoft => "Thêm lịch Outlook",
        AccountScreen::Apple => "Thêm lịch Apple",
        AccountScreen::Other => "Thêm lịch khác",
        AccountScreen::Checklist(_) => "Chọn lịch",
        AccountScreen::ConfirmRemove(_) => "Gỡ tài khoản",
        AccountScreen::Feco => "Kết nối V-Eco",
        AccountScreen::Person => "Thêm lịch người khác",
        AccountScreen::ShareCalendar(_) => "Chia sẻ lịch",
        AccountScreen::Closed | AccountScreen::Choose => "",
    }
}

fn field_label(ui: &mut egui::Ui, tokens: &ThemeTokens, text: &str) {
    ui.add_space(8.0);
    ui.label(
        RichText::new(text)
            .font(font_bold(ds::TEXT_SMALL))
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

fn body(ui: &mut egui::Ui, tokens: &ThemeTokens, text: &str) {
    ui.label(
        RichText::new(text)
            .font(font_medium(ds::TEXT_BODY_UI))
            .color(tokens.fg),
    );
}

fn link_button(ui: &mut egui::Ui, tokens: &ThemeTokens, text: &str) -> bool {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .font(font_bold(ds::TEXT_SMALL))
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
    enabled: bool,
) -> (bool, bool) {
    ui.add_space(14.0);
    let mut back_clicked = false;
    let mut primary_clicked = false;
    ui.horizontal(|ui| {
        back_clicked = link_button(ui, tokens, back);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(enabled, |ui| {
                primary_clicked =
                    vs_button(ui, tokens, primary, VsButtonVariant::Primary, 0.0, false).clicked();
            });
        });
    });
    (back_clicked, primary_clicked)
}

fn separator(ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, tokens.border),
    );
}

fn scrim(ctx: &egui::Context) {
    let rect = ctx.content_rect();
    egui::Area::new(egui::Id::NULL.with("account_scrim"))
        .order(egui::Order::Middle)
        .fixed_pos(rect.min)
        .show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(rect.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(r, 0.0, Color32::from_black_alpha(90));
        });
}

/// Render the active dialog and the open … menu. Returns the action chosen this frame.
#[allow(clippy::too_many_arguments)]
pub fn show_account_dialog(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    groups: &[AccountGroup],
    feco: FecoForm<'_>,
    person: PersonForm<'_>,
    share: ShareForm<'_>,
) -> AccountDialogAction {
    let mut action = AccountDialogAction::None;
    show_menu(ctx, tokens, state, groups, share.calendars, &mut action);
    if !state.is_open() {
        return action;
    }
    scrim(ctx);
    let mut close = false;
    let mut back = false;

    if state.screen == AccountScreen::Choose {
        show_chooser(ctx, tokens, state, &mut close);
    } else {
        egui::Area::new(egui::Id::NULL.with("account_dialog"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                vs_dialog_frame(tokens)
                    .inner_margin(Margin::same(ds::PAD_COMPACT as i8 + 12))
                    .show(ui, |ui| {
                        ui.set_width(440.0);
                        ui.horizontal(|ui| {
                            let brand = match state.screen {
                                AccountScreen::Google => Some(Brand::Google),
                                AccountScreen::Microsoft => Some(Brand::Microsoft),
                                AccountScreen::Apple => Some(Brand::Apple),
                                AccountScreen::Other => Some(Brand::Link),
                                _ => None,
                            };
                            if let Some(brand) = brand {
                                let (r, _) =
                                    ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::hover());
                                paint_brand(ui.painter(), tokens, r, brand);
                            }
                            ui.label(
                                RichText::new(title_for(&state.screen))
                                    .font(font_bold(ds::TEXT_H2))
                                    .color(tokens.heading),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_button(
                                        ui,
                                        32.0,
                                        Icon::Close,
                                        tokens.muted_fg,
                                        tokens.muted_bg,
                                        "Đóng",
                                    )
                                    .clicked()
                                    {
                                        close = true;
                                    }
                                },
                            );
                        });
                        if let Some(err) = state.error.clone() {
                            ui.add_space(8.0);
                            vs_message(ui, tokens, VsTone::Error, &err, |_| {});
                        }
                        match state.screen.clone() {
                            AccountScreen::Google => show_oauth(
                                ui,
                                tokens,
                                state,
                                "Một cửa sổ trình duyệt sẽ mở để bạn chọn tài khoản Google. VietCalendar sẽ xem và ghi sự kiện vào lịch Google của bạn (hai chiều).",
                                "Đăng nhập bằng Google",
                                Brand::Google,
                                AccountRequest::Google,
                                &mut action,
                                &mut back,
                            ),
                            AccountScreen::Microsoft => show_oauth(
                                ui,
                                tokens,
                                state,
                                "Một cửa sổ trình duyệt sẽ mở để bạn đăng nhập tài khoản Microsoft (Outlook, Microsoft 365). VietCalendar sẽ xem và ghi sự kiện vào lịch của bạn (hai chiều).",
                                "Đăng nhập bằng Microsoft",
                                Brand::Microsoft,
                                AccountRequest::Microsoft,
                                &mut action,
                                &mut back,
                            ),
                            AccountScreen::Apple => {
                                show_apple(ui, tokens, state, &mut action, &mut back)
                            }
                            AccountScreen::Other => {
                                show_other(ui, tokens, state, &mut action, &mut back)
                            }
                            AccountScreen::Checklist(key) => show_checklist(
                                ui, tokens, state, groups, &key, &mut action, &mut close,
                            ),
                            AccountScreen::ConfirmRemove(key) => show_confirm_remove(
                                ui, tokens, state, groups, &key, &mut action, &mut close,
                            ),
                            AccountScreen::Feco => {
                                show_feco(ui, tokens, state, feco, &mut action, &mut close)
                            }
                            AccountScreen::Person => {
                                show_person(ui, tokens, state, &person, &mut action, &mut close)
                            }
                            AccountScreen::ShareCalendar(cal_id) => show_share_calendar(
                                ui, tokens, state, &share, &cal_id, &mut action, &mut close,
                            ),
                            AccountScreen::Closed | AccountScreen::Choose => {}
                        }
                    });
            });
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if close {
        state.close();
    } else if back {
        state.open(AccountScreen::Choose);
    }
    action
}

fn show_chooser(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    close: &mut bool,
) {
    let items: [(&str, &str, AccountScreen, Brand); 4] = [
        (
            "Google",
            "Đăng nhập bằng Google",
            AccountScreen::Google,
            Brand::Google,
        ),
        (
            "Microsoft (Outlook)",
            "Đăng nhập bằng Microsoft",
            AccountScreen::Microsoft,
            Brand::Microsoft,
        ),
        (
            "Apple (iCloud)",
            "Lịch Apple của bạn",
            AccountScreen::Apple,
            Brand::Apple,
        ),
        (
            "Khác",
            "Dán liên kết lịch (.ics)",
            AccountScreen::Other,
            Brand::Link,
        ),
    ];
    let pos = state.anchor;
    let resp = egui::Area::new(egui::Id::NULL.with("account_chooser"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            vs_menu_frame(tokens).show(ui, |ui| {
                ui.set_width(280.0);
                for (title, subtitle, screen, brand) in items {
                    let (rect, r) = ui.allocate_exact_size(vec2(272.0, 54.0), egui::Sense::click());
                    if r.hovered() {
                        ui.painter()
                            .rect_filled(rect, ds::RADIUS_SM, tokens.muted_bg);
                    }
                    paint_brand(
                        ui.painter(),
                        tokens,
                        egui::Rect::from_center_size(
                            pos2(rect.left() + 24.0, rect.center().y),
                            vec2(20.0, 20.0),
                        ),
                        brand,
                    );
                    ui.painter().text(
                        pos2(rect.left() + 44.0, rect.top() + 18.0),
                        Align2::LEFT_CENTER,
                        title,
                        font_bold(ds::TEXT_BODY_UI),
                        tokens.heading,
                    );
                    ui.painter().text(
                        pos2(rect.left() + 44.0, rect.top() + 38.0),
                        Align2::LEFT_CENTER,
                        subtitle,
                        font_medium(12.5),
                        tokens.muted_fg,
                    );
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
                    if r.clicked() {
                        state.open(screen);
                    }
                }
            });
        });
    let outside = ctx
        .input(|i| i.pointer.interact_pos())
        .is_some_and(|p| !resp.response.rect.contains(p));
    if ctx.input(|i| i.pointer.any_click())
        && outside
        && ctx.cumulative_pass_nr() != state.opened_at
    {
        *close = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn show_oauth(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    explain: &str,
    button: &str,
    brand: Brand,
    request: AccountRequest,
    action: &mut AccountDialogAction,
    back: &mut bool,
) {
    ui.add_space(8.0);
    body(ui, tokens, explain);
    ui.add_space(14.0);
    ui.add_enabled_ui(!state.busy, |ui| {
        let resp = vs_button(
            ui,
            tokens,
            if state.busy {
                "Đang chờ trình duyệt…"
            } else {
                button
            },
            VsButtonVariant::Secondary,
            ui.available_width(),
            false,
        );
        paint_brand(
            ui.painter(),
            tokens,
            egui::Rect::from_center_size(
                pos2(resp.rect.left() + 28.0, resp.rect.center().y),
                vec2(20.0, 20.0),
            ),
            brand,
        );
        if resp.clicked() {
            state.busy = true;
            state.error = None;
            *action = AccountDialogAction::Connect(request);
        }
    });
    ui.add_space(8.0);
    *back |= link_button(ui, tokens, "Quay lại");
}

fn show_apple(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    action: &mut AccountDialogAction,
    back: &mut bool,
) {
    ui.add_space(8.0);
    if cfg!(target_os = "macos") {
        body(
            ui,
            tokens,
            "Máy Mac đã có sẵn lịch iCloud của bạn. VietCalendar cần được phép xem và sửa lịch trên máy; macOS sẽ hỏi quyền một lần.",
        );
        let (b, p) = footer(
            ui,
            tokens,
            "Quay lại",
            if state.busy {
                "Đang chờ…"
            } else {
                "Cho phép và thêm"
            },
            !state.busy,
        );
        *back |= b;
        if p {
            state.busy = true;
            *action = AccountDialogAction::Connect(AccountRequest::AppleSystem);
        }
        return;
    }
    body(
        ui,
        tokens,
        "Apple không cho đăng nhập lịch bằng một nút. Cần một mật khẩu riêng cho ứng dụng, tạo mất khoảng 1 phút.",
    );
    ui.add_space(10.0);
    if vs_button(
        ui,
        tokens,
        "Mở trang Apple để tạo mật khẩu ↗",
        VsButtonVariant::Secondary,
        ui.available_width(),
        true,
    )
    .clicked()
    {
        ui.ctx().open_url(egui::OpenUrl::new_tab(
            "https://account.apple.com/account/manage",
        ));
    }
    field_label(ui, tokens, "Tài khoản Apple");
    text_field(
        ui,
        &mut state.apple_id,
        "ten@icloud.com",
        "Tài khoản Apple",
        false,
        !state.busy,
    );
    field_label(ui, tokens, "Mật khẩu riêng cho ứng dụng");
    text_field(
        ui,
        &mut state.password,
        "xxxx-xxxx-xxxx-xxxx",
        "Mật khẩu riêng cho ứng dụng",
        true,
        !state.busy,
    );
    ui.add_space(6.0);
    ui.label(
        RichText::new("Mật khẩu được lưu trong kho khóa của hệ điều hành.")
            .font(font_medium(12.5))
            .color(tokens.muted_fg),
    );
    let enabled = !state.busy && !state.apple_id.trim().is_empty() && !state.password.is_empty();
    let (b, p) = footer(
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
    *back |= b;
    if p {
        state.busy = true;
        state.error = None;
        *action = AccountDialogAction::Connect(AccountRequest::AppleCalDav {
            apple_id: state.apple_id.trim().to_string(),
            app_password: state.password.clone(),
        });
    }
}

fn show_other(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    action: &mut AccountDialogAction,
    back: &mut bool,
) {
    field_label(ui, tokens, "Dán liên kết lịch (.ics)");
    text_field(
        ui,
        &mut state.url,
        "https://",
        "Liên kết lịch .ics",
        false,
        !state.busy,
    );
    ui.add_space(10.0);
    vs_message(
        ui,
        tokens,
        VsTone::Info,
        "Chỉ đọc (có khóa) · Tự cập nhật mỗi 15 phút.",
        |_| {},
    );
    let enabled = !state.busy && !state.url.trim().is_empty();
    let (b, p) = footer(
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
    *back |= b;
    if p {
        state.busy = true;
        state.error = None;
        *action = AccountDialogAction::Connect(AccountRequest::Ics {
            url: state.url.trim().to_string(),
        });
    }
}

fn show_checklist(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    groups: &[AccountGroup],
    key: &str,
    action: &mut AccountDialogAction,
    close: &mut bool,
) {
    let Some(group) = groups.iter().find(|g| g.key == key) else {
        *close = true;
        return;
    };
    ui.add_space(6.0);
    body(
        ui,
        tokens,
        &format!("{} · chọn các lịch muốn xem và đồng bộ.", group.label),
    );
    ui.add_space(8.0);
    for cal in &group.calendars {
        if let Some((_, checked)) = state.checklist.iter_mut().find(|(id, _)| *id == cal.id) {
            let label = if cal.writable {
                cal.name.clone()
            } else {
                format!("{} · chỉ đọc", cal.name)
            };
            ui.checkbox(checked, label);
        }
    }
    ui.add_space(8.0);
    let (b, p) = footer(ui, tokens, "Quay lại", "Xong", true);
    if b {
        *close = true;
    }
    if p {
        let selected = state
            .checklist
            .iter()
            .filter(|(_, on)| *on)
            .map(|(id, _)| id.clone())
            .collect();
        *action = AccountDialogAction::SelectCalendars(key.to_string(), selected);
        *close = true;
    }
}

fn show_confirm_remove(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    _state: &mut AccountDialogState,
    groups: &[AccountGroup],
    key: &str,
    action: &mut AccountDialogAction,
    close: &mut bool,
) {
    let label = groups
        .iter()
        .find(|g| g.key == key)
        .map(|g| g.label.clone())
        .unwrap_or_default();
    ui.add_space(8.0);
    body(
        ui,
        tokens,
        &format!(
            "Gỡ {label}? Các lịch, dữ liệu đã tải và thay đổi chưa gửi của tài khoản này sẽ bị xóa khỏi máy. Lịch gốc không bị ảnh hưởng."
        ),
    );
    ui.add_space(14.0);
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
            *action = AccountDialogAction::Remove(key.to_string());
            *close = true;
        }
        if vs_button(ui, tokens, "Giữ lại", VsButtonVariant::Secondary, 0.0, true).clicked() {
            *close = true;
        }
    });
}

fn show_feco(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    feco: FecoForm<'_>,
    action: &mut AccountDialogAction,
    close: &mut bool,
) {
    ui.add_space(8.0);
    if let Some(who) = feco.signed_in_as {
        vs_message(
            ui,
            tokens,
            VsTone::Ok,
            &format!("Đã kết nối V-Eco: {who}"),
            |_| {},
        );
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if link_button(ui, tokens, "Đóng") {
                *close = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if vs_button(
                    ui,
                    tokens,
                    "Đăng xuất V-Eco",
                    VsButtonVariant::DangerOutline,
                    0.0,
                    false,
                )
                .clicked()
                {
                    *action = AccountDialogAction::FEcoSignOut;
                    *close = true;
                }
            });
        });
        return;
    }
    body(ui, tokens, "Đồng bộ và gửi lời mời");
    if let Some(err) = feco.error {
        ui.add_space(8.0);
        vs_message(ui, tokens, VsTone::Error, err, |_| {});
    }
    if let Some(status) = feco.status {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(
                RichText::new(status)
                    .font(font_medium(ds::TEXT_SMALL))
                    .color(tokens.muted_fg),
            );
        });
    }
    let (b, p) = footer(ui, tokens, "Đóng", "Đăng nhập V-Eco", !feco.busy);
    if b {
        *close = true;
    }
    if p {
        *action = AccountDialogAction::FEcoBrowser;
    }
    ui.add_space(6.0);
    if link_button(
        ui,
        tokens,
        if state.show_dev_login {
            "Ẩn tùy chọn nâng cao"
        } else {
            "Nâng cao · Máy chủ và mật khẩu"
        },
    ) {
        state.show_dev_login = !state.show_dev_login;
    }
    if state.show_dev_login {
        field_label(ui, tokens, "Máy chủ");
        text_field(
            ui,
            feco.server_url,
            "https://vietcalendar-api.onrender.com",
            "Máy chủ",
            false,
            !feco.busy,
        );
        field_label(ui, tokens, "Email");
        text_field(
            ui,
            feco.email,
            "owner@vietcalendar.example",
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

fn show_person(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    person: &PersonForm<'_>,
    action: &mut AccountDialogAction,
    close: &mut bool,
) {
    ui.add_space(6.0);
    if !crate::org::SERVER_DIRECTORY_ENABLED {
        body(ui, tokens, crate::org::WORK_DIRECTORY_REQUIRED);
        *close = link_button(ui, tokens, "Đóng");
        return;
    }
    body(
        ui,
        tokens,
        "Chỉ xem được lịch của người đã chia sẻ cho bạn hoặc người trong tổ chức.",
    );
    if !person.signed_in {
        ui.add_space(10.0);
        vs_message(
            ui,
            tokens,
            VsTone::Info,
            "Cần đăng nhập V-Eco để dùng danh bạ máy chủ.",
            |_| {},
        );
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if link_button(ui, tokens, "Đóng") {
                *close = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if vs_button(
                    ui,
                    tokens,
                    "Đăng nhập V-Eco",
                    VsButtonVariant::Primary,
                    0.0,
                    true,
                )
                .clicked()
                {
                    *action = AccountDialogAction::OpenFeco;
                }
            });
        });
        return;
    }
    ui.add_space(8.0);
    let resp = ui.add(
        egui::TextEdit::singleline(&mut state.person_query)
            .hint_text("Tìm người theo tên hoặc email")
            .desired_width(f32::INFINITY)
            .min_size(vec2(0.0, 40.0)),
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Tìm người"));
    if resp.changed() {
        *action = AccountDialogAction::PersonQuery(state.person_query.clone());
    }
    ui.add_space(8.0);
    for opt in person.options.iter().take(8) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(&opt.name)
                        .font(font_bold(ds::TEXT_BODY_UI))
                        .color(tokens.heading),
                );
                ui.label(
                    RichText::new(&opt.subtitle)
                        .font(font_medium(12.5))
                        .color(tokens.muted_fg),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if opt.added {
                    ui.label(
                        RichText::new("Đã thêm")
                            .font(font_bold(12.0))
                            .color(tokens.info_fg),
                    );
                } else if vs_button(ui, tokens, "Thêm", VsButtonVariant::Secondary, 0.0, true)
                    .clicked()
                {
                    *action = AccountDialogAction::AddPerson(opt.id.clone());
                }
            });
        });
        separator(ui, tokens);
    }
    ui.add_space(8.0);
    if link_button(ui, tokens, "Đóng") {
        *close = true;
    }
}

fn grant_role_label(role: GrantRole) -> &'static str {
    match role {
        GrantRole::Busy => "Chỉ xem bận/rảnh",
        GrantRole::Details => "Xem chi tiết",
        GrantRole::Edit => "Sửa sự kiện",
        GrantRole::Manage => "Quản lý và chia sẻ",
    }
}

fn show_share_calendar(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    share: &ShareForm<'_>,
    cal_id: &str,
    action: &mut AccountDialogAction,
    close: &mut bool,
) {
    let cal_name = share
        .calendars
        .iter()
        .find(|c| c.id == cal_id)
        .map(|c| c.name.as_str())
        .unwrap_or("Lịch");
    ui.add_space(6.0);
    body(
        ui,
        tokens,
        &format!("Chia sẻ “{cal_name}” với đồng nghiệp hoặc nhóm trong tổ chức."),
    );

    if state.share_loaded_for.as_deref() != Some(cal_id)
        && let Some(Ok(grants)) = share.grants
    {
        state.share_grants = grants.to_vec();
        state.share_loaded_for = Some(cal_id.to_string());
    }

    match share.grants {
        None => {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new("Đang tải danh sách quyền chia sẻ…")
                        .font(font_medium(ds::TEXT_SMALL))
                        .color(tokens.muted_fg),
                );
            });
            ui.add_space(10.0);
            if link_button(ui, tokens, "Đóng") {
                *close = true;
            }
            return;
        }
        Some(Err(err)) => {
            ui.add_space(8.0);
            vs_message(ui, tokens, VsTone::Error, err, |_| {});
            ui.add_space(8.0);
            if link_button(ui, tokens, "Đóng") {
                *close = true;
            }
            return;
        }
        Some(Ok(_)) => {}
    }

    ui.add_space(10.0);
    if state.share_grants.is_empty() {
        ui.label(
            RichText::new("Chưa chia sẻ với ai.")
                .font(font_medium(ds::TEXT_SMALL))
                .color(tokens.muted_fg),
        );
    } else {
        let mut remove_idx: Option<usize> = None;
        for (idx, grant) in state.share_grants.iter_mut().enumerate() {
            let principal_name = match grant.principal_type {
                PrincipalType::User => share
                    .people
                    .iter()
                    .find(|u| u.id == grant.principal_id)
                    .map(|u| format!("{} ({})", u.name, u.email))
                    .unwrap_or_else(|| grant.principal_id.clone()),
                PrincipalType::Group => share
                    .groups
                    .iter()
                    .find(|g| g.id == grant.principal_id)
                    .map(|g| format!("Nhóm: {}", g.name))
                    .unwrap_or_else(|| grant.principal_id.clone()),
            };
            ui.horizontal(|ui| {
                ui.add_sized(
                    vec2(190.0, 28.0),
                    egui::Label::new(
                        RichText::new(&principal_name)
                            .font(font_medium(12.5))
                            .color(tokens.heading),
                    )
                    .truncate(),
                );
                let role_cb = egui::ComboBox::from_id_salt(("share_role", idx))
                    .selected_text(grant_role_label(grant.role))
                    .width(156.0)
                    .show_ui(ui, |ui| {
                        for role in [
                            GrantRole::Busy,
                            GrantRole::Details,
                            GrantRole::Edit,
                            GrantRole::Manage,
                        ] {
                            ui.selectable_value(&mut grant.role, role, grant_role_label(role));
                        }
                    });
                let role_label = format!("Quyền của {principal_name}");
                role_cb.response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::ComboBox, true, role_label.clone())
                });
                let rm = ui.button("Bỏ");
                let rm_label = format!("Bỏ quyền của {principal_name}");
                rm.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, rm_label.clone())
                });
                if rm.clicked() {
                    remove_idx = Some(idx);
                }
            });
            ui.add_space(4.0);
        }
        if let Some(idx) = remove_idx {
            state.share_grants.remove(idx);
        }
    }

    ui.add_space(10.0);
    separator(ui, tokens);
    field_label(ui, tokens, "Thêm người hoặc nhóm");
    ui.horizontal(|ui| {
        let selected_label = if state.share_add_principal.is_empty() {
            "Chọn người hoặc nhóm…".to_string()
        } else if state.share_add_is_group {
            share
                .groups
                .iter()
                .find(|g| g.id == state.share_add_principal)
                .map(|g| format!("Nhóm: {}", g.name))
                .unwrap_or_else(|| state.share_add_principal.clone())
        } else {
            share
                .people
                .iter()
                .find(|u| u.id == state.share_add_principal)
                .map(|u| u.name.clone())
                .unwrap_or_else(|| state.share_add_principal.clone())
        };
        let principal_cb = egui::ComboBox::from_id_salt("share_add_principal")
            .selected_text(selected_label)
            .width(196.0)
            .show_ui(ui, |ui| {
                for u in share.people {
                    let already = state
                        .share_grants
                        .iter()
                        .any(|g| g.principal_type == PrincipalType::User && g.principal_id == u.id);
                    if already {
                        continue;
                    }
                    if ui
                        .selectable_label(
                            !state.share_add_is_group && state.share_add_principal == u.id,
                            format!("{} · {}", u.name, u.email),
                        )
                        .clicked()
                    {
                        state.share_add_principal = u.id.clone();
                        state.share_add_is_group = false;
                    }
                }
                for g in share.groups {
                    let already = state.share_grants.iter().any(|gr| {
                        gr.principal_type == PrincipalType::Group && gr.principal_id == g.id
                    });
                    if already {
                        continue;
                    }
                    if ui
                        .selectable_label(
                            state.share_add_is_group && state.share_add_principal == g.id,
                            format!("Nhóm: {}", g.name),
                        )
                        .clicked()
                    {
                        state.share_add_principal = g.id.clone();
                        state.share_add_is_group = true;
                    }
                }
            });
        principal_cb.response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Chọn người hoặc nhóm")
        });

        let mut add_role = state.share_add_role.unwrap_or(GrantRole::Details);
        let add_role_cb = egui::ComboBox::from_id_salt("share_add_role")
            .selected_text(grant_role_label(add_role))
            .width(142.0)
            .show_ui(ui, |ui| {
                for role in [
                    GrantRole::Busy,
                    GrantRole::Details,
                    GrantRole::Edit,
                    GrantRole::Manage,
                ] {
                    ui.selectable_value(&mut add_role, role, grant_role_label(role));
                }
            });
        add_role_cb.response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Chọn quyền chia sẻ")
        });
        state.share_add_role = Some(add_role);

        let can_add = !state.share_add_principal.is_empty();
        ui.add_enabled_ui(can_add, |ui| {
            if vs_button(ui, tokens, "Thêm", VsButtonVariant::Secondary, 0.0, true).clicked() {
                state.share_grants.push(Grant {
                    principal_type: if state.share_add_is_group {
                        PrincipalType::Group
                    } else {
                        PrincipalType::User
                    },
                    principal_id: std::mem::take(&mut state.share_add_principal),
                    role: add_role,
                });
                state.share_add_is_group = false;
            }
        });
    });

    let (b, p) = footer(ui, tokens, "Đóng", "Lưu", true);
    if b {
        *close = true;
    }
    if p {
        *action =
            AccountDialogAction::SaveCalendarGrants(cal_id.to_string(), state.share_grants.clone());
        *close = true;
    }
}

/// The small … menu of an account (sync now, choose calendars, remove) or a calendar (colour,
/// share, sync now, stop syncing).
fn show_menu(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    state: &mut AccountDialogState,
    groups: &[AccountGroup],
    calendars: &[Calendar],
    action: &mut AccountDialogAction,
) {
    let Some((target, pos)) = state.menu.clone() else {
        return;
    };
    let mut done = false;
    let mut open_checklist: Option<String> = None;
    let mut reconnect = None;
    let mut confirm_remove: Option<String> = None;
    let resp = egui::Area::new(egui::Id::NULL.with("account_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            vs_menu_frame(tokens).show(ui, |ui| {
                ui.set_width(220.0);
                let item = |ui: &mut egui::Ui, text: &str, danger: bool| -> bool {
                    ui.add(
                        egui::Button::new(
                            RichText::new(text)
                                .font(font_medium(ds::TEXT_SMALL))
                                .color(if danger { tokens.danger_fg } else { tokens.fg }),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .corner_radius(ds::RADIUS_SM)
                        .min_size(vec2(212.0, 34.0)),
                    )
                    .clicked()
                };
                match &target {
                    MenuTarget::Account(key) => {
                        let group = groups.iter().find(|g| &g.key == key);
                        let is_feco = group.is_some_and(|g| g.account.is_none());
                        if let Some(group) = group
                            && matches!(
                                group.state,
                                vietcal_store::SyncState::ReauthRequired
                                    | vietcal_store::SyncState::Error
                                    | vietcal_store::SyncState::KeychainLocked
                            )
                        {
                            ui.label(sync_status_text(group));
                            let screen = match group.kind {
                                ProviderKind::Google => Some(AccountScreen::Google),
                                ProviderKind::Microsoft => Some(AccountScreen::Microsoft),
                                _ => None,
                            };
                            if let Some(screen) = screen
                                && item(ui, "Kết nối lại", false)
                            {
                                reconnect = Some(screen);
                            }
                        }
                        if !is_feco && item(ui, "Đồng bộ lại", false) {
                            *action = AccountDialogAction::Refresh(key.clone());
                            done = true;
                        }
                        if !is_feco && item(ui, "Chọn lịch…", false) {
                            open_checklist = Some(key.clone());
                            done = true;
                        }
                        separator(ui, tokens);
                        if is_feco {
                            if item(ui, "Tài khoản V-Eco…", false) {
                                *action = AccountDialogAction::OpenFeco;
                                done = true;
                            }
                        } else if item(ui, "Gỡ tài khoản", true) {
                            confirm_remove = Some(key.clone());
                            done = true;
                        }
                    }
                    MenuTarget::Calendar(id) => {
                        ui.horizontal(|ui| {
                            ui.add_space(8.0);
                            for hex in COLOR_CHOICES {
                                let color = tokens.resolve_calendar_color(hex);
                                let (r, resp) =
                                    ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::click());
                                ui.painter().circle_filled(r.center(), 9.0, color);
                                resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::Button,
                                        true,
                                        "Đổi màu lịch",
                                    )
                                });
                                if resp.clicked() {
                                    *action =
                                        AccountDialogAction::SetColor(id.clone(), hex.to_string());
                                    done = true;
                                }
                            }
                        });
                        let group = groups
                            .iter()
                            .find(|g| g.calendars.iter().any(|c| &c.id == id));
                        let is_manageable_server_cal = group
                            .is_some_and(|g| g.kind == ProviderKind::FEco || g.account.is_none())
                            && calendars
                                .iter()
                                .find(|c| &c.id == id)
                                .is_some_and(|c| c.effective_role == EffectiveRole::Manage);
                        if is_manageable_server_cal && item(ui, "Chia sẻ lịch…", false) {
                            *action = AccountDialogAction::OpenShareCalendar(id.clone());
                            done = true;
                        }
                        if let Some(g) = group.filter(|g| g.account.is_some() && !g.is_device())
                            && item(ui, "Đồng bộ lại", false)
                        {
                            *action = AccountDialogAction::Refresh(g.key.clone());
                            done = true;
                        }
                        if let Some(g) = group.filter(|g| g.account.is_some() && !g.is_device())
                            && item(ui, "Ngừng đồng bộ lịch này", false)
                        {
                            let rest = g
                                .calendars
                                .iter()
                                .filter(|c| c.selected && &c.id != id)
                                .map(|c| c.id.clone())
                                .collect();
                            *action = AccountDialogAction::SelectCalendars(g.key.clone(), rest);
                            done = true;
                        }
                    }
                }
            });
        });
    let outside = ctx
        .input(|i| i.pointer.interact_pos())
        .is_some_and(|p| !resp.response.rect.contains(p));
    if ctx.input(|i| i.pointer.any_click())
        && outside
        && ctx.cumulative_pass_nr() != state.opened_at
    {
        done = true;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        done = true;
    }
    if let Some(screen) = reconnect {
        state.open(screen);
        return;
    }
    if let Some(key) = open_checklist
        && let Some(group) = groups.iter().find(|g| g.key == key)
    {
        let group = group.clone();
        state.open_checklist(&group);
        return;
    }
    if let Some(key) = confirm_remove {
        state.open(AccountScreen::ConfirmRemove(key));
        return;
    }
    if done {
        state.menu = None;
    }
}

/// "Lịch" dropdown grouped by account. Read-only calendars are listed dimmed with a lock and
/// cannot be selected. Without account groups it lists the writable calendars flat.
pub fn calendar_picker(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    salt: &str,
    groups: &[AccountGroup],
    calendars: &[crate::data::Calendar],
    selected: &mut String,
    width: f32,
) -> egui::Response {
    let writable = |c: &crate::data::Calendar| {
        matches!(
            c.effective_role,
            crate::data::EffectiveRole::Edit | crate::data::EffectiveRole::Manage
        )
    };
    let current = calendars
        .iter()
        .find(|c| &c.id == selected)
        .map(|c| {
            let account = groups
                .iter()
                .find(|g| g.calendars.iter().any(|gc| gc.id == c.id))
                .filter(|g| !g.is_device())
                .map(|g| format!(" · {}", g.label))
                .unwrap_or_default();
            format!("{}{}", c.name, account)
        })
        .unwrap_or_else(|| "Chọn lịch".to_string());
    ui.scope(|ui| {
        let width = width.min(ui.available_width());
        ui.set_width(width);
        egui::ComboBox::from_id_salt(salt)
            .selected_text(&current)
            .width(width)
            .truncate()
            .show_ui(ui, |ui| {
                if groups.is_empty() {
                    for cal in calendars.iter().filter(|cal| writable(cal)) {
                        let button = egui::Button::selectable(*selected == cal.id, &cal.name);
                        if ui.add(button.truncate()).on_hover_text(&cal.name).clicked() {
                            selected.clone_from(&cal.id);
                        }
                    }
                    return;
                }
                for group in groups {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&group.label)
                                .font(font_bold(12.0))
                                .color(tokens.muted_fg),
                        )
                        .truncate(),
                    );
                    for gc in &group.calendars {
                        let Some(cal) = calendars.iter().find(|c| c.id == gc.id) else {
                            continue;
                        };
                        let can = writable(cal) && gc.writable;
                        let color = tokens.resolve_calendar_color(&cal.color);
                        let dot = egui::Atom::paint(vec2(10.0, 10.0), |ui, args| {
                            ui.painter().circle_filled(args.rect.center(), 5.0, color);
                        });
                        let lock = egui::Atom::paint(vec2(14.0, 14.0), |ui, args| {
                            if !can {
                                paint_icon(ui.painter(), args.rect, Icon::Lock, tokens.muted_fg);
                            }
                        });
                        let label = if can {
                            cal.name.clone()
                        } else {
                            format!("{} · chỉ đọc", cal.name)
                        };
                        let button = egui::Button::selectable(*selected == cal.id, (dot, &label))
                            .right_text(lock)
                            .min_size(vec2(ui.available_width(), 0.0))
                            .truncate();
                        let response = ui
                            .add_enabled(can, button)
                            .on_hover_text(&label)
                            .on_disabled_hover_text(&label);
                        if response.clicked() {
                            selected.clone_from(&cal.id);
                        }
                    }
                }
            })
            .response
            .on_hover_text(current)
    })
    .inner
}
