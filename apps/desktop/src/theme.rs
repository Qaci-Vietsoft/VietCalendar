use egui::{Color32, FontId, Shadow, Stroke, Style, TextStyle, Visuals};

use crate::fonts::{font_bold, font_medium, font_regular};

/// VietSoft spacing, radius, layout, and motion tokens (`api/tokens.md`).
pub mod ds {
    use egui::CornerRadius;

    // Spacing
    pub const PAD: f32 = 32.0;
    pub const GAP: f32 = 16.0;
    pub const PAD_COMPACT: f32 = 20.0;
    pub const GAP_COMPACT: f32 = 10.0;

    // Radius (egui CornerRadius uses u8; 255 renders full pill)
    pub const R_SM: u8 = 8;
    pub const R: u8 = 12;
    pub const R_LG: u8 = 20;
    pub const R_XL: u8 = 28;
    pub const R_PILL: u8 = 255;

    pub const RADIUS_SM: CornerRadius = CornerRadius::same(R_SM);
    pub const RADIUS: CornerRadius = CornerRadius::same(R);
    pub const RADIUS_LG: CornerRadius = CornerRadius::same(R_LG);
    pub const RADIUS_XL: CornerRadius = CornerRadius::same(R_XL);
    pub const RADIUS_PILL: CornerRadius = CornerRadius::same(R_PILL);

    // Layout (64px desktop topbar fits 44px tap targets + 36px logo while preserving grid height)
    pub const TOPBAR_HEIGHT: f32 = 64.0;
    pub const SIDEBAR_WIDTH: f32 = 260.0;
    pub const TAP_TARGET: f32 = 44.0;
    pub const CONTROL_HEIGHT: f32 = 48.0;
    pub const CHIP_HEIGHT: f32 = 40.0;

    // Motion durations (seconds)
    pub const DUR_FAST: f32 = 0.15; // 150ms
    pub const DUR: f32 = 0.22; // 220ms
    pub const DUR_SLOW: f32 = 0.40; // 400ms

    // Typography sizes from VietSoft tokens.md
    pub const TEXT_H2: f32 = 21.6;
    pub const TEXT_H3: f32 = 18.4;
    pub const TEXT_BODY: f32 = 16.0;
    pub const TEXT_BODY_UI: f32 = 15.2;
    pub const TEXT_LABEL: f32 = 15.2;
    pub const TEXT_SMALL: f32 = 14.0;
    pub const TEXT_BADGE: f32 = 12.5;
    pub const TEXT_CODE: f32 = 14.4;
    pub const TEXT_TAG: f32 = 11.2;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Sáng",
            Self::Dark => "Tối",
        }
    }
}

