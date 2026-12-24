use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_ui::fonts;
use comfy_ui::widgets;

use crate::samples::{make_image, seed_from_key, DEMO_PREFIX};
use crate::worker::WorkerRequest;
use crate::{PreviewTexture, PrototypeApp};

impl PrototypeApp {
    pub fn open_compare(&mut self, ctx: &Context) {
        let paths = self.selected_paths_sorted();
        if paths.len() != 2 {
            return;
        }
        self.compare_a_rel = paths[0].clone();
        self.compare_b_rel = paths[1].clone();
        self.compare_open = true;
        self.compare_slider = 0.5;
        self.compare_a = None;
        self.compare_b = None;
        self.compare_pending.clear();
        self.ensure_compare_previews(ctx);
        ctx.request_repaint();
    }

    pub fn close_compare(&mut self) {
        self.compare_open = false;
        self.compare_a = None;
        self.compare_b = None;
        self.compare_pending.clear();
    }

    fn compare_texture_loaded(&self, rel_path: &str) -> bool {
        self.compare_a
            .as_ref()
            .map(|preview| preview.rel_path == rel_path)
            .unwrap_or(false)
            || self
                .compare_b
                .as_ref()
                .map(|preview| preview.rel_path == rel_path)
                .unwrap_or(false)
    }

    fn ensure_compare_previews(&mut self, ctx: &Context) {
        if !self.compare_open {
            return;
        }
        let rels = [self.compare_a_rel.clone(), self.compare_b_rel.clone()];
        for rel_path in rels {
            if rel_path.is_empty()
                || self.compare_texture_loaded(&rel_path)
                || self.preview_failed.contains(&rel_path)
                || self.compare_pending.contains(&rel_path)
            {
                continue;
            }
            if rel_path.starts_with(DEMO_PREFIX) {
                let seed = seed_from_key(&rel_path);
                let image = make_image(720, 960, seed);
                let handle = ctx.load_texture(
                    format!("compare:{rel_path}"),
                    image,
                    egui::TextureOptions::LINEAR,
                );
                let preview = PreviewTexture {
                    rel_path: rel_path.clone(),
                    handle,
                };
                if self.compare_a_rel == rel_path {
                    self.compare_a = Some(preview);
                } else {
                    self.compare_b = Some(preview);
                }
                continue;
            }
            let Some(root) = self.root_dir.clone() else {
                continue;
            };
            let Some(tx) = self.worker_tx.clone() else {
                continue;
            };
            let _ = tx.send(WorkerRequest::LoadPreview {
                root_dir: root,
                rel_path: rel_path.clone(),
            });
            self.compare_pending.insert(rel_path);
        }
    }

    fn image_name_for_rel(&self, rel_path: &str) -> String {
        self.all_items
            .iter()
            .find(|item| item.rel_path == rel_path)
            .map(|item| item.name.clone())
            .unwrap_or_else(|| rel_path.rsplit('/').next().unwrap_or(rel_path).to_owned())
    }

    fn paint_compare_pill(
        painter: &egui::Painter,
        left: f32,
        center_y: f32,
        name: &str,
        dot_color: Color32,
        dot_after: bool,
    ) -> f32 {
        let galley = widgets::single_line(
            painter,
            name,
            fonts::regular(12.5),
            Color32::from_white_alpha(230),
            280.0,
        );
        let width = 12.0 + 10.0 + 8.0 + galley.size().x + 12.0;
        let rect = Rect::from_min_size(egui::pos2(left, center_y - 16.0), Vec2::new(width, 32.0));
        widgets::fill_rounded(painter, rect, 8.0, Color32::from_black_alpha(153));
        widgets::stroke_rounded(painter, rect, 8.0, Color32::from_white_alpha(26), 1.0);
        let dot_center = if dot_after {
            egui::pos2(rect.right() - 12.0 - 5.0, rect.center().y)
        } else {
            egui::pos2(rect.left() + 12.0 + 5.0, rect.center().y)
        };
        painter.circle_filled(dot_center, 5.0, dot_color);
        let text_left = if dot_after {
            rect.left() + 12.0
        } else {
            rect.left() + 12.0 + 10.0 + 8.0
        };
        painter.galley(
            egui::pos2(text_left, rect.center().y - galley.size().y / 2.0),
            galley,
            Color32::from_white_alpha(230),
        );
        width
    }

    pub fn draw_compare(&mut self, ctx: &Context, ui: &mut Ui) {
        if !self.compare_open {
            return;
        }
        if self.compare_a_rel.is_empty() || self.compare_b_rel.is_empty() {
            self.close_compare();
            return;
        }
        self.ensure_compare_previews(ctx);
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.close_compare();
            return;
        }
        let full = ctx.content_rect();
        let painter = ui.painter().with_clip_rect(full);
        painter.rect_filled(full, 0.0, Color32::BLACK);

