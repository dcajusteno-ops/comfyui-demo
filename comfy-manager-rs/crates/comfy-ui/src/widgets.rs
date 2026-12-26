use std::cell::RefCell;

use egui::{Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, TextureId};

/// Screen-aligned blurred wallpaper used as a CSS `backdrop-filter` approximation.
#[derive(Clone, Copy)]
pub struct Backdrop {
    pub texture: TextureId,
    pub image_rect: Rect,
    pub uv_rect: Rect,
    pub tint: Color32,
    pub base: Color32,
}

thread_local! {
    static BACKDROP: RefCell<Option<Backdrop>> = const { RefCell::new(None) };
}

pub fn set_backdrop(backdrop: Option<Backdrop>) {
    BACKDROP.with(|cell| *cell.borrow_mut() = backdrop);
}

fn current_backdrop() -> Option<Backdrop> {
    BACKDROP.with(|cell| *cell.borrow())
}

fn paint_backdrop(painter: &Painter, rect: Rect, radius: f32, backdrop: &Backdrop, dim: f32) {
    let image_rect = backdrop.image_rect;
    if !image_rect.is_positive() || !backdrop.uv_rect.is_positive() {
        return;
    }
    let factor = 1.0 - dim.clamp(0.0, 1.0);
    let tint = if factor >= 0.999 {
        backdrop.tint
    } else {
        Color32::from_rgb(
            (backdrop.tint.r() as f32 * factor).round() as u8,
            (backdrop.tint.g() as f32 * factor).round() as u8,
            (backdrop.tint.b() as f32 * factor).round() as u8,
        )
    };
    let base = if factor >= 0.999 {
        backdrop.base
    } else {
        Color32::from_rgb(
            (backdrop.base.r() as f32 * factor).round() as u8,
            (backdrop.base.g() as f32 * factor).round() as u8,
            (backdrop.base.b() as f32 * factor).round() as u8,
        )
    };
    let uv_for = |pos: Pos2| -> Pos2 {
        let u = (pos.x - image_rect.left()) / image_rect.width();
        let v = (pos.y - image_rect.top()) / image_rect.height();
        Pos2::new(
            backdrop.uv_rect.left() + u * backdrop.uv_rect.width(),
            backdrop.uv_rect.top() + v * backdrop.uv_rect.height(),
        )
    };
    let radius = radius.max(0.0).min(rect.width().min(rect.height()) / 2.0);
    if !image_rect.contains_rect(rect) {
        painter.rect_filled(
            rect,
            CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8),
            base,
        );
    }
    let mesh_clip = rect.intersect(image_rect).intersect(painter.clip_rect());
    if !mesh_clip.is_positive() {
        return;
    }
    let mut mesh = egui::Mesh::with_texture(backdrop.texture);
    if radius <= 0.5 {
        let base = mesh.vertices.len() as u32;
        for pos in [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: uv_for(pos),
                color: tint,
            });
        }
        mesh.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    } else {
        let segments = 6usize;
        let mut points = Vec::with_capacity((segments + 1) * 4);
        let corners = [
            (
                rect.left() + radius,
                rect.top() + radius,
                std::f32::consts::PI,
                1.5 * std::f32::consts::PI,
            ),
            (
                rect.right() - radius,
                rect.top() + radius,
                1.5 * std::f32::consts::PI,
                2.0 * std::f32::consts::PI,
            ),
            (
                rect.right() - radius,
                rect.bottom() - radius,
                0.0,
                0.5 * std::f32::consts::PI,
            ),
            (
                rect.left() + radius,
                rect.bottom() - radius,
                0.5 * std::f32::consts::PI,
                std::f32::consts::PI,
            ),
        ];
        for (cx, cy, start, end) in corners {
            for index in 0..=segments {
                let angle = start + (end - start) * index as f32 / segments as f32;
                points.push(Pos2::new(
                    cx + radius * angle.cos(),
                    cy + radius * angle.sin(),
                ));
            }
        }
        let center = rect.center();
        let base = mesh.vertices.len() as u32;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: center,
            uv: uv_for(center),
            color: tint,
        });
        for pos in &points {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: *pos,
                uv: uv_for(*pos),
                color: tint,
            });
        }
        let count = points.len() as u32;
        for index in 0..count {
            let a = base + 1 + index;
            let b = base + 1 + (index + 1) % count;
            mesh.indices.extend_from_slice(&[base, a, b]);
        }
    }
    painter
        .with_clip_rect(mesh_clip)
        .add(egui::Shape::mesh(mesh));
}

