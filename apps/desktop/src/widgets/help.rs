use crate::fonts::font_bold;
use crate::icons::{Icon, icon_button};
use crate::theme::{ThemeTokens, ds};
use crate::widgets::vs::vs_dialog_frame;
use egui::{
    Align2, Color32, CornerRadius, Frame, Key, Margin, Pos2, Rect, RichText, ScrollArea, Stroke,
    pos2, vec2,
};
use std::path::PathBuf;

pub struct HelpArticle {
    pub slug: &'static str,
    pub title: &'static str,
    pub body: &'static str,
}

pub struct HelpGroup {
    pub title: &'static str,
    pub slugs: &'static [&'static str],
}

pub const HELP_GROUPS: &[HelpGroup] = &[
    HelpGroup {
        title: "Cơ bản",
        slugs: &["bat-dau", "tai-khoan", "su-kien", "moi-khach"],
    },
    HelpGroup {
        title: "Làm việc nhóm",
        slugs: &["tim-nguoi", "chia-se", "lich-hen", "phong"],
    },
    HelpGroup {
        title: "Riêng cho Việt Nam",
        slugs: &["lich-am"],
    },
    HelpGroup {
        title: "Khác",
        slugs: &["nhap-xuat", "phim-tat", "hoi-dap", "co-gi-moi"],
    },
];

pub const HELP_ARTICLES: &[HelpArticle] = &[
    HelpArticle {
        slug: "bat-dau",
        title: "Bắt đầu",
        body: include_str!("../../assets/help/bat-dau.md"),
    },
    HelpArticle {
        slug: "tai-khoan",
        title: "Tài khoản và lịch ngoài",
        body: include_str!("../../assets/help/tai-khoan.md"),
    },
    HelpArticle {
        slug: "su-kien",
        title: "Tạo và sửa sự kiện",
        body: include_str!("../../assets/help/su-kien.md"),
    },
    HelpArticle {
        slug: "moi-khach",
        title: "Mời khách và trả lời",
        body: include_str!("../../assets/help/moi-khach.md"),
    },
    HelpArticle {
        slug: "tim-nguoi",
        title: "Tìm người",
        body: include_str!("../../assets/help/tim-nguoi.md"),
    },
    HelpArticle {
        slug: "chia-se",
        title: "Chia sẻ lịch",
        body: include_str!("../../assets/help/chia-se.md"),
    },
    HelpArticle {
        slug: "lich-hen",
        title: "Lịch hẹn",
        body: include_str!("../../assets/help/lich-hen.md"),
    },
    HelpArticle {
        slug: "phong",
        title: "Phòng và thiết bị",
        body: include_str!("../../assets/help/phong.md"),
    },
    HelpArticle {
        slug: "lich-am",
        title: "Lịch âm và ngày lễ",
        body: include_str!("../../assets/help/lich-am.md"),
    },
    HelpArticle {
        slug: "nhap-xuat",
        title: "Nhập, xuất .ics",
        body: include_str!("../../assets/help/nhap-xuat.md"),
    },
    HelpArticle {
        slug: "phim-tat",
        title: "Phím tắt",
        body: include_str!("../../assets/help/phim-tat.md"),
    },
    HelpArticle {
        slug: "hoi-dap",
        title: "Câu hỏi thường gặp",
        body: include_str!("../../assets/help/hoi-dap.md"),
    },
    HelpArticle {
        slug: "co-gi-moi",
        title: "Có gì mới",
        body: include_str!("../../assets/help/co-gi-moi.md"),
    },
];

pub fn find_article(slug: &str) -> &'static HelpArticle {
    HELP_ARTICLES
        .iter()
        .find(|a| a.slug == slug)
        .unwrap_or(&HELP_ARTICLES[0])
}

#[derive(Debug, Clone)]
pub struct ManualState {
    pub open: bool,
    pub slug: String,
    pub query: String,
}

impl Default for ManualState {
    fn default() -> Self {
        Self {
            open: false,
            slug: "bat-dau".to_string(),
            query: String::new(),
        }
    }
}

