use egui::{Color32, CornerRadius, Stroke, Style, Visuals};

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

/// Design tokens matching `docs/ui-v2-spec.md`.
#[derive(Debug, Clone, Copy)]
pub struct ThemeTokens {
    pub mode: ThemeMode,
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
    // Event palette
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
        Self {
            mode: ThemeMode::Light,
            surface: Color32::from_rgb(0xff, 0xff, 0xff),
            surface_elevated: Color32::from_rgb(0xff, 0xff, 0xff),
            ink: Color32::from_rgb(0x1f, 0x21, 0x24),
            muted: Color32::from_rgb(0x5f, 0x63, 0x68),
            faint: Color32::from_rgb(0x6f, 0x74, 0x7a),
            line: Color32::from_rgb(0xe2, 0xe4, 0xe7),
            field: Color32::from_rgb(0xf1, 0xf3, 0xf4),
            accent: Color32::from_rgb(0x0f, 0x6e, 0x5c),
            accent_ink: Color32::from_rgb(0xff, 0xff, 0xff),
            accent_soft: Color32::from_rgb(0xe0, 0xf0, 0xec),
            now: Color32::from_rgb(0xc5, 0x37, 0x2c),
            cal_jade: Color32::from_rgb(0x0f, 0x6e, 0x5c),
            cal_indigo: Color32::from_rgb(0x4b, 0x55, 0xb8),
            cal_terracotta: Color32::from_rgb(0xa8, 0x50, 0x1f),
            cal_plum: Color32::from_rgb(0x8e, 0x3f, 0x8c),
            cal_ocean: Color32::from_rgb(0x1d, 0x6a, 0x96),
            cal_olive: Color32::from_rgb(0x5d, 0x6b, 0x1c),
        }
    }

    pub const fn dark() -> Self {
        Self {
            mode: ThemeMode::Dark,
            surface: Color32::from_rgb(0x12, 0x13, 0x14),
            surface_elevated: Color32::from_rgb(0x22, 0x24, 0x26),
            ink: Color32::from_rgb(0xe6, 0xe7, 0xe9),
            muted: Color32::from_rgb(0xa5, 0xa9, 0xae),
            faint: Color32::from_rgb(0x8b, 0x90, 0x96),
            line: Color32::from_rgb(0x2f, 0x32, 0x35),
            field: Color32::from_rgb(0x22, 0x24, 0x26),
            accent: Color32::from_rgb(0x6c, 0xc9, 0xb0),
            accent_ink: Color32::from_rgb(0x06, 0x23, 0x1c),
            accent_soft: Color32::from_rgb(0x17, 0x3b, 0x33),
            now: Color32::from_rgb(0xff, 0x8a, 0x7e),
            cal_jade: Color32::from_rgb(0x27, 0x7c, 0x68),
            cal_indigo: Color32::from_rgb(0x60, 0x69, 0xc4),
            cal_terracotta: Color32::from_rgb(0xa9, 0x5a, 0x2c),
            cal_plum: Color32::from_rgb(0x9f, 0x55, 0x9d),
            cal_ocean: Color32::from_rgb(0x2e, 0x72, 0x99),
            cal_olive: Color32::from_rgb(0x6e, 0x7d, 0x2a),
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

/// Returns white if contrast >= 4.5:1, otherwise dark ink.
pub fn chip_text_color(bg: Color32) -> Color32 {
    if contrast_ratio(bg, Color32::WHITE) >= 4.5 {
        Color32::WHITE
    } else {
        Color32::from_rgb(0x1f, 0x21, 0x24)
    }
}

/// Apply UI v2 tokens to `egui::Context`, keeping clean rounded styling.
pub fn apply_theme(ctx: &egui::Context, tokens: &ThemeTokens) {
    let mut visuals = match tokens.mode {
        ThemeMode::Light => Visuals::light(),
        ThemeMode::Dark => Visuals::dark(),
    };

    visuals.panel_fill = tokens.surface;
    visuals.window_fill = tokens.surface;
    visuals.extreme_bg_color = tokens.field;
    visuals.faint_bg_color = tokens.field;
    visuals.override_text_color = Some(tokens.ink);

    visuals.selection.bg_fill = tokens.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, tokens.accent);

    visuals.widgets.noninteractive.bg_fill = tokens.surface;
    visuals.widgets.noninteractive.weak_bg_fill = tokens.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, tokens.line);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, tokens.ink);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = tokens.surface;
    visuals.widgets.inactive.weak_bg_fill = tokens.field;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, tokens.line);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, tokens.ink);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = tokens.field;
    visuals.widgets.hovered.weak_bg_fill = tokens.field;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, tokens.line);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, tokens.ink);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = tokens.accent_soft;
    visuals.widgets.active.weak_bg_fill = tokens.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, tokens.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, tokens.ink);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0, tokens.line);
    visuals.menu_corner_radius = CornerRadius::same(8);

    let mut style = Style {
        visuals,
        ..Default::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 4.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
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
    fn bright_custom_color_falls_back_to_dark_text() {
        let light_yellow = Color32::from_rgb(0xff, 0xeb, 0x3b);
        assert_ne!(chip_text_color(light_yellow), Color32::WHITE);
    }
}