/// Filled rounded rectangle.
pub fn fill_rounded(painter: &Painter, rect: Rect, radius: f32, color: Color32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    painter.rect_filled(
        rect,
        CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8),
        color,
    );
}

/// Filled rounded rectangle that always paints the blurred wallpaper backdrop first.
pub fn fill_glass_rounded(painter: &Painter, rect: Rect, radius: f32, color: Color32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    if color.a() > 0 && color.a() < 250 {
        if let Some(backdrop) = current_backdrop() {
            paint_backdrop(painter, rect, radius, &backdrop, 0.0);
        }
    }
    painter.rect_filled(
        rect,
        CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8),
        color,
    );
}

/// Glass fill for modal cards drawn over a dim overlay; the backdrop includes the overlay dim.
pub fn fill_glass_rounded_dim(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    color: Color32,
    dim: f32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    if color.a() > 0 && color.a() < 250 {
        if let Some(backdrop) = current_backdrop() {
            paint_backdrop(painter, rect, radius, &backdrop, dim);
        }
    }
    painter.rect_filled(
        rect,
        CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8),
        color,
    );
}

/// Places `widget` in `rect` with the theme's minimum interact height lowered to the rect's
/// height, so short inputs (e.g. the 28px pagination box) don't overflow their frame.
pub fn put_fitted(ui: &mut egui::Ui, rect: Rect, widget: impl egui::Widget) -> egui::Response {
    ui.scope(|ui| {
        ui.style_mut().spacing.interact_size.y = rect.height();
        ui.put(rect, widget)
    })
    .inner
}

/// Stroke-only rounded rectangle, drawn inside the rect bounds.
pub fn stroke_rounded(painter: &Painter, rect: Rect, radius: f32, color: Color32, width: f32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8),
        Stroke::new(width, color),
        StrokeKind::Inside,
    );
}

/// Soft drop shadow built from a few stacked translucent rounded rects (no blur pass needed).
pub fn soft_shadow(painter: &Painter, rect: Rect, radius: f32, strength: f32) {
    let steps = 5;
    for index in (0..steps).rev() {
        let spread = index as f32 * 2.0;
        let alpha = strength * (1.0 - index as f32 / steps as f32) * 0.35;
        let shadow_rect = rect
            .expand(spread)
            .translate(egui::vec2(0.0, 4.0 + index as f32));
        fill_rounded(
            painter,
            shadow_rect,
            radius + spread,
            Color32::from_black_alpha((alpha * 255.0) as u8),
        );
    }
}

/// Tailwind-like card shadow: subtle `shadow-sm` at rest and the original
/// `0 20px 25px -5px / 0 8px 10px -6px` hover shadow.
pub fn card_shadow(painter: &Painter, rect: Rect, radius: f32, hover_t: f32) {
    let hover_t = hover_t.clamp(0.0, 1.0);
    let rest_alpha = 0.05 * (1.0 - hover_t);
    if rest_alpha > 0.001 {
        let steps = 3;
        for index in (0..steps).rev() {
            let spread = index as f32 * 0.8;
            let alpha = rest_alpha * (1.0 - index as f32 / steps as f32) * 0.5;
            let shadow_rect = rect
                .expand(spread)
                .translate(egui::vec2(0.0, 1.0 + index as f32 * 0.5));
            fill_rounded(
                painter,
                shadow_rect,
                radius + spread,
                Color32::from_black_alpha((alpha * 255.0) as u8),
            );
        }
    }
    if hover_t > 0.001 {
        let layers = [(20.0_f32, 20.0_f32, 0.10_f32), (8.0, 4.0, 0.10)];
        for (offset_y, spread_max, alpha) in layers {
            let steps = 6;
            for index in (0..steps).rev() {
                let spread = spread_max * (index as f32 / steps as f32);
                let layer_alpha = alpha * hover_t * (1.0 - index as f32 / steps as f32) * 0.35;
                let shadow_rect = rect.expand(spread).translate(egui::vec2(0.0, offset_y));
                fill_rounded(
                    painter,
                    shadow_rect,
                    radius + spread,
                    Color32::from_black_alpha((layer_alpha * 255.0) as u8),
                );
            }
        }
    }
}