pub fn show_manual_window(ctx: &egui::Context, tokens: &ThemeTokens, state: &mut ManualState) {
    if !state.open {
        return;
    }

    let mut close_requested = false;
    egui::Window::new("Hướng dẫn sử dụng VietCalendar")
        .collapsible(false)
        .resizable(true)
        .default_size(vec2(780.0, 560.0))
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(vs_dialog_frame(tokens))
        .show(ctx, |ui| {
            // Top bar: search + close
            ui.horizontal(|ui| {
                let search_lbl = ui.label(RichText::new("Tìm:").size(13.0).color(tokens.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut state.query)
                        .hint_text("Tìm trong hướng dẫn...")
                        .desired_width(300.0),
                )
                .labelled_by(search_lbl.id);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(
                        ui,
                        32.0,
                        Icon::Close,
                        tokens.muted,
                        tokens.field,
                        "Đóng hướng dẫn",
                    )
                    .clicked()
                    {
                        close_requested = true;
                    }
                });
            });
            ui.add_space(10.0);

            let q = state.query.trim().to_lowercase();
            let mut next_slug: Option<String> = None;

            ui.horizontal_top(|ui| {
                // Left TOC
                Frame::new()
                    .fill(tokens.field)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(210.0);
                        ui.set_height(460.0);
                        ScrollArea::vertical()
                            .id_salt("manual_toc_scroll")
                            .show(ui, |ui| {
                                for group in HELP_GROUPS {
                                    let matching: Vec<&HelpArticle> = group
                                        .slugs
                                        .iter()
                                        .map(|s| find_article(s))
                                        .filter(|a| {
                                            q.is_empty()
                                                || a.title.to_lowercase().contains(&q)
                                                || a.body.to_lowercase().contains(&q)
                                        })
                                        .collect();
                                    if matching.is_empty() {
                                        continue;
                                    }
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(group.title)
                                            .size(11.5)
                                            .strong()
                                            .color(tokens.muted),
                                    );
                                    ui.add_space(2.0);
                                    for art in matching {
                                        let active = art.slug == state.slug;
                                        let btn =
                                            egui::Button::new(
                                                RichText::new(art.title).size(13.0).color(
                                                    if active { tokens.accent } else { tokens.ink },
                                                ),
                                            )
                                            .fill(if active {
                                                tokens.accent_soft
                                            } else {
                                                Color32::TRANSPARENT
                                            })
                                            .stroke(Stroke::NONE)
                                            .min_size(vec2(190.0, 26.0));
                                        if ui.add(btn).clicked() {
                                            next_slug = Some(art.slug.to_string());
                                        }
                                    }
                                }
                            });
                    });

                ui.add_space(12.0);

                // Right article body
                ui.vertical(|ui| {
                    ui.set_width(510.0);
                    ui.set_height(460.0);
                    ScrollArea::vertical()
                        .id_salt("manual_article_scroll")
                        .show(ui, |ui| {
                            let art = find_article(&state.slug);
                            if let Some(target) = render_markdown(ui, tokens, art.body) {
                                next_slug = Some(target);
                            }
                        });
                });
            });

            if let Some(s) = next_slug {
                state.slug = s;
            }
        });

    if close_requested || ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.open = false;
    }
}

fn render_markdown(ui: &mut egui::Ui, tokens: &ThemeTokens, md: &str) -> Option<String> {
    let mut clicked_slug = None;
    let lines: Vec<&str> = md.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i].trim_end();
        if line.is_empty() {
            ui.add_space(6.0);
            i += 1;
            continue;
        }

        // Markdown table
        if line.starts_with('|') {
            let mut rows: Vec<Vec<String>> = Vec::new();
            while i < lines.len() && lines[i].trim_start().starts_with('|') {
                let raw = lines[i].trim();
                let is_sep = raw
                    .trim_matches('|')
                    .split('|')
                    .all(|cell| cell.trim().chars().all(|c| c == '-' || c == ':'));
                if !is_sep {
                    let cells = raw
                        .trim_matches('|')
                        .split('|')
                        .map(|c| strip_inline_md(c.trim()))
                        .collect();
                    rows.push(cells);
                }
                i += 1;
            }
            if !rows.is_empty() {
                Frame::new()
                    .fill(tokens.field)
                    .stroke(Stroke::new(1.0, tokens.line))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        egui::Grid::new(ui.scope_id().with(("md_table", i)))
                            .striped(true)
                            .spacing(vec2(12.0, 6.0))
                            .show(ui, |ui| {
                                for (r_idx, row) in rows.iter().enumerate() {
                                    for cell in row {
                                        let rt = RichText::new(cell).size(12.5).color(tokens.ink);
                                        ui.label(if r_idx == 0 { rt.strong() } else { rt });
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                ui.add_space(6.0);
            }
            continue;
        }

        if let Some(h1) = line.strip_prefix("# ") {
            ui.label(RichText::new(h1).size(20.0).strong().color(tokens.ink));
            ui.add_space(6.0);
        } else if let Some(h2) = line.strip_prefix("## ") {
            ui.add_space(4.0);
            ui.label(RichText::new(h2).size(16.0).strong().color(tokens.ink));
            ui.add_space(4.0);
        } else if let Some(h3) = line.strip_prefix("### ") {
            ui.label(RichText::new(h3).size(14.5).strong().color(tokens.ink));
            ui.add_space(2.0);
        } else if let Some(quote) = line.strip_prefix("> ") {
            Frame::new()
                .fill(tokens.accent_soft)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(strip_inline_md(quote))
                            .size(13.0)
                            .color(tokens.accent),
                    );
                });
            ui.add_space(4.0);
        } else if let Some((link_label, slug)) = parse_next_help_link(line) {
            ui.add_space(6.0);
            if ui
                .button(
                    RichText::new(format!("{link_label} ->"))
                        .size(13.5)
                        .color(tokens.accent),
                )
                .clicked()
            {
                clicked_slug = Some(slug);
            }
        } else if let Some(bullet) = line.strip_prefix("- ") {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("•").size(13.5).color(tokens.accent));
                ui.label(
                    RichText::new(strip_inline_md(bullet))
                        .size(13.5)
                        .color(tokens.ink),
                );
            });
        } else {
            ui.label(
                RichText::new(strip_inline_md(line))
                    .size(13.5)
                    .color(tokens.ink),
            );
        }
        i += 1;
    }

    clicked_slug
}

