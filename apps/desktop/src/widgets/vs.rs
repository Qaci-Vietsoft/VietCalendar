//! Reusable VietSoft Design System components (`api/components/*.md`) for egui:
//! Button, Chip, Badge, Message, Card/Dialog frames, and TextField helpers.

use egui::{Color32, Frame, Margin, Response, RichText, Stroke, Ui, vec2};

use crate::fonts::{font_bold, font_medium};
use crate::theme::{ThemeTokens, ds};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VsButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Danger,
    DangerOutline,
}

/// VietSoft Button (`r-sm` 8px radius, Be Vietnam Pro 700 label).
/// Standard height is `ds::CONTROL_HEIGHT` (48px); use `compact = true` (36px) in dense toolbars.
pub fn vs_button(
    ui: &mut Ui,
    tokens: &ThemeTokens,
    label: &str,
    variant: VsButtonVariant,
    min_width: f32,
    compact: bool,
) -> Response {
    let height = if compact { 36.0 } else { ds::CONTROL_HEIGHT };
    let font_size = if compact {
        ds::TEXT_SMALL
    } else {
        ds::TEXT_LABEL
    };
    let (fill, fg, stroke) = match variant {
        VsButtonVariant::Primary => (tokens.primary_strong, tokens.on_primary, Stroke::NONE),
        VsButtonVariant::Secondary => (
            tokens.muted_bg,
            tokens.heading,
            Stroke::new(1.0, tokens.border),
        ),
        VsButtonVariant::Ghost => (Color32::TRANSPARENT, tokens.fg, Stroke::NONE),
        VsButtonVariant::Danger => (tokens.danger, Color32::WHITE, Stroke::NONE),
        VsButtonVariant::DangerOutline => (
            tokens.card,
            tokens.danger_fg,
            Stroke::new(1.0, tokens.danger),
        ),
    };

    let btn = egui::Button::new(RichText::new(label).font(font_bold(font_size)).color(fg))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(ds::RADIUS_SM)
        .min_size(vec2(min_width, height));

    let resp = ui
        .scope(|ui| {
            ui.style_mut().spacing.button_padding = vec2(16.0, 8.0);
            if min_width > 0.0 && ui.layout().is_vertical() {
                ui.allocate_ui_with_layout(
                    vec2(min_width, height),
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| ui.add(btn),
                )
                .inner
            } else {
                ui.add(btn)
            }
        })
        .inner;
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(2.0),
            ds::RADIUS_SM,
            Stroke::new(2.5, tokens.ring),
            egui::StrokeKind::Outside,
        );
    }
    resp
}

/// VietSoft Chip (`r-pill`, height 40px or compact 32px, border `vs-border`, selected `vs-primary-strong`).
pub fn vs_chip(
    ui: &mut Ui,
    tokens: &ThemeTokens,
    label: &str,
    selected: bool,
    compact: bool,
) -> Response {
    let height = if compact { 32.0 } else { ds::CHIP_HEIGHT };
    let (fill, fg, stroke) = if selected {
        (tokens.primary_strong, tokens.on_primary, Stroke::NONE)
    } else {
        (tokens.card, tokens.fg, Stroke::new(1.0, tokens.border))
    };

    let btn = egui::Button::new(
        RichText::new(label)
            .font(if selected {
                font_bold(ds::TEXT_SMALL)
            } else {
                font_medium(ds::TEXT_SMALL)
            })
            .color(fg),
    )
    .fill(fill)
    .stroke(stroke)
    .corner_radius(ds::RADIUS_PILL)
    .min_size(vec2(0.0, height));

    ui.add(btn)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VsTone {
    Ok,
    Warn,
    Error,
    Info,
    Neutral,
}

impl VsTone {
    pub fn colors(self, tokens: &ThemeTokens) -> (Color32, Color32, Color32) {
        match self {
            Self::Ok => (tokens.ok_bg, tokens.ok_fg, tokens.ok_fg),
            Self::Warn => (tokens.wait_bg, tokens.wait_fg, tokens.warn_line),
            Self::Error => (tokens.bad_bg, tokens.bad_fg, tokens.danger),
            Self::Info => (tokens.info_bg, tokens.info_fg, tokens.primary_strong),
            Self::Neutral => (tokens.muted_bg, tokens.fg, tokens.border),
        }
    }
}

/// VietSoft Badge (`r-pill`, 12.5px bold, leading dot for ok/warn/error so status isn't color-only).
pub fn vs_badge(ui: &mut Ui, tokens: &ThemeTokens, label: &str, tone: VsTone) {
    let (bg, fg, _) = tone.colors(tokens);
    let show_dot = matches!(tone, VsTone::Ok | VsTone::Warn | VsTone::Error);
    Frame::new()
        .fill(bg)
        .corner_radius(ds::RADIUS_PILL)
        .inner_margin(Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if show_dot {
                    let (dot_rect, _) =
                        ui.allocate_exact_size(vec2(6.0, 14.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 3.0, fg);
                }
                ui.label(
                    RichText::new(label)
                        .font(font_bold(ds::TEXT_BADGE))
                        .color(fg),
                );
            });
        });
}

/// VietSoft Message banner (6px left accent border, status bg & fg, `r-sm` 8px radius).
pub fn vs_message(
    ui: &mut Ui,
    tokens: &ThemeTokens,
    tone: VsTone,
    text: &str,
    extra: impl FnOnce(&mut Ui),
) {
    let (bg, fg, bar) = tone.colors(tokens);
    let resp = Frame::new()
        .fill(bg)
        .corner_radius(ds::RADIUS_SM)
        .inner_margin(Margin {
            left: 14,
            right: 12,
            top: 5,
            bottom: 5,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                // Wrap inside the available width so long messages never widen the parent card.
                ui.add(
                    egui::Label::new(
                        RichText::new(text)
                            .font(font_medium(ds::TEXT_SMALL))
                            .color(fg),
                    )
                    .wrap(),
                );
                extra(ui);
            });
        });
    let r = resp.response.rect;
    let bar_rect = egui::Rect::from_min_max(r.left_top(), egui::pos2(r.left() + 6.0, r.bottom()));
    ui.painter().rect_filled(
        bar_rect,
        egui::CornerRadius {
            nw: ds::R_SM,
            sw: ds::R_SM,
            ne: 0,
            se: 0,
        },
        bar,
    );
}

/// Standard VietSoft Card / Dialog frame (`vs-card`, 1px `vs-border`, `r-lg` 20px, `pad-compact` 20px).
pub fn vs_dialog_frame(tokens: &ThemeTokens) -> Frame {
    Frame::new()
        .fill(tokens.card)
        .stroke(Stroke::new(1.0, tokens.border))
        .corner_radius(ds::RADIUS_LG)
        .shadow(tokens.menu_shadow())
        .inner_margin(Margin::same(ds::PAD_COMPACT as i8))
}

/// Dropdown / Popover frame (`vs-card`, 1px `vs-border`, `r` 12px, `--menu-shadow`).
pub fn vs_menu_frame(tokens: &ThemeTokens) -> Frame {
    Frame::new()
        .fill(tokens.card)
        .stroke(Stroke::new(1.0, tokens.border))
        .corner_radius(ds::RADIUS)
        .shadow(tokens.menu_shadow())
        .inner_margin(Margin::symmetric(8, 8))
}
