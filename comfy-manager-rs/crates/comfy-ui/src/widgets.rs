use egui::{Color32, CornerRadius, FontId, Painter, Rect, Stroke, StrokeKind};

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