/// Check whether reduced motion is requested via `VIETCALENDAR_REDUCE_MOTION`.
/// Note: `egui` 0.37 does not expose OS `prefers-reduced-motion` natively, so this
/// environment flag (and `anim_duration`) allows disabling all animations cleanly.
pub fn prefers_reduced_motion(_ctx: &egui::Context) -> bool {
    std::env::var("VIETCALENDAR_REDUCE_MOTION")
        .map(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes"))
        .unwrap_or(false)
}

/// Returns animation duration in seconds, or `0.0` when reduced motion is enabled.
pub fn anim_duration(ctx: &egui::Context, seconds: f32) -> f32 {
    if prefers_reduced_motion(ctx) {
        0.0
    } else {
        seconds
    }
}

/// VietSoft design system color tokens (Light & Dark) plus user calendar palette.
#[derive(Debug, Clone, Copy)]
pub struct ThemeTokens {
    pub mode: ThemeMode,

    // VietSoft core surfaces & text
    pub bg: Color32,       // --vs-bg
    pub card: Color32,     // --vs-card
    pub heading: Color32,  // --vs-heading
    pub fg: Color32,       // --vs-fg
    pub muted_bg: Color32, // --vs-muted
    pub muted_fg: Color32, // --vs-muted-fg
    pub border: Color32,   // --vs-border

    // VietSoft brand & interactive
    pub primary_strong: Color32, // --vs-primary-strong
    pub primary: Color32,        // --vs-primary
    pub secondary: Color32,      // --vs-secondary
    pub on_primary: Color32,     // --vs-on-primary
    pub cta: Color32,            // --vs-cta
    pub cta_hover: Color32,      // --vs-cta-hover
    pub on_cta: Color32,         // --vs-on-cta
    pub ring: Color32,           // --vs-ring

    // VietSoft status pairs (all >= 6:1)
    pub danger: Color32,    // --vs-danger
    pub danger_fg: Color32, // --vs-danger-fg
    pub ok_bg: Color32,     // --vs-ok-bg
    pub ok_fg: Color32,     // --vs-ok-fg
    pub wait_bg: Color32,   // --vs-wait-bg
    pub wait_fg: Color32,   // --vs-wait-fg
    pub bad_bg: Color32,    // --vs-bad-bg
    pub bad_fg: Color32,    // --vs-bad-fg
    pub info_bg: Color32,   // --vs-info-bg
    pub info_fg: Color32,   // --vs-info-fg
    pub warn_line: Color32, // --warn-line

    // Legacy semantic aliases mapped onto VietSoft tokens
    pub surface: Color32,
    pub surface_elevated: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub line: Color32,
    pub field: Color32,
    pub accent: Color32,
    pub accent_ink: Color32,
    pub accent_soft: Color32,
    pub now: Color32,

    // User calendar palette (preserved unchanged per project policy)
    pub cal_jade: Color32,
    pub cal_indigo: Color32,
    pub cal_terracotta: Color32,
    pub cal_plum: Color32,
    pub cal_ocean: Color32,
    pub cal_olive: Color32,
}

impl ThemeTokens {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        }
    }

    pub const fn light() -> Self {
        let bg = Color32::from_rgb(0xf5, 0xf5, 0xf7);
        let card = Color32::from_rgb(0xff, 0xff, 0xff);
        let heading = Color32::from_rgb(0x1d, 0x1d, 0x1f);
        let fg = Color32::from_rgb(0x3a, 0x3a, 0x3c);
        let muted_bg = Color32::from_rgb(0xef, 0xef, 0xf2);
        let muted_fg = Color32::from_rgb(0x62, 0x62, 0x67);
        let border = Color32::from_rgb(0xe0, 0xe0, 0xe5);
        let primary_strong = Color32::from_rgb(0x43, 0x38, 0xca);
        let primary = Color32::from_rgb(0x5b, 0x5b, 0xd6);
        let secondary = Color32::from_rgb(0x63, 0x66, 0xf1);
        let on_primary = Color32::from_rgb(0xff, 0xff, 0xff);
        let cta = primary_strong;
        let cta_hover = Color32::from_rgb(0x37, 0x30, 0xa3);
        let ring = primary_strong;
        let danger = Color32::from_rgb(0xdc, 0x26, 0x26);
        let danger_fg = Color32::from_rgb(0xb9, 0x1c, 0x1c);
        let ok_bg = Color32::from_rgb(0xe8, 0xf5, 0xec);
        let ok_fg = Color32::from_rgb(0x16, 0x65, 0x34);
        let wait_bg = Color32::from_rgb(0xfd, 0xf3, 0xdc);
        let wait_fg = Color32::from_rgb(0x8a, 0x4b, 0x08);
        let bad_bg = Color32::from_rgb(0xfd, 0xec, 0xec);
        let bad_fg = Color32::from_rgb(0x99, 0x1b, 0x1b);
        let info_bg = Color32::from_rgb(0xec, 0xec, 0xfb);
        let info_fg = Color32::from_rgb(0x37, 0x30, 0xa3);
        let warn_line = Color32::from_rgb(0xf5, 0x9e, 0x0b);

        Self {
            mode: ThemeMode::Light,
            bg,
            card,
            heading,
            fg,
            muted_bg,
            muted_fg,
            border,
            primary_strong,
            primary,
            secondary,
            on_primary,
            cta,
            cta_hover,
            on_cta: on_primary,
            ring,
            danger,
            danger_fg,
            ok_bg,
            ok_fg,
            wait_bg,
            wait_fg,
            bad_bg,
            bad_fg,
            info_bg,
            info_fg,
            warn_line,
            // Mapped aliases
            surface: card,
            surface_elevated: card,
            ink: heading,
            muted: muted_fg,
            faint: muted_fg,
            line: border,
            field: muted_bg,
            accent: primary_strong,
            accent_ink: on_primary,
            accent_soft: info_bg,
            now: danger,
            // User calendar palette (unchanged)
            cal_jade: Color32::from_rgb(0x0f, 0x6e, 0x5c),
            cal_indigo: Color32::from_rgb(0x4b, 0x55, 0xb8),
            cal_terracotta: Color32::from_rgb(0xa8, 0x50, 0x1f),
            cal_plum: Color32::from_rgb(0x8e, 0x3f, 0x8c),
            cal_ocean: Color32::from_rgb(0x1d, 0x6a, 0x96),
            cal_olive: Color32::from_rgb(0x5d, 0x6b, 0x1c),
        }
    }

    pub const fn dark() -> Self {
        let bg = Color32::from_rgb(0x00, 0x00, 0x00);
        let card = Color32::from_rgb(0x1c, 0x1c, 0x1e);
        let heading = Color32::from_rgb(0xf5, 0xf5, 0xf7);
        let fg = Color32::from_rgb(0xd1, 0xd1, 0xd6);
        let muted_bg = Color32::from_rgb(0x2c, 0x2c, 0x2e);
        let muted_fg = Color32::from_rgb(0xa1, 0xa1, 0xa6);
        let border = Color32::from_rgb(0x38, 0x38, 0x3a);
        let primary_strong = Color32::from_rgb(0x5e, 0x5c, 0xe6);
        let primary = Color32::from_rgb(0x8e, 0x8c, 0xf5);
        let secondary = Color32::from_rgb(0xa5, 0xa4, 0xf7);
        let on_primary = Color32::from_rgb(0xff, 0xff, 0xff);
        let cta = primary_strong;
        let cta_hover = Color32::from_rgb(0x4b, 0x49, 0xd1);
        let ring = secondary;
        let danger = Color32::from_rgb(0xdc, 0x26, 0x26);
        let danger_fg = Color32::from_rgb(0xfc, 0xa5, 0xa5);
        let ok_bg = Color32::from_rgb(0x16, 0x3a, 0x24);
        let ok_fg = Color32::from_rgb(0xbb, 0xf7, 0xd0);
        let wait_bg = Color32::from_rgb(0x3d, 0x2a, 0x06);
        let wait_fg = Color32::from_rgb(0xfd, 0xe6, 0x8a);
        let bad_bg = Color32::from_rgb(0x3f, 0x10, 0x10);
        let bad_fg = Color32::from_rgb(0xfe, 0xca, 0xca);
        let info_bg = Color32::from_rgb(0x25, 0x24, 0x4a);
        let info_fg = Color32::from_rgb(0xd6, 0xd5, 0xfb);
        let warn_line = Color32::from_rgb(0xf5, 0x9e, 0x0b);

        Self {
            mode: ThemeMode::Dark,
            bg,
            card,
            heading,
            fg,
            muted_bg,
            muted_fg,
            border,
            primary_strong,
            primary,
            secondary,
            on_primary,
            cta,
            cta_hover,
            on_cta: on_primary,
            ring,
            danger,
            danger_fg,
            ok_bg,
            ok_fg,
            wait_bg,
            wait_fg,
            bad_bg,
            bad_fg,
            info_bg,
            info_fg,
            warn_line,
            // Mapped aliases
            surface: card,
            surface_elevated: card,
            ink: heading,
            muted: muted_fg,
            faint: muted_fg,
            line: border,
            field: muted_bg,
            accent: primary_strong,
            accent_ink: on_primary,
            accent_soft: info_bg,
            now: danger,
            // User calendar palette (unchanged)
            cal_jade: Color32::from_rgb(0x27, 0x7c, 0x68),
            cal_indigo: Color32::from_rgb(0x60, 0x69, 0xc4),
            cal_terracotta: Color32::from_rgb(0xa9, 0x5a, 0x2c),
            cal_plum: Color32::from_rgb(0x9f, 0x55, 0x9d),
            cal_ocean: Color32::from_rgb(0x2e, 0x72, 0x99),
            cal_olive: Color32::from_rgb(0x6e, 0x7d, 0x2a),
        }
    }

    /// Link / accent text color on `vs-card` / `vs-bg`.
    /// Per VietSoft README: `vs-primary-strong` is only 3.36:1 on dark `vs-card`,
    /// so dark mode uses `vs-secondary` (#a5a4f7) for links and accent text.
    pub const fn link_color(&self) -> Color32 {
        match self.mode {
            ThemeMode::Light => self.primary_strong,
            ThemeMode::Dark => self.secondary,
        }
    }

    /// Active navigation text color (`vs-primary-strong` in light, `vs-heading` in dark).
    pub const fn active_nav_fg(&self) -> Color32 {
        match self.mode {
            ThemeMode::Light => self.primary_strong,
            ThemeMode::Dark => self.heading,
        }
    }

    /// Active navigation indicator bar color (`vs-primary-strong` in light, `vs-secondary` in dark).
    pub const fn active_nav_indicator(&self) -> Color32 {
        match self.mode {
            ThemeMode::Light => self.primary_strong,
            ThemeMode::Dark => self.secondary,
        }
    }

    /// Menu shadow matching `--menu-shadow` (light only; dark mode uses no drop shadows).
    pub const fn menu_shadow(&self) -> Shadow {
        match self.mode {
            ThemeMode::Light => Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_rgba_premultiplied(14, 12, 41, 28),
            },
            ThemeMode::Dark => Shadow::NONE,
        }
    }

    pub fn resolve_calendar_color(&self, hex: &str) -> Color32 {
        match hex.to_ascii_lowercase().as_str() {
            "#0f6e5c" | "#277c68" => self.cal_jade,
            "#4b55b8" | "#6069c4" => self.cal_indigo,
            "#a8501f" | "#a95a2c" => self.cal_terracotta,
            "#8e3f8c" | "#9f559d" => self.cal_plum,
            "#1d6a96" | "#2e7299" => self.cal_ocean,
            "#5d6b1c" | "#6e7d2a" => self.cal_olive,
            _ => parse_hex_color(hex).unwrap_or(self.cal_jade),
        }
    }
}