/// Projected version of [`card_shadow`] for 3D-tilted cards.
pub fn card_shadow_projected(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    hover_t: f32,
    project: impl Fn(Pos2) -> Pos2,
) {
    let hover_t = hover_t.clamp(0.0, 1.0);
    let rest_alpha = 0.05 * (1.0 - hover_t);
    if rest_alpha > 0.001 {
        let steps = 3;
        for index in (0..steps).rev() {
            let spread = index as f32 * 0.8;
            let alpha = rest_alpha * (1.0 - index as f32 / steps as f32) * 0.5;
            let shadow_rect = rect
                .expand(spread)
                .translate(egui::vec2(0.0, 1.0 + index as f32 * 0.5));
            projected_rounded_rect(
                painter,
                shadow_rect,
                radius + spread,
                Color32::from_black_alpha((alpha * 255.0) as u8),
                &project,
            );
        }
    }
    if hover_t > 0.001 {
        let layers = [(20.0_f32, 20.0_f32, 0.10_f32), (8.0, 4.0, 0.10)];
        for (offset_y, spread_max, alpha) in layers {
            let steps = 6;
            for index in (0..steps).rev() {
                let spread = spread_max * (index as f32 / steps as f32);
                let layer_alpha = alpha * hover_t * (1.0 - index as f32 / steps as f32) * 0.35;
                let shadow_rect = rect.expand(spread).translate(egui::vec2(0.0, offset_y));
                projected_rounded_rect(
                    painter,
                    shadow_rect,
                    radius + spread,
                    Color32::from_black_alpha((layer_alpha * 255.0) as u8),
                    &project,
                );
            }
        }
    }
}

/// Tailwind-like `shadow-lg` for dialogs:
/// `0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)`.
pub fn dialog_shadow(painter: &Painter, rect: Rect, radius: f32) {
    let layers = [(10.0_f32, 12.0_f32, 0.10_f32), (4.0, 2.0, 0.10)];
    for (offset_y, spread_max, alpha) in layers {
        let steps = 6;
        for index in (0..steps).rev() {
            let spread = spread_max * (index as f32 / steps as f32);
            let layer_alpha = alpha * (1.0 - index as f32 / steps as f32) * 0.35;
            let shadow_rect = rect.expand(spread).translate(egui::vec2(0.0, offset_y));
            fill_rounded(
                painter,
                shadow_rect,
                radius + spread,
                Color32::from_black_alpha((layer_alpha * 255.0) as u8),
            );
        }
    }
}

/// Single-line text with ellipsis when wider than `max_width`.
pub fn single_line(
    painter: &Painter,
    text: &str,
    font_id: FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font_id, color);
    job.wrap.max_width = max_width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

/// Multi-line wrapped text, clipped by `max_rows`.
pub fn wrapped(
    painter: &Painter,
    text: &str,
    font_id: FontId,
    color: Color32,
    max_width: f32,
    max_rows: usize,
) -> std::sync::Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::simple(text.to_owned(), font_id, color, max_width.max(1.0));
    job.wrap.max_width = max_width.max(1.0);
    job.wrap.max_rows = max_rows.max(1);
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

pub fn wrapped_lh(
    painter: &Painter,
    text: &str,
    font_id: FontId,
    color: Color32,
    max_width: f32,
    max_rows: usize,
    line_height: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::simple(text.to_owned(), font_id, color, max_width.max(1.0));
    job.wrap.max_width = max_width.max(1.0);
    job.wrap.max_rows = max_rows.max(1);
    job.wrap.overflow_character = Some('…');
    for section in &mut job.sections {
        section.format.line_height = Some(line_height);
    }
    painter.layout_job(job)
}