fn strip_inline_md(s: &str) -> String {
    s.replace("**", "").replace('`', "")
}

fn parse_next_help_link(line: &str) -> Option<(String, String)> {
    let start = line.find('[')?;
    let mid = line[start..].find("](/help/")? + start;
    let end = line[mid..].find(')')? + mid;
    let label = line[start + 1..mid].to_string();
    let slug = line[mid + 8..end].to_string();
    Some((label, slug))
}

pub fn show_shortcuts_dialog(ctx: &egui::Context, tokens: &ThemeTokens, open: &mut bool) {
    if !*open {
        return;
    }
    let mut close = false;
    egui::Window::new("Phím tắt")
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
            let rows: &[(&str, &str)] = &[
                ("Tạo sự kiện nhanh", "C"),
                ("Về hôm nay", "T"),
                ("Khoảng trước", "K / P / <-"),
                ("Khoảng sau", "J / N / ->"),
                ("Xem ngày", "D / 1"),
                ("Xem tuần", "W / 2"),
                ("Xem tháng", "M / 3"),
                ("Xem năm", "Y / 4"),
                ("Lịch biểu", "A / 5"),
                ("Bật/tắt lịch âm", "L"),
                ("Tìm kiếm", "/"),
                ("Hoàn tác", "Ctrl+Z / Cmd+Z"),
                ("Bảng phím tắt", "?"),
                ("Đóng cửa sổ / hộp thoại", "Esc"),
            ];
            egui::Grid::new("shortcuts_grid")
                .num_columns(2)
                .spacing(vec2(24.0, 8.0))
                .show(ui, |ui| {
                    for (desc, key) in rows {
                        ui.label(RichText::new(*desc).size(13.5).color(tokens.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            Frame::new()
                                .fill(tokens.field)
                                .stroke(Stroke::new(1.0, tokens.line))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(Margin::symmetric(8, 2))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(*key).size(12.0).color(tokens.ink));
                                });
                        });
                        ui.end_row();
                    }
                });
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Đóng").size(13.5).color(tokens.accent_ink),
                            )
                            .fill(tokens.accent)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(18))
                            .min_size(vec2(72.0, 32.0)),
                        )
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
        });

    if close || ctx.input(|i| i.key_pressed(Key::Escape)) {
        *open = false;
    }
}

#[derive(Debug, Clone, Default)]
pub struct TourState {
    pub open: bool,
    pub step: usize,
}

pub struct TourAnchors {
    pub create_btn: Rect,
    pub people_box: Rect,
    pub view_btn: Rect,
    pub grid_center: Pos2,
}

impl Default for TourAnchors {
    fn default() -> Self {
        Self {
            create_btn: Rect::NOTHING,
            people_box: Rect::NOTHING,
            view_btn: Rect::NOTHING,
            grid_center: pos2(520.0, 260.0),
        }
    }
}

