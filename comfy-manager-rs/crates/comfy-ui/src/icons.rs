use std::collections::HashMap;

use egui::{Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions};
use resvg::tiny_skia::{Pixmap, Transform};

use crate::icons_data;

struct Entry {
    handle: TextureHandle,
}

/// Rasterizes Lucide SVGs on demand and caches the resulting textures.
pub struct IconCache {
    entries: HashMap<(String, u16), Entry>,
    bytes: usize,
}

impl Default for IconCache {
    fn default() -> Self {
        Self::new()
    }
}

impl IconCache {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
        }
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn texture(&mut self, ctx: &Context, name: &str, px: u16) -> Option<TextureHandle> {
        let px = px.max(8);
        let key = (name.to_owned(), px);
        if let Some(entry) = self.entries.get(&key) {
            return Some(entry.handle.clone());
        }
        let svg = icons_data::lookup(name)?;
        let image = rasterize(svg, px, Color32::WHITE)?;
        let bytes = px as usize * px as usize * 4;
        let handle = ctx.load_texture(format!("icon:{name}:{px}"), image, TextureOptions::LINEAR);
        self.bytes += bytes;
        self.entries.insert(
            key,
            Entry {
                handle: handle.clone(),
            },
        );
        Some(handle)
    }

    /// Draws an icon inside `rect` (square, centered).
    pub fn draw(
        &mut self,
        ctx: &Context,
        painter: &Painter,
        name: &str,
        rect: Rect,
        color: Color32,
    ) {
        let side = rect.width().min(rect.height());
        let centered = Rect::from_center_size(rect.center(), egui::vec2(side, side));
        let px = (side * ctx.pixels_per_point()).ceil() as u16;
        if let Some(texture) = self.texture(ctx, name, px.max(12)) {
            painter.image(
                texture.id(),
                centered,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                color,
            );
        } else {
            // Visible fallback so missing icons are obvious in prototypes.
            painter.rect_stroke(
                centered.shrink(2.0),
                egui::CornerRadius::same(2),
                egui::Stroke::new(1.0, color),
                egui::StrokeKind::Inside,
            );
        }
    }
    /// Draws an icon inside `rect` with a projected quad (for 3D-tilted cards).
    pub fn draw_projected(
        &mut self,
        ctx: &Context,
        painter: &Painter,
        name: &str,
        rect: Rect,
        color: Color32,
        project: impl Fn(egui::Pos2) -> egui::Pos2,
    ) {
        let side = rect.width().min(rect.height());
        let centered = Rect::from_center_size(rect.center(), egui::vec2(side, side));
        let px = (side * ctx.pixels_per_point()).ceil() as u16;
        if let Some(texture) = self.texture(ctx, name, px.max(12)) {
            crate::widgets::projected_textured_quad(
                painter,
                texture.id(),
                centered,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                color,
                project,
            );
        } else {
            painter.rect_stroke(
                centered.shrink(2.0),
                egui::CornerRadius::same(2),
                egui::Stroke::new(1.0, color),
                egui::StrokeKind::Inside,
            );
        }
    }
}

fn rasterize(svg: &str, px: u16, color: Color32) -> Option<ColorImage> {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    let hex = format!("#{r:02x}{g:02x}{b:02x}");
    let mut painted = svg.replace("currentColor", &hex);
    if a < 255 {
        let opacity = a as f32 / 255.0;
        painted = painted.replacen("<svg ", &format!("<svg opacity=\"{opacity:.3}\" "), 1);
    }

    let tree = resvg::usvg::Tree::from_str(
        &painted,
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .ok()?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(1.0);
    let mut pixmap = Pixmap::new(px as u32, px as u32)?;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Some(ColorImage::from_rgba_premultiplied(
        [px as usize, px as usize],
        pixmap.data(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_icon_table_contains_core_icons() {
        for name in [
            "Folder",
            "FolderOpen",
            "Search",
            "Heart",
            "Sparkles",
            "ImageIcon",
        ] {
            assert!(icons_data::lookup(name).is_some(), "missing icon {name}");
        }
        assert!(icons_data::lookup("DefinitelyNotAnIcon").is_none());
    }

    #[test]
    fn rasterizes_an_icon() {
        let svg = icons_data::lookup("Heart").unwrap();
        let image = rasterize(svg, 48, Color32::WHITE).unwrap();
        assert_eq!(image.resolution(), [48, 48]);
        assert!(image.pixels().iter().any(|pixel| pixel.a() > 0));
    }
}