/// Interpolates between two colors in sRGB space.
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

/// Radial glow: a smooth triangle-fan gradient (no banding, one draw call).
pub fn radial_glow(
    painter: &Painter,
    center: egui::Pos2,
    radius: f32,
    color: Color32,
    max_alpha: f32,
) {
    if radius <= 1.0 {
        return;
    }
    let segments = 64usize;
    let center_color =
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (max_alpha * 255.0) as u8);
    let mid_color = Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (max_alpha * 255.0 * 0.42) as u8,
    );
    let edge_color = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0);

    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, center_color);
    for index in 0..segments {
        let angle = index as f32 / segments as f32 * std::f32::consts::TAU;
        let direction = egui::vec2(angle.cos(), angle.sin());
        mesh.colored_vertex(center + direction * radius * 0.5, mid_color);
    }
    for index in 0..segments {
        let angle = index as f32 / segments as f32 * std::f32::consts::TAU;
        let direction = egui::vec2(angle.cos(), angle.sin());
        mesh.colored_vertex(center + direction * radius, edge_color);
    }
    for index in 0..segments {
        let next = (index + 1) % segments;
        let mid_i = 1 + index as u32;
        let mid_next = 1 + next as u32;
        let edge_i = 1 + segments as u32 + index as u32;
        let edge_next = 1 + segments as u32 + next as u32;
        mesh.add_triangle(0, mid_i, mid_next);
        mesh.add_triangle(mid_i, edge_i, edge_next);
        mesh.add_triangle(mid_i, edge_next, mid_next);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Linear gradient rect (top to bottom).
pub fn vertical_gradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    if rect.height() <= 0.0 || rect.width() <= 0.0 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(0.0, 0.0));
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    let _ = uv;
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(egui::Shape::mesh(mesh));
}

/// Draws a vertical gradient clipped to a rounded rectangle.
pub fn vertical_gradient_rounded(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    top: Color32,
    bottom: Color32,
) {
    vertical_gradient_rounded_from(painter, rect, radius, rect.top(), top, bottom);
}

