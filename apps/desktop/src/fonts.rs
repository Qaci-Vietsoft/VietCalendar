use std::path::PathBuf;
use std::sync::Arc;

/// Probe system fonts that support full Vietnamese diacritics (`ă, â, đ, ê, ô, ơ, ư` + tone marks)
/// and install the first available one as the primary proportional font in `egui`, keeping
/// `egui`'s default fonts as fallback.
pub fn configure_vietnamese_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    if let Some((name, bytes)) = load_vietnamese_font_bytes() {
        fonts
            .font_data
            .insert(name.clone(), Arc::new(egui::FontData::from_owned(bytes)));
        if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            family.insert(0, name);
        }
    }

    ctx.set_fonts(fonts);
    ctx.set_missing_glyph_policy(egui::epaint::text::MissingGlyphPolicy::Tofu);
}

fn load_vietnamese_font_bytes() -> Option<(String, Vec<u8>)> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(override_path) = std::env::var("VIETCALENDAR_FONT")
        && !override_path.trim().is_empty()
    {
        candidates.push(PathBuf::from(override_path));
    }

    #[cfg(target_os = "windows")]
    {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
        for file in ["segoeui.ttf", "arial.ttf", "tahoma.ttf"] {
            candidates.push(PathBuf::from(&windir).join("Fonts").join(file));
        }
    }

    #[cfg(target_os = "macos")]
    {
        for p in [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/System/Library/Fonts/SFNS.ttf",
            "/Library/Fonts/Arial Unicode.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
        ] {
            candidates.push(PathBuf::from(p));
        }
    }

    #[cfg(target_os = "linux")]
    {
        for p in [
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ] {
            candidates.push(PathBuf::from(p));
        }
    }

    for path in candidates {
        if let Ok(bytes) = std::fs::read(&path) {
            let label = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("vietnamese_ui")
                .to_string();
            return Some((label, bytes));
        }
    }

    None
}
