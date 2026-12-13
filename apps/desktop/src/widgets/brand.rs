//! Official provider marks (Google "G", Microsoft four squares, Apple logo) shown next to
//! external accounts. Embedded as small PNG rasters of the brands' SVG marks and drawn with
//! egui; "Khác" uses the generic link icon. Marks keep their brand colours in both themes
//! (the Apple mark is a white glyph tinted with the text colour so it follows light/dark).

use crate::icons::{Icon, paint_icon};
use crate::local::ProviderKind;
use crate::theme::ThemeTokens;
use egui::{Color32, ColorImage, Rect, TextureHandle, TextureOptions, pos2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Brand {
    Google,
    Microsoft,
    Apple,
    /// Generic calendar link (`.ics`, CalDAV).
    Link,
}

impl Brand {
    pub fn from_provider(kind: ProviderKind) -> Option<Self> {
        match kind {
            ProviderKind::Google => Some(Self::Google),
            ProviderKind::Microsoft => Some(Self::Microsoft),
            ProviderKind::Apple => Some(Self::Apple),
            ProviderKind::Ics => Some(Self::Link),
            ProviderKind::Device | ProviderKind::FEco => None,
        }
    }

    fn png(self) -> Option<&'static [u8]> {
        match self {
            Self::Google => Some(include_bytes!("../../assets/brands/google.png")),
            Self::Microsoft => Some(include_bytes!("../../assets/brands/microsoft.png")),
            Self::Apple => Some(include_bytes!("../../assets/brands/apple.png")),
            Self::Link => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Google => "brand-google",
            Self::Microsoft => "brand-microsoft",
            Self::Apple => "brand-apple",
            Self::Link => "brand-link",
        }
    }
}

fn texture(ctx: &egui::Context, brand: Brand) -> Option<TextureHandle> {
    let bytes = brand.png()?;
    let id = egui::Id::NULL.with(brand.key());
    if let Some(tex) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(tex);
    }
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let tex = ctx.load_texture(
        brand.key(),
        ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
        TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    Some(tex)
}

/// Paint the mark centred in `rect` (callers pass roughly 16–20px squares).
pub fn paint_brand(painter: &egui::Painter, tokens: &ThemeTokens, rect: Rect, brand: Brand) {
    let Some(tex) = texture(painter.ctx(), brand) else {
        paint_icon(painter, rect, Icon::Globe, tokens.muted_fg);
        return;
    };
    let tint = if brand == Brand::Apple {
        tokens.heading
    } else {
        Color32::WHITE
    };
    painter.image(
        tex.id(),
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        tint,
    );
}