/// Draws a vertical gradient clipped to a rounded rectangle, ramping from `start_y` to the bottom.
pub fn vertical_gradient_rounded_from(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    start_y: f32,
    top: Color32,
    bottom: Color32,
) {
    if rect.height() <= 0.0 || rect.width() <= 0.0 {
        return;
    }
    let r = radius
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0);
    let boundary = rounded_rect_boundary(rect, r, [true, true, true, true]);
    let span = (rect.bottom() - start_y).max(1.0);
    let color_at = |y: f32| -> Color32 {
        let t = ((y - start_y) / span).clamp(0.0, 1.0);
        let lerp = |a: u8, b: u8| -> u8 {
            (a as f32 + (b as f32 - a as f32) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Color32::from_rgba_unmultiplied(
            lerp(top.r(), bottom.r()),
            lerp(top.g(), bottom.g()),
            lerp(top.b(), bottom.b()),
            lerp(top.a(), bottom.a()),
        )
    };
    let mut mesh = egui::Mesh::default();
    let center = rect.center();
    mesh.colored_vertex(center, color_at(center.y));
    for pos in &boundary {
        mesh.colored_vertex(*pos, color_at(pos.y));
    }
    let count = boundary.len() as u32;
    for index in 0..count {
        let a = 1 + index;
        let b = 1 + (index + 1) % count;
        mesh.add_triangle(0, a, b);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Draws an image textured quad with arbitrary corner positions (for tilt / perspective effects).
pub fn textured_quad(
    painter: &Painter,
    texture: egui::TextureId,
    corners: [egui::Pos2; 4], // top-left, top-right, bottom-right, bottom-left
    tint: Color32,
) {
    let mut mesh = egui::Mesh {
        texture_id: texture,
        ..Default::default()
    };
    let uvs = [
        egui::pos2(0.0, 0.0),
        egui::pos2(1.0, 0.0),
        egui::pos2(1.0, 1.0),
        egui::pos2(0.0, 1.0),
    ];
    for (corner, uv) in corners.iter().zip(uvs.iter()) {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: *corner,
            uv: *uv,
            color: tint,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// Computes a scrollbar thumb height that never exceeds the available track.
pub fn scrollbar_thumb_height(
    track_height: f32,
    view_height: f32,
    content_height: f32,
    min_height: f32,
) -> f32 {
    let track = track_height.max(0.0);
    if track <= 0.0 {
        return 0.0;
    }
    let ratio = (view_height / content_height.max(1.0)).clamp(0.0, 1.0);
    (track * ratio).clamp(min_height.min(track), track)
}

/// Draws an image quad with rounded top corners and optional perspective projection.
pub fn textured_rounded_top_quad(
    painter: &Painter,
    texture: egui::TextureId,
    rect: Rect,
    uv_rect: Rect,
    radius: f32,
    project: impl Fn(Pos2) -> Pos2,
    tint: Color32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let r = radius
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0);
    let segments = 8usize;
    let mut boundary: Vec<Pos2> = Vec::new();
    boundary.push(rect.left_bottom());
    boundary.push(rect.right_bottom());
    if r > 0.5 {
        boundary.push(egui::pos2(rect.right(), rect.top() + r));
        let center_tr = egui::pos2(rect.right() - r, rect.top() + r);
        for index in 1..=segments {
            let angle = -std::f32::consts::FRAC_PI_2 * (index as f32 / segments as f32);
            boundary.push(center_tr + egui::vec2(angle.cos(), angle.sin()) * r);
        }
        let center_tl = egui::pos2(rect.left() + r, rect.top() + r);
        for index in 0..=segments {
            let angle = -std::f32::consts::FRAC_PI_2
                - std::f32::consts::FRAC_PI_2 * (index as f32 / segments as f32);
            boundary.push(center_tl + egui::vec2(angle.cos(), angle.sin()) * r);
        }
    } else {
        boundary.push(rect.right_top());
        boundary.push(rect.left_top());
    }
    let uv_for = |pos: Pos2| -> Pos2 {
        let u = (pos.x - rect.left()) / rect.width();
        let v = (pos.y - rect.top()) / rect.height();
        egui::pos2(
            uv_rect.left() + u * uv_rect.width(),
            uv_rect.top() + v * uv_rect.height(),
        )
    };
    let mut mesh = egui::Mesh {
        texture_id: texture,
        ..Default::default()
    };
    let center = rect.center();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: project(center),
        uv: uv_for(center),
        color: tint,
    });
    for pos in &boundary {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: project(*pos),
            uv: uv_for(*pos),
            color: tint,
        });
    }
    let count = boundary.len() as u32;
    for index in 0..count {
        let a = 1 + index;
        let b = 1 + (index + 1) % count;
        mesh.add_triangle(0, a, b);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Draws an image quad with all four corners rounded.
pub fn textured_rounded_quad(
    painter: &Painter,
    texture: egui::TextureId,
    rect: Rect,
    uv_rect: Rect,
    radius: f32,
    tint: Color32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let r = radius
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0);
    let boundary = rounded_rect_boundary(rect, r, [true, true, true, true]);
    let uv_for = |pos: Pos2| -> Pos2 {
        let u = (pos.x - rect.left()) / rect.width();
        let v = (pos.y - rect.top()) / rect.height();
        egui::pos2(
            uv_rect.left() + u * uv_rect.width(),
            uv_rect.top() + v * uv_rect.height(),
        )
    };
    let mut mesh = egui::Mesh {
        texture_id: texture,
        ..Default::default()
    };
    let center = rect.center();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: uv_for(center),
        color: tint,
    });
    for pos in &boundary {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: *pos,
            uv: uv_for(*pos),
            color: tint,
        });
    }
    let count = boundary.len() as u32;
    for index in 0..count {
        let a = 1 + index;
        let b = 1 + (index + 1) % count;
        mesh.add_triangle(0, a, b);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Draws a textured circle (used for backdrop-blur approximations on round controls).
pub fn textured_circle(
    painter: &Painter,
    texture: egui::TextureId,
    rect: Rect,
    uv_rect: Rect,
    tint: Color32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let center = rect.center();
    let radius = rect.width().min(rect.height()) / 2.0;
    let segments = 24usize;
    let uv_for = |pos: Pos2| -> Pos2 {
        let u = (pos.x - rect.left()) / rect.width();
        let v = (pos.y - rect.top()) / rect.height();
        egui::pos2(
            uv_rect.left() + u * uv_rect.width(),
            uv_rect.top() + v * uv_rect.height(),
        )
    };
    let mut mesh = egui::Mesh {
        texture_id: texture,
        ..Default::default()
    };
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: uv_for(center),
        color: tint,
    });
    for index in 0..segments {
        let angle = std::f32::consts::TAU * (index as f32 / segments as f32);
        let pos = center + egui::vec2(angle.cos(), angle.sin()) * radius;
        mesh.vertices.push(egui::epaint::Vertex {
            pos,
            uv: uv_for(pos),
            color: tint,
        });
    }
    for index in 0..segments {
        let a = 1 + index as u32;
        let b = 1 + ((index + 1) % segments) as u32;
        mesh.add_triangle(0, a, b);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn push_arc(points: &mut Vec<Pos2>, cx: f32, cy: f32, start: f32, end: f32, r: f32) {
    let segments = 8usize;
    for index in 0..=segments {
        let t = index as f32 / segments as f32;
        let angle = start + (end - start) * t;
        points.push(egui::pos2(cx + angle.cos() * r, cy + angle.sin() * r));
    }
}

fn rounded_rect_boundary(rect: Rect, radius: f32, corners: [bool; 4]) -> Vec<Pos2> {
    let r = radius
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0);
    let mut points = Vec::new();
    if corners[3] && r > 0.5 {
        push_arc(
            &mut points,
            rect.left() + r,
            rect.bottom() - r,
            std::f32::consts::PI,
            std::f32::consts::FRAC_PI_2,
            r,
        );
    } else {
        points.push(rect.left_bottom());
    }
    if corners[2] && r > 0.5 {
        push_arc(
            &mut points,
            rect.right() - r,
            rect.bottom() - r,
            std::f32::consts::FRAC_PI_2,
            0.0,
            r,
        );
    } else {
        points.push(rect.right_bottom());
    }
    if corners[1] && r > 0.5 {
        push_arc(
            &mut points,
            rect.right() - r,
            rect.top() + r,
            0.0,
            -std::f32::consts::FRAC_PI_2,
            r,
        );
    } else {
        points.push(rect.right_top());
    }
    if corners[0] && r > 0.5 {
        push_arc(
            &mut points,
            rect.left() + r,
            rect.top() + r,
            -std::f32::consts::FRAC_PI_2,
            -std::f32::consts::PI,
            r,
        );
    } else {
        points.push(rect.left_top());
    }
    points
}