pub fn show_tour_overlay(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    state: &mut TourState,
    anchors: &TourAnchors,
) -> bool {
    if !state.open {
        return false;
    }
    let steps = [
        (
            "Tạo sự kiện",
            "Bấm “Tạo sự kiện” hoặc phím C để thêm sự kiện, giờ tập trung, vắng mặt hoặc lịch hẹn.",
        ),
        (
            "Bấm hoặc kéo trên lưới",
            "Bấm vào một ô giờ hoặc kéo để chọn khoảng thời gian, gõ tiêu đề và nhấn Enter.",
        ),
        (
            "Xem lịch đồng nghiệp",
            "Gõ tên vào “Tìm người”. Lịch của họ hiện chồng lên lịch của bạn, mỗi người một màu.",
        ),
        (
            "Chế độ xem và trợ giúp",
            "Đổi Ngày, Tuần, Tháng ở đây. Bấm “?” khi cần hướng dẫn.",
        ),
    ];
    let step = state.step.min(steps.len() - 1);
    let (title, body) = steps[step];
    let last = step + 1 == steps.len();

    let screen = ctx.content_rect();
    let card_w = 300.0;
    let card_h = 150.0;
    let raw_pos = match step {
        0 if anchors.create_btn != Rect::NOTHING => {
            pos2(anchors.create_btn.right() + 12.0, anchors.create_btn.top())
        }
        1 => pos2(
            anchors.grid_center.x - card_w * 0.5,
            anchors.grid_center.y - 60.0,
        ),
        2 if anchors.people_box != Rect::NOTHING => {
            pos2(anchors.people_box.right() + 12.0, anchors.people_box.top())
        }
        3 if anchors.view_btn != Rect::NOTHING => pos2(
            anchors.view_btn.right() - card_w,
            anchors.view_btn.bottom() + 10.0,
        ),
        _ => pos2(
            screen.center().x - card_w * 0.5,
            screen.center().y - card_h * 0.5,
        ),
    };
    let min_x = screen.left() + 8.0;
    let max_x = (screen.right() - card_w - 8.0).max(min_x);
    let min_y = screen.top() + 8.0;
    let max_y = (screen.bottom() - card_h - 8.0).max(min_y);
    let pos = pos2(
        if raw_pos.x.is_finite() {
            raw_pos.x.clamp(min_x, max_x)
        } else {
            min_x
        },
        if raw_pos.y.is_finite() {
            raw_pos.y.clamp(min_y, max_y)
        } else {
            min_y
        },
    );

    let mut finished = false;
    egui::Area::new(egui::Id::NULL.with("first_run_tour_card"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            Frame::new()
                .fill(tokens.primary_strong)
                .corner_radius(ds::RADIUS_LG)
                .shadow(tokens.menu_shadow())
                .inner_margin(Margin::same(ds::PAD_COMPACT as i8))
                .show(ui, |ui| {
                    ui.set_width(card_w - 32.0);
                    ui.label(
                        RichText::new(title)
                            .font(font_bold(16.0))
                            .color(tokens.on_primary),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new(body).size(13.5).color(tokens.on_primary));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} / {}", step + 1, steps.len()))
                                .size(12.5)
                                .color(tokens.on_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let next_label = if last { "Xong" } else { "Tiếp" };
                            let next_btn = egui::Button::new(
                                RichText::new(next_label)
                                    .font(font_bold(13.0))
                                    .color(tokens.link_color()),
                            )
                            .fill(tokens.card)
                            .stroke(Stroke::NONE)
                            .corner_radius(ds::RADIUS_SM)
                            .min_size(vec2(72.0, 34.0));
                            if ui.add(next_btn).clicked() {
                                if last {
                                    state.open = false;
                                    finished = true;
                                } else {
                                    state.step += 1;
                                }
                            }
                            if !last {
                                ui.add_space(6.0);
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Bỏ qua")
                                                .size(12.5)
                                                .color(tokens.accent_ink),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE),
                                    )
                                    .clicked()
                                {
                                    state.open = false;
                                    finished = true;
                                }
                            }
                        });
                    });
                });
        });

    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.open = false;
        finished = true;
    }

    finished
}

fn tour_prefs_path() -> Option<PathBuf> {
    let base = std::env::var_os("FECO_APP_DATA_DIR")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("vietcalendar").join("desktop-prefs.txt"))
}

pub fn load_tour_seen() -> bool {
    let Some(path) = tour_prefs_path() else {
        return false;
    };
    std::fs::read_to_string(path)
        .map(|s| s.lines().any(|l| l.trim() == "tour_seen=1"))
        .unwrap_or(false)
}

pub fn save_tour_seen() {
    let Some(path) = tour_prefs_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, "tour_seen=1\n");
}