pub fn parse_hex_color(hex: &str) -> Option<Color32> {
    let h = hex.strip_prefix('#').unwrap_or(hex);
    if h.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

fn srgb_channel(c: u8) -> f32 {
    let v = c as f32 / 255.0;
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance(c: Color32) -> f32 {
    0.2126 * srgb_channel(c.r()) + 0.7152 * srgb_channel(c.g()) + 0.0722 * srgb_channel(c.b())
}

pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Returns white if contrast >= 4.5:1, otherwise VietSoft dark heading ink (`#1d1d1f`).
pub fn chip_text_color(bg: Color32) -> Color32 {
    if contrast_ratio(bg, Color32::WHITE) >= 4.5 {
        Color32::WHITE
    } else {
        Color32::from_rgb(0x1d, 0x1d, 0x1f)
    }
}

/// Apply VietSoft design tokens to `egui::Context`.
pub fn apply_theme(ctx: &egui::Context, tokens: &ThemeTokens) {
    let mut visuals = match tokens.mode {
        ThemeMode::Light => Visuals::light(),
        ThemeMode::Dark => Visuals::dark(),
    };

    visuals.panel_fill = tokens.bg;
    visuals.window_fill = tokens.card;
    visuals.extreme_bg_color = tokens.bg;
    visuals.faint_bg_color = tokens.muted_bg;
    visuals.override_text_color = Some(tokens.fg);
    visuals.hyperlink_color = tokens.link_color();
    visuals.error_fg_color = tokens.danger_fg;
    visuals.warn_fg_color = tokens.wait_fg;

    visuals.selection.bg_fill = tokens.info_bg;
    visuals.selection.stroke = Stroke::new(2.0, tokens.ring);

    visuals.widgets.noninteractive.bg_fill = tokens.card;
    visuals.widgets.noninteractive.weak_bg_fill = tokens.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, tokens.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, tokens.fg);
    visuals.widgets.noninteractive.corner_radius = ds::RADIUS_SM;

    visuals.widgets.inactive.bg_fill = tokens.bg;
    visuals.widgets.inactive.weak_bg_fill = tokens.muted_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, tokens.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, tokens.heading);
    visuals.widgets.inactive.corner_radius = ds::RADIUS_SM;

    visuals.widgets.hovered.bg_fill = tokens.muted_bg;
    visuals.widgets.hovered.weak_bg_fill = tokens.muted_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, tokens.secondary);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, tokens.heading);
    visuals.widgets.hovered.corner_radius = ds::RADIUS_SM;

    visuals.widgets.active.bg_fill = tokens.info_bg;
    visuals.widgets.active.weak_bg_fill = tokens.info_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, tokens.primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, tokens.heading);
    visuals.widgets.active.corner_radius = ds::RADIUS_SM;

    visuals.widgets.open.bg_fill = tokens.muted_bg;
    visuals.widgets.open.weak_bg_fill = tokens.muted_bg;
    visuals.widgets.open.bg_stroke = Stroke::new(1.5, tokens.primary);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, tokens.heading);
    visuals.widgets.open.corner_radius = ds::RADIUS_SM;

    visuals.window_corner_radius = ds::RADIUS_LG;
    visuals.window_stroke = Stroke::new(1.0, tokens.border);
    visuals.window_shadow = tokens.menu_shadow();
    visuals.popup_shadow = tokens.menu_shadow();
    visuals.menu_corner_radius = ds::RADIUS;

    let mut style = Style {
        visuals,
        animation_time: anim_duration(ctx, ds::DUR_FAST),
        ..Default::default()
    };
    style
        .text_styles
        .insert(TextStyle::Heading, font_bold(ds::TEXT_H3));
    style
        .text_styles
        .insert(TextStyle::Body, font_regular(ds::TEXT_SMALL));
    style
        .text_styles
        .insert(TextStyle::Button, font_medium(ds::TEXT_SMALL));
    style
        .text_styles
        .insert(TextStyle::Small, font_medium(ds::TEXT_BADGE));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(ds::TEXT_CODE));

    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.interact_size = egui::vec2(ds::TAP_TARGET, 32.0);
    style.spacing.combo_height = 240.0;

    let egui_theme = match tokens.mode {
        ThemeMode::Light => egui::Theme::Light,
        ThemeMode::Dark => egui::Theme::Dark,
    };
    ctx.set_theme(egui_theme);
    ctx.set_style_of(egui_theme, style);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_palette_colors_meet_contrast_with_white() {
        for tokens in [ThemeTokens::light(), ThemeTokens::dark()] {
            for c in [
                tokens.cal_jade,
                tokens.cal_indigo,
                tokens.cal_terracotta,
                tokens.cal_plum,
                tokens.cal_ocean,
                tokens.cal_olive,
            ] {
                assert!(
                    contrast_ratio(c, Color32::WHITE) >= 4.5,
                    "color {c:?} failed 4.5:1 contrast"
                );
            }
        }
    }

    #[test]
    fn vietsoft_text_and_status_pairs_meet_wcag_contrast() {
        for tokens in [ThemeTokens::light(), ThemeTokens::dark()] {
            // Text tokens >= 5.29:1 on vs-bg and vs-card
            for bg in [tokens.bg, tokens.card] {
                for fg in [tokens.heading, tokens.fg, tokens.muted_fg] {
                    assert!(
                        contrast_ratio(fg, bg) >= 5.2,
                        "text {fg:?} on {bg:?} in {:?} failed contrast: {}",
                        tokens.mode,
                        contrast_ratio(fg, bg)
                    );
                }
            }
            // Status pairs >= 6:1
            for (fg, bg) in [
                (tokens.ok_fg, tokens.ok_bg),
                (tokens.wait_fg, tokens.wait_bg),
                (tokens.bad_fg, tokens.bad_bg),
                (tokens.info_fg, tokens.info_bg),
            ] {
                assert!(
                    contrast_ratio(fg, bg) >= 6.0,
                    "status pair {fg:?}/{bg:?} in {:?} failed 6:1 contrast: {}",
                    tokens.mode,
                    contrast_ratio(fg, bg)
                );
            }
            // Primary button text >= 4.5:1
            assert!(contrast_ratio(tokens.on_primary, tokens.primary_strong) >= 4.5);
            // Link color on vs-card >= 4.5:1 (uses vs-secondary in dark mode)
            assert!(contrast_ratio(tokens.link_color(), tokens.card) >= 4.5);
        }
    }

    #[test]
    fn bright_custom_color_falls_back_to_dark_text() {
        let light_yellow = Color32::from_rgb(0xff, 0xeb, 0x3b);
        assert_ne!(chip_text_color(light_yellow), Color32::WHITE);
    }
}