/// Projected rounded rectangle with a vertical gradient (used for 3D-tilted cards).
/// `corners` is `[nw, ne, se, sw]`.
pub fn projected_rounded_rect_corners(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    corners: [bool; 4],
    top_color: Color32,
    bottom_color: Color32,
    project: impl Fn(Pos2) -> Pos2,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let boundary = rounded_rect_boundary(rect, radius, corners);
    if boundary.len() < 3 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    let center = rect.center();
    mesh.colored_vertex(project(center), lerp_color(top_color, bottom_color, 0.5));
    for pos in &boundary {
        let t = ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
        mesh.colored_vertex(project(*pos), lerp_color(top_color, bottom_color, t));
    }
    let count = boundary.len() as u32;
    for index in 0..count {
        mesh.add_triangle(0, 1 + index, 1 + (index + 1) % count);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Projected rounded rectangle with a solid color.
pub fn projected_rounded_rect(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    color: Color32,
    project: impl Fn(Pos2) -> Pos2,
) {
    projected_rounded_rect_corners(
        painter,
        rect,
        radius,
        [true, true, true, true],
        color,
        color,
        project,
    );
}

/// Projected rounded rectangle outline.
pub fn projected_rounded_rect_stroke(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    color: Color32,
    width: f32,
    project: impl Fn(Pos2) -> Pos2,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let boundary = rounded_rect_boundary(rect, radius, [true, true, true, true]);
    if boundary.len() < 2 {
        return;
    }
    let mut points: Vec<Pos2> = boundary.iter().map(|pos| project(*pos)).collect();
    if let Some(first) = points.first().copied() {
        points.push(first);
    }
    painter.add(egui::Shape::line(points, Stroke::new(width, color)));
}

/// Projected textured circle (backdrop-blur approximation on tilted cards).
pub fn textured_circle_projected(
    painter: &Painter,
    texture: egui::TextureId,
    rect: Rect,
    uv_rect: Rect,
    tint: Color32,
    project: impl Fn(Pos2) -> Pos2,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let center = rect.center();
    let radius = rect.width().min(rect.height()) / 2.0;
    let segments = 24usize;
    let uv_for = |pos: Pos2| -> Pos2 {
        let u = (pos.x - rect.left()) / rect.width();
        let v = (pos.y - rect.top()) / rect.height();
        egui::pos2(
            uv_rect.left() + u * uv_rect.width(),
            uv_rect.top() + v * uv_rect.height(),
        )
    };
    let mut mesh = egui::Mesh {
        texture_id: texture,
        ..Default::default()
    };
    mesh.vertices.push(egui::epaint::Vertex {
        pos: project(center),
        uv: uv_for(center),
        color: tint,
    });
    for index in 0..segments {
        let angle = std::f32::consts::TAU * (index as f32 / segments as f32);
        let pos = center + egui::vec2(angle.cos(), angle.sin()) * radius;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: project(pos),
            uv: uv_for(pos),
            color: tint,
        });
    }
    for index in 0..segments {
        let a = 1 + index as u32;
        let b = 1 + ((index + 1) % segments) as u32;
        mesh.add_triangle(0, a, b);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Projected textured quad (icons on tilted cards).
pub fn projected_textured_quad(
    painter: &Painter,
    texture: egui::TextureId,
    rect: Rect,
    uv_rect: Rect,
    tint: Color32,
    project: impl Fn(Pos2) -> Pos2,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let corners = [
        (rect.left_top(), egui::pos2(uv_rect.left(), uv_rect.top())),
        (rect.right_top(), egui::pos2(uv_rect.right(), uv_rect.top())),
        (
            rect.right_bottom(),
            egui::pos2(uv_rect.right(), uv_rect.bottom()),
        ),
        (
            rect.left_bottom(),
            egui::pos2(uv_rect.left(), uv_rect.bottom()),
        ),
    ];
    let mut mesh = egui::Mesh {
        texture_id: texture,
        ..Default::default()
    };
    for (pos, uv) in corners {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: project(pos),
            uv,
            color: tint,
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(egui::Shape::mesh(mesh));
}

/// Draws a mirror reflection directly below `source_rect`, fading to transparent.
/// Uses the bottom `height / source_rect.height()` slice of the texture flipped vertically.
pub fn reflection_quad(
    painter: &Painter,
    texture: egui::TextureId,
    source_rect: Rect,
    height: f32,
    alpha_top: f32,
) {
    if height <= 0.0 || source_rect.height() <= 0.0 {
        return;
    }
    let rect = Rect::from_min_size(
        egui::pos2(source_rect.left(), source_rect.bottom()),
        egui::vec2(source_rect.width(), height),
    );
    let v_bottom = 1.0 - (height / source_rect.height()).clamp(0.0, 1.0);
    let top_color = Color32::from_white_alpha((alpha_top.clamp(0.0, 1.0) * 255.0) as u8);
    let bottom_color = Color32::from_white_alpha(0);

    let mut mesh = egui::Mesh {
        texture_id: texture,
        ..Default::default()
    };
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.left_top(),
        uv: egui::pos2(0.0, 1.0),
        color: top_color,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.right_top(),
        uv: egui::pos2(1.0, 1.0),
        color: top_color,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.right_bottom(),
        uv: egui::pos2(1.0, v_bottom),
        color: bottom_color,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.left_bottom(),
        uv: egui::pos2(0.0, v_bottom),
        color: bottom_color,
    });
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}
