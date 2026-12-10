use std::path::PathBuf;
use std::sync::Arc;

use egui::{FontFamily, FontId};

const BE_VIETNAM_PRO_400: &[u8] = include_bytes!("../assets/fonts/BeVietnamPro-Regular.ttf");
const BE_VIETNAM_PRO_500: &[u8] = include_bytes!("../assets/fonts/BeVietnamPro-Medium.ttf");
const BE_VIETNAM_PRO_700: &[u8] = include_bytes!("../assets/fonts/BeVietnamPro-Bold.ttf");
const BE_VIETNAM_PRO_800: &[u8] = include_bytes!("../assets/fonts/BeVietnamPro-ExtraBold.ttf");

/// Named font families for Be Vietnam Pro weights defined in VietSoft design system.
pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("vs_medium".into()))
}

pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("vs_bold".into()))
}

pub fn font_extrabold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("vs_extrabold".into()))
}

/// Embed Be Vietnam Pro (SIL OFL 1.1, weights 400/500/700/800) with full Vietnamese diacritics
/// as the primary proportional font in `egui`, keeping `egui`'s default fonts as fallback.
pub fn configure_vietnamese_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    fonts.font_data.insert(
        "be_vietnam_pro_400".to_string(),
        Arc::new(egui::FontData::from_static(BE_VIETNAM_PRO_400)),
    );
    fonts.font_data.insert(
        "be_vietnam_pro_500".to_string(),
        Arc::new(egui::FontData::from_static(BE_VIETNAM_PRO_500)),
    );
    fonts.font_data.insert(
        "be_vietnam_pro_700".to_string(),
        Arc::new(egui::FontData::from_static(BE_VIETNAM_PRO_700)),
    );
    fonts.font_data.insert(
        "be_vietnam_pro_800".to_string(),
        Arc::new(egui::FontData::from_static(BE_VIETNAM_PRO_800)),
    );

    let mut regular_stack = vec!["be_vietnam_pro_400".to_string()];
    let mut medium_stack = vec!["be_vietnam_pro_500".to_string()];
    let mut bold_stack = vec!["be_vietnam_pro_700".to_string()];
    let mut extrabold_stack = vec!["be_vietnam_pro_800".to_string()];

    // Optional runtime override via VIETCALENDAR_FONT for testing or custom deployments.
    if let Ok(override_path) = std::env::var("VIETCALENDAR_FONT")
        && !override_path.trim().is_empty()
        && let Ok(bytes) = std::fs::read(PathBuf::from(&override_path))
    {
        let key = "vietcalendar_override".to_string();
        fonts
            .font_data
            .insert(key.clone(), Arc::new(egui::FontData::from_owned(bytes)));
        regular_stack.insert(0, key.clone());
        medium_stack.insert(0, key.clone());
        bold_stack.insert(0, key.clone());
        extrabold_stack.insert(0, key);
    }

    regular_stack.extend(default_prop.iter().cloned());
    medium_stack.extend(default_prop.iter().cloned());
    bold_stack.extend(default_prop.iter().cloned());
    extrabold_stack.extend(default_prop);

    fonts
        .families
        .insert(FontFamily::Proportional, regular_stack);
    fonts
        .families
        .insert(FontFamily::Name("vs_medium".into()), medium_stack);
    fonts
        .families
        .insert(FontFamily::Name("vs_bold".into()), bold_stack);
    fonts
        .families
        .insert(FontFamily::Name("vs_extrabold".into()), extrabold_stack);

    ctx.set_fonts(fonts);
    ctx.set_missing_glyph_policy(egui::epaint::text::MissingGlyphPolicy::Tofu);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_be_vietnam_pro_fonts_are_valid_ttf() {
        for bytes in [
            BE_VIETNAM_PRO_400,
            BE_VIETNAM_PRO_500,
            BE_VIETNAM_PRO_700,
            BE_VIETNAM_PRO_800,
        ] {
            assert!(bytes.len() > 50_000, "font file unexpectedly small");
            // TrueType sfnt header: 0x00010000
            assert_eq!(&bytes[0..4], &[0x00, 0x01, 0x00, 0x00]);
        }
    }
}
