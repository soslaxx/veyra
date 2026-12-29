//! Bundled Lucide masks. See assets/icons/SOURCE.md and assets/icons/LICENSE.
use eframe::egui::{
    Color32, ColorImage, Id, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2, pos2,
};
use image::imageops::{FilterType, resize};

fn png(name: &str) -> Option<&'static [u8]> {
    macro_rules! icons {
        ($($icon:literal),+ $(,)?) => {
            match name {
                $($icon => Some(include_bytes!(concat!("../../../assets/icons/", $icon, ".png"))),)+
                _ => None,
            }
        };
    }
    icons! {
        "activity",
        "arrow-down",
        "arrow-down-up",
        "arrow-left",
        "arrow-right",
        "arrow-up",
        "arrow-up-right",
        "cable",
        "chart-no-axes-column",
        "check",
        "check-check",
        "chevron-down",
        "chevron-right",
        "chevron-up",
        "circle",
        "circle-alert",
        "circle-check",
        "circle-help",
        "circle-plus",
        "clipboard",
        "clock",
        "cloud",
        "compass",
        "copy",
        "corner-down-right",
        "database",
        "dot",
        "download",
        "ellipsis",
        "external-link",
        "eye",
        "eye-off",
        "file-text",
        "file-up",
        "fingerprint",
        "folder-open",
        "gauge",
        "git-branch",
        "globe",
        "globe-lock",
        "hard-drive",
        "history",
        "house",
        "infinity",
        "info",
        "laptop",
        "layers",
        "link",
        "list-filter",
        "lock-keyhole",
        "map-pin",
        "menu",
        "minimize",
        "minus",
        "monitor",
        "moon",
        "mouse-pointer-click",
        "move-down",
        "move-up",
        "network",
        "palette",
        "panel-top",
        "pencil",
        "plus",
        "power",
        "radar",
        "radio",
        "refresh-cw",
        "route",
        "scan-line",
        "search",
        "server",
        "settings",
        "settings-2",
        "shield",
        "shield-alert",
        "shield-check",
        "shield-off",
        "sliders-horizontal",
        "sparkles",
        "square",
        "star",
        "sun",
        "switch-camera",
        "terminal",
        "timer",
        "trash-2",
        "upload",
        "wifi",
        "wifi-off",
        "x",
        "zap",
    }
}

/// A monochrome icon tinted at draw time. The texture cache is scoped to the
/// egui context so a new window or a restored GPU context can recreate it.
pub fn glyph(p: &Painter, center: Pos2, name: &str, size: f32, color: Color32) {
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    if size <= 0.0 || color.a() == 0 || !p.is_visible() || !p.clip_rect().intersects(rect) {
        return;
    }
    let ctx = p.ctx();
    let px = (size * ctx.pixels_per_point()).round().clamp(1.0, 80.0) as u32;
    let key = Id::new(("veyra-lucide", name, px));
    let texture = if let Some(texture) = ctx.data(|d| d.get_temp::<TextureHandle>(key)) {
        texture
    } else {
        let Some(bytes) = png(name) else { return };
        let Ok(image) = image::load_from_memory_with_format(bytes, image::ImageFormat::Png) else {
            return;
        };
        // Downsample just coverage, preserving crisp strokes on fractional-DPI
        // displays. Sampling the full 80 px texture directly loses thin lines.
        let rgba = image.to_rgba8();
        let mask = image::GrayImage::from_fn(rgba.width(), rgba.height(), |x, y| {
            image::Luma([rgba.get_pixel(x, y).0[3]])
        });
        let mask = resize(&mask, px, px, FilterType::Lanczos3);
        let pixels = mask
            .as_raw()
            .iter()
            .copied()
            .map(Color32::from_white_alpha)
            .collect();
        let image = ColorImage::new([px as usize; 2], pixels);
        let texture =
            ctx.load_texture(format!("lucide/{name}/{px}"), image, TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(key, texture.clone()));
        texture
    };
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    p.image(texture.id(), rect, uv, color);
}