        let name_a = self.image_name_for_rel(&self.compare_a_rel);
        let name_b = self.image_name_for_rel(&self.compare_b_rel);
        let close_rect = Rect::from_min_size(
            egui::pos2(full.right() - 16.0 - 36.0, full.top() + 16.0),
            Vec2::splat(36.0),
        );
        let close_response = ui.interact(close_rect, Id::unique("compare-close"), Sense::click());
        if close_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            widgets::fill_rounded(&painter, close_rect, 18.0, Color32::from_white_alpha(30));
        } else {
            widgets::fill_rounded(&painter, close_rect, 18.0, Color32::from_white_alpha(18));
        }
        self.paint_icon(
            ctx,
            &painter,
            "X",
            Rect::from_center_size(close_rect.center(), Vec2::splat(18.0)),
            Color32::from_white_alpha(235),
        );
        if close_response.clicked() {
            self.close_compare();
            return;
        }
        let top_center_y = full.top() + 16.0 + 16.0;
        Self::paint_compare_pill(
            &painter,
            full.left() + 16.0,
            top_center_y,
            &name_a,
            Color32::from_rgb(59, 130, 246),
            false,
        );
        let pill_b_width = {
            let galley = widgets::single_line(
                &painter,
                &name_b,
                fonts::regular(12.5),
                Color32::from_white_alpha(230),
                280.0,
            );
            12.0 + 10.0 + 8.0 + galley.size().x + 12.0
        };
        let pill_b_left = close_rect.left() - 12.0 - pill_b_width;
        Self::paint_compare_pill(
            &painter,
            pill_b_left,
            top_center_y,
            &name_b,
            Color32::from_rgb(236, 72, 153),
            true,
        );

        let area_rect = Rect::from_min_max(
            egui::pos2(full.left() + 48.0, full.top() + 64.0 + 8.0),
            egui::pos2(full.right() - 48.0, full.bottom() - 48.0),
        );
        let tex_a = self
            .compare_a
            .as_ref()
            .filter(|preview| preview.rel_path == self.compare_a_rel)
            .map(|preview| (preview.handle.id(), preview.handle.resolution_vec2()));
        let tex_b = self
            .compare_b
            .as_ref()
            .filter(|preview| preview.rel_path == self.compare_b_rel)
            .map(|preview| (preview.handle.id(), preview.handle.resolution_vec2()));
        let aspect = tex_b
            .map(|(_, size)| size.x / size.y.max(1.0))
            .or_else(|| tex_a.map(|(_, size)| size.x / size.y.max(1.0)))
            .or_else(|| {
                self.all_items
                    .iter()
                    .find(|item| {
                        item.rel_path == self.compare_a_rel || item.rel_path == self.compare_b_rel
                    })
                    .map(|item| {
                        if item.width > 0 && item.height > 0 {
                            item.width as f32 / item.height as f32
                        } else {
                            0.75
                        }
                    })
            })
            .unwrap_or(0.75)
            .max(0.05);
        let mut image_w = area_rect.width();
        let mut image_h = image_w / aspect;
        if image_h > area_rect.height() {
            image_h = area_rect.height();
            image_w = image_h * aspect;
        }
        let image_rect = Rect::from_center_size(area_rect.center(), Vec2::new(image_w, image_h));
        widgets::soft_shadow(&painter, image_rect, 18.0, 0.6);

        if let Some((texture_id, texture_size)) = tex_b {
            ui.scope_builder(egui::UiBuilder::new().max_rect(image_rect), |image_ui| {
                image_ui.set_clip_rect(image_rect);
                egui::Image::new((texture_id, texture_size))
                    .fit_to_exact_size(image_rect.size())
                    .paint_at(image_ui, image_rect);
            });
        } else {
            widgets::fill_rounded(&painter, image_rect, 8.0, Color32::from_gray(24));
            let message = if self.preview_failed.contains(&self.compare_b_rel) {
                "预览加载失败"
            } else {
                "正在加载预览…"
            };
            painter.text(
                image_rect.center(),
                Align2::CENTER_CENTER,
                message,
                fonts::regular(13.0),
                Color32::from_white_alpha(160),
            );
        }

        let split_x = image_rect.left() + image_rect.width() * self.compare_slider;
        if let Some((texture_id, texture_size)) = tex_a {
            let clip = Rect::from_min_max(image_rect.min, egui::pos2(split_x, image_rect.bottom()));
            if clip.width() > 0.5 {
                ui.scope_builder(egui::UiBuilder::new().max_rect(clip), |image_ui| {
                    image_ui.set_clip_rect(clip);
                    egui::Image::new((texture_id, texture_size))
                        .fit_to_exact_size(image_rect.size())
                        .paint_at(image_ui, image_rect);
                });
            }
        }

        let slider_response = ui.interact(
            image_rect,
            Id::unique("compare-slider-area"),
            Sense::click_and_drag(),
        );
        if slider_response.hovered() || slider_response.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if slider_response.dragged() || slider_response.clicked() {
            if let Some(pointer) = slider_response.interact_pointer_pos() {
                self.compare_slider =
                    ((pointer.x - image_rect.left()) / image_rect.width().max(1.0)).clamp(0.0, 1.0);
            }
        }
        let split_x = image_rect.left() + image_rect.width() * self.compare_slider;
        painter.line_segment(
            [
                egui::pos2(split_x, image_rect.top()),
                egui::pos2(split_x, image_rect.bottom()),
            ],
            Stroke::new(2.0, Color32::WHITE),
        );
        let handle_center = egui::pos2(split_x, image_rect.center().y);
        let handle_radius = if slider_response.dragged() {
            18.0
        } else {
            16.0
        };
        painter.circle_filled(
            handle_center + Vec2::new(0.0, 2.0),
            handle_radius,
            Color32::from_black_alpha(70),
        );
        painter.circle_filled(handle_center, handle_radius, Color32::WHITE);
        self.paint_icon(
            ctx,
            &painter,
            "ArrowLeftRight",
            Rect::from_center_size(handle_center, Vec2::splat(16.0)),
            Color32::from_rgb(31, 41, 55),
        );
    }
}
