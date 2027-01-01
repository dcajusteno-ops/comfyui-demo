use egui::{Align2, Color32, Context, CornerRadius, Id, Key, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::gallery::{image_date_key, GalleryImage};
use comfy_core::types::Tag;
use comfy_ui::fonts;
use comfy_ui::widgets;

use crate::proto_common::{cover_uv, parse_tag_color};
use crate::samples::{accent_for, make_image, seed_from_key, DEMO_PREFIX};
use crate::worker::WorkerRequest;
use crate::{GateScreen, LightboxOverviewMode, PreviewTexture, PromptEditorTab, PrototypeApp};

impl PrototypeApp {
    fn ensure_preview(&mut self, ctx: &Context) {
        let Some(item) = self.current_lightbox_display() else {
            return;
        };
        self.ensure_preview_for(ctx, &item.rel_path);
    }

    pub(crate) fn ensure_preview_for(&mut self, ctx: &Context, rel_path: &str) {
        if let Some(preview) = &self.preview {
            if preview.rel_path == rel_path {
                return;
            }
        }
        if self.preview_failed.contains(rel_path) {
            self.preview = None;
            return;
        }
        if rel_path.starts_with(DEMO_PREFIX) {
            let seed = seed_from_key(rel_path);
            let image = make_image(720, 960, seed);
            let handle = ctx.load_texture(
                format!("preview:{rel_path}"),
                image,
                egui::TextureOptions::LINEAR,
            );
            self.preview = Some(PreviewTexture {
                rel_path: rel_path.to_owned(),
                handle,
            });
            return;
        }
        // Release the previous preview texture before requesting the next one.
        self.preview = None;
        if self.preview_request.as_deref() == Some(rel_path) {
            return;
        }
        let (Some(root), Some(tx)) = (&self.root_dir, &self.worker_tx) else {
            return;
        };
        let _ = tx.send(WorkerRequest::LoadPreview {
            root_dir: root.clone(),
            rel_path: rel_path.to_owned(),
        });
        self.preview_request = Some(rel_path.to_owned());
    }

    fn reset_lightbox_zoom(&mut self) {
        self.lightbox_zoom = 1.0;
        self.lightbox_zoom_offset = Vec2::ZERO;
        self.lightbox_zoom_dragging = false;
    }

    fn lightbox_step(&mut self, delta: isize) {
        let len = self.lightbox_items.len();
        if len == 0 {
            return;
        }
        let current = self.lightbox_index as isize;
        let next = (current + delta).clamp(0, len as isize - 1) as usize;
        if next == self.lightbox_index {
            return;
        }
        self.lightbox_index = next;
        self.lightbox_stack_index = 0;
        self.reset_lightbox_zoom();
        self.lightbox_panel_scroll = 0.0;
        self.lightbox_panel_max_scroll = 0.0;
        self.lightbox_tags_open = false;
        self.lightbox_prompt_debug_expanded = false;
        self.lightbox_text_scroll.clear();
        self.lightbox_inner_rects.clear();
        self.preview = None;
        self.preview_request = None;
    }

    fn lightbox_stack_step(&mut self, delta: isize) {
        let Some(primary) = self.lightbox_items.get(self.lightbox_index) else {
            return;
        };
        let total = 1 + primary.stack_children.len();
        if total <= 1 {
            return;
        }
        let current = self.lightbox_stack_index.min(total - 1) as isize;
        self.lightbox_stack_index = (current + delta).rem_euclid(total as isize) as usize;
        self.reset_lightbox_zoom();
        self.lightbox_panel_scroll = 0.0;
        self.lightbox_panel_max_scroll = 0.0;
        self.lightbox_tags_open = false;
        self.lightbox_prompt_debug_expanded = false;
        self.lightbox_text_scroll.clear();
        self.lightbox_inner_rects.clear();
        self.preview = None;
        self.preview_request = None;
    }

    pub fn draw_lightbox(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        if self.lightbox_items.is_empty() {
            self.gate = self.lightbox_return;
            return;
        }
        let modal_open = self.modal.is_some() || self.prompt_template_dialog_open;
        if !modal_open && ctx.input(|input| input.key_pressed(Key::Escape)) {
            if self.lightbox_tags_open {
                self.lightbox_tags_open = false;
                return;
            }
            if self.lightbox_overview_open {
                self.lightbox_overview_open = false;
                return;
            }
            self.flush_lightbox_note();
            self.gate = self.lightbox_return;
            self.preview = None;
            return;
        }
        if !modal_open && ctx.input(|input| input.key_pressed(Key::Space)) {
            self.lightbox_overview_open = !self.lightbox_overview_open;
            self.lightbox_overview_scroll = 0.0;
            self.lightbox_tags_open = false;
        }
        if !modal_open && ctx.input(|input| input.key_pressed(Key::ArrowRight)) {
            self.lightbox_step(1);
        }
        if !modal_open && ctx.input(|input| input.key_pressed(Key::ArrowLeft)) {
            self.lightbox_step(-1);
        }
        if !modal_open && ctx.input(|input| input.key_pressed(Key::ArrowUp)) {
            self.lightbox_stack_step(-1);
        }
        if !modal_open && ctx.input(|input| input.key_pressed(Key::ArrowDown)) {
            self.lightbox_stack_step(1);
        }
        if !modal_open && ctx.input(|input| input.key_pressed(Key::Num0) && input.modifiers.ctrl) {
            self.reset_lightbox_zoom();
        }
        self.lightbox_index = self.lightbox_index.min(self.lightbox_items.len() - 1);
        self.ensure_preview(ctx);

        let item: GalleryImage = self
            .current_lightbox_display()
            .unwrap_or_else(|| self.lightbox_items[self.lightbox_index].clone());
        let detail = self.metadata_details.get(&item.rel_path).cloned();
        self.ensure_details(&item.rel_path);

        if self.note_draft_rel != item.rel_path {
            if !self.note_draft_rel.is_empty() {
                let previous_rel = self.note_draft_rel.clone();
                let previous_text = self.note_draft.clone();
                let stored = self.notes.get(&previous_rel).cloned().unwrap_or_default();
                if previous_text != stored {
                    self.save_lightbox_note(&previous_rel, &previous_text);
                }
            }
            self.note_draft_rel = item.rel_path.clone();
            self.note_draft = self.notes.get(&item.rel_path).cloned().unwrap_or_default();
        }

        let panel_w = 360.0;
        let panel_right = area.right() - 32.0;
        let panel_left = panel_right - panel_w;
        let viewer_right = (panel_left - 16.0).max(area.left() + 320.0);
        let viewer_rect = Rect::from_min_max(area.min, egui::pos2(viewer_right, area.bottom()));
        let show_filmstrip = self.lightbox_items.len() > 1;
        let mut overview_just_opened = false;
        let filmstrip_h = if show_filmstrip { 56.0 } else { 0.0 };
        let filmstrip_rect = Rect::from_min_max(
            egui::pos2(area.left(), area.bottom() - filmstrip_h),
            egui::pos2(viewer_right, area.bottom()),
        );
        let stage_rect = Rect::from_min_max(
            viewer_rect.min,
            egui::pos2(viewer_right, area.bottom() - filmstrip_h),
        );
        let panel_rect = Rect::from_min_max(
            egui::pos2(panel_left, area.top() + 90.0),
            egui::pos2(panel_right, area.bottom() - 40.0),
        );

        let strip_track_left = area.left() + 48.0;
        let strip_track_right = viewer_right - 84.0;
        let strip_capacity =
            (((strip_track_right - strip_track_left + 6.0) / 46.0).floor() as usize).clamp(1, 25);
        let (strip_start, strip_end) = self.lightbox_strip_range(strip_capacity);
        let strip_items: Vec<GalleryImage> = if show_filmstrip {
            self.lightbox_items[strip_start..strip_end].to_vec()
        } else {
            Vec::new()
        };
        for strip_item in &strip_items {
            self.request_thumb(ctx, &strip_item.rel_path);
        }
        for rel_path in self.lightbox_stack_visible_rels() {
            self.request_thumb(ctx, &rel_path);
        }

        let accent = self
            .thumb_accents
            .get(&item.rel_path)
            .copied()
            .map(glow_color)
            .unwrap_or_else(|| accent_for(seed_from_key(&item.rel_path)));
        let meta_positive = detail
            .as_ref()
            .map(|value| value.positive.clone())
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| item.prompt.clone());
        let meta_negative = detail
            .as_ref()
            .map(|value| value.negative.clone())
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| item.negative.clone());
        let has_metadata = detail
            .as_ref()
            .map(|value| value.has_metadata)
            .unwrap_or(item.has_metadata)
            || !meta_positive.trim().is_empty()
            || !meta_negative.trim().is_empty()
            || detail
                .as_ref()
                .map(|value| {
                    !value.prompt.trim().is_empty()
                        || !value.workflow.trim().is_empty()
                        || !value.extra_fields.is_empty()
                })
                .unwrap_or(false);

        let painter = ui.painter().with_clip_rect(area);
        painter.rect_filled(area, 0.0, Color32::from_rgb(5, 5, 7));
        self.request_thumb(ctx, &item.rel_path);
        if let Some(handle) = self.thumbs.get(&item.rel_path) {
            let id = handle.id();
            let size = handle.resolution_vec2();
            let uv = cover_uv(size, area.size());
            painter.image(id, area, uv, Color32::from_white_alpha(102));
        }
        painter.rect_filled(area, 0.0, Color32::from_black_alpha(102));
        widgets::radial_glow(
            &painter,
            egui::pos2(viewer_rect.center().x, area.top() + area.height() * 0.42),
            viewer_rect.width() * 0.55,
            accent,
            0.30,
        );
        widgets::radial_glow(
            &painter,
            egui::pos2(
                viewer_rect.center().x - 220.0,
                area.top() + area.height() * 0.62,
            ),
            viewer_rect.width() * 0.28,
            accent,
            0.16,
        );

        let mut blocked = self.lightbox_tags_open || self.lightbox_overview_open || modal_open;
        let assigned: Vec<String> = self
            .image_tags
            .get(&item.rel_path)
            .cloned()
            .unwrap_or_default();
        let tag_list: Vec<Tag> = self.tags.clone();
        let favorite = self.is_favorite(&item.rel_path);

        let toolbar_icons = [
            ("Tags", "标签管理"),
            ("FileImage", "打开文件位置"),
            ("FolderOpen", "收藏分组"),
            ("Trash2", "删除图片"),
            ("Heart", "收藏"),
            ("Download", "下载"),
            ("Sparkles", "提示词提示器"),
            ("X", "关闭"),
        ];
        let mut toolbar_action: Option<&str> = None;
        let mut tags_rect = Rect::NOTHING;
        for (icon_index, (icon, tip)) in toolbar_icons.iter().enumerate() {
            let center = egui::pos2(
                area.right() - 52.0 - (toolbar_icons.len() - 1 - icon_index) as f32 * 52.0,
                area.top() + 44.0,
            );
            let button_rect = Rect::from_center_size(center, Vec2::splat(40.0));
            if *icon == "Tags" {
                tags_rect = button_rect;
            }
            let response = if blocked {
                None
            } else {
                Some(ui.interact(
                    button_rect,
                    Id::unique(("lightbox-tool", *icon)),
                    Sense::click(),
                ))
            };
            let hovered = response
                .as_ref()
                .map(|value| value.hovered())
                .unwrap_or(false);
            if hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                widgets::fill_rounded(&painter, button_rect, 20.0, Color32::from_white_alpha(26));
            }
            let color = if *icon == "Heart" && favorite {
                Color32::from_rgb(248, 113, 113)
            } else if hovered {
                Color32::WHITE
            } else {
                Color32::from_white_alpha(178)
            };
            self.paint_icon(
                ctx,
                &painter,
                icon,
                Rect::from_center_size(center, Vec2::splat(24.0)),
                color,
            );
            if *icon == "Tags" && !assigned.is_empty() {
                let badge = Rect::from_center_size(
                    egui::pos2(center.x + 13.0, center.y - 13.0),
                    Vec2::splat(16.0),
                );
                widgets::fill_rounded(&painter, badge, 8.0, Color32::from_rgb(59, 130, 246));
                painter.text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    assigned.len().to_string(),
                    fonts::bold(10.0),
                    Color32::WHITE,
                );
            }
            if let Some(response) = response {
                if response.clicked() {
                    toolbar_action = Some(icon);
                }
                response.on_hover_text(*tip);
            }
        }
        if let Some(action) = toolbar_action {
            match action {
                "Tags" => {
                    self.lightbox_tags_open = !self.lightbox_tags_open;
                    blocked = self.lightbox_tags_open || self.lightbox_overview_open;
                }
                "FileImage" => self.open_image_location(&item.rel_path),
                "FolderOpen" => self.open_favorite_groups_modal(&item.rel_path, &item.name),
                "Trash2" => {
                    self.modal = Some(crate::Modal::ConfirmDelete {
                        rel_path: item.rel_path.clone(),
                        name: item.name.clone(),
                    });
                }
                "Heart" => {
                    self.toggle_favorite(&item.rel_path);
                    self.refresh_page(ctx);
                }
                "Download" => self.download_lightbox_item(&item),
                "Sparkles" => {
                    if !meta_positive.trim().is_empty() {
                        self.prompt_positive = meta_positive.clone();
                    }
                    if !meta_negative.trim().is_empty() {
                        self.prompt_negative = meta_negative.clone();
                    }
                    self.prompt_editor = PromptEditorTab::Positive;
                    self.prompt_source_path = item.rel_path.clone();
                    self.prompt_context_label = item.name.clone();
                    self.prompt_context_pending = true;
                    self.flush_lightbox_note();
                    self.gate = GateScreen::Prompt;
                    self.preview = None;
                    return;
                }
                "X" => {
                    self.flush_lightbox_note();
                    self.gate = self.lightbox_return;
                    self.preview = None;
                    return;
                }
                _ => {}
            }
        }

        let max_w = (viewer_rect.width() - 192.0).max(120.0);
        let max_h = (area.height() - 120.0).max(120.0);
        let (natural_w, natural_h) = if item.width > 0 && item.height > 0 {
            (item.width as f32, item.height as f32)
        } else if let Some(preview) = &self.preview {
            let size = preview.handle.resolution_vec2();
            (size.x.max(1.0), size.y.max(1.0))
        } else {
            (720.0, 960.0)
        };
        let fit = (max_w / natural_w).min(max_h / natural_h).min(1.0);
        let image_w = natural_w * fit;
        let image_h = natural_h * fit;
        let parallax = if self.lightbox_zoom > 1.0 {
            Vec2::ZERO
        } else if let Some(pointer) = ctx.pointer_hover_pos() {
            let screen = ctx.content_rect();
            let nx = (pointer.x / screen.width().max(1.0) - 0.5) * 2.0;
            let ny = (pointer.y / screen.height().max(1.0) - 0.5) * 2.0;
            Vec2::new(nx * 6.0, ny * 6.0)
        } else {
            Vec2::ZERO
        };
        let image_center = viewer_rect.center() + parallax;
        let image_rect = Rect::from_center_size(image_center, Vec2::new(image_w, image_h));

        let name_galley = widgets::single_line(
            &painter,
            &item.name,
            fonts::bold(16.0),
            Color32::from_white_alpha(230),
            416.0,
        );
        let info_w = (name_galley.size().x + 32.0).clamp(220.0, 448.0);
        let info_h = 101.0;
        let info_rect = Rect::from_min_size(
            egui::pos2(area.left() + 32.0, area.bottom() - 72.0 - info_h),
            Vec2::new(info_w, info_h),
        );
        let stack_hover_rect = if self
            .lightbox_items
            .get(self.lightbox_index)
            .map(|primary| primary.is_stack_primary && primary.stack_count > 1)
            .unwrap_or(false)
        {
            Rect::from_center_size(
                egui::pos2(viewer_rect.center().x, area.bottom() - 72.0 - 44.0),
                Vec2::new(420.0, 120.0),
            )
        } else {
            Rect::NOTHING
        };
        let hud_rect = Rect::from_min_size(
            egui::pos2(area.left() + 16.0, area.top() + 16.0),
            Vec2::new(240.0, 300.0),
        );

        let pointer_pos = ctx.pointer_hover_pos();
        let over_stage = pointer_pos
            .map(|pointer| {
                stage_rect.contains(pointer)
                    && !info_rect.contains(pointer)
                    && !stack_hover_rect.contains(pointer)
                    && !hud_rect.contains(pointer)
                    && !filmstrip_rect.contains(pointer)
            })
            .unwrap_or(false);
        if !blocked && !self.lightbox_overview_open && over_stage {
            let factor = ctx.input(|input| {
                let mut factor = 1.0_f32;
                for event in &input.raw.events {
                    if let egui::Event::MouseWheel { delta, .. } = event {
                        if delta.y > 0.0 {
                            factor *= 1.1;
                        } else if delta.y < 0.0 {
                            factor /= 1.1;
                        }
                    }
                }
                factor
            });
            if (factor - 1.0).abs() > f32::EPSILON {
                self.lightbox_zoom = (self.lightbox_zoom * factor).clamp(0.5, 10.0);
                if self.lightbox_zoom <= 1.0 {
                    self.lightbox_zoom_offset = Vec2::ZERO;
                }
            }
        }
        let primary_down = ctx.input(|input| input.pointer.primary_down());
        if !blocked && self.lightbox_zoom > 1.0 && primary_down && over_stage {
            let delta = ctx.input(|input| input.pointer.delta());
            if delta != Vec2::ZERO {
                self.lightbox_zoom_offset += delta;
            }
            self.lightbox_zoom_dragging = true;
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        } else {
            self.lightbox_zoom_dragging = false;
            if !blocked && self.lightbox_zoom > 1.0 && over_stage {
                ctx.set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
        if self.lightbox_develop_rel != item.rel_path {
            self.lightbox_develop_rel = item.rel_path.clone();
            self.lightbox_develop_start = Some(std::time::Instant::now());
        }
        let develop_t = if self.capture.is_some() {
            1.0
        } else {
            self.lightbox_develop_start
                .map(|start| (start.elapsed().as_secs_f32() / 0.55).clamp(0.0, 1.0))
                .unwrap_or(1.0)
        };
        if develop_t < 1.0 {
            ctx.request_repaint();
        }
        let develop_scale = if self.lightbox_zoom <= 1.0 && self.lightbox_zoom_offset == Vec2::ZERO
        {
            1.0 + 0.04 * (1.0 - develop_t)
        } else {
            1.0
        };
        let develop_alpha = (255.0 * develop_t) as u8;
        let draw_rect = Rect::from_center_size(
            image_center + self.lightbox_zoom_offset,
            Vec2::new(image_w, image_h) * self.lightbox_zoom * develop_scale,
        );
        let preview_texture = self
            .preview
            .as_ref()
            .filter(|preview| preview.rel_path == item.rel_path)
            .map(|preview| (preview.handle.id(), preview.handle.resolution_vec2()));
        let thumb_texture = self
            .thumbs
            .get(&item.rel_path)
            .map(|handle| (handle.id(), handle.resolution_vec2()));

        if let Some((texture_id, texture_size)) = preview_texture {
            if (self.lightbox_zoom - 1.0).abs() < 0.001 && self.lightbox_zoom_offset == Vec2::ZERO {
                widgets::soft_shadow(&painter, draw_rect, 4.0, 0.9);
            }
            let clip_rect = draw_rect.intersect(viewer_rect);
            ui.scope_builder(egui::UiBuilder::new().max_rect(clip_rect), |image_ui| {
                image_ui.set_clip_rect(clip_rect);
                egui::Image::new((texture_id, texture_size))
                    .corner_radius(CornerRadius::same(4))
                    .tint(Color32::from_white_alpha(develop_alpha))
                    .fit_to_exact_size(draw_rect.size())
                    .paint_at(image_ui, draw_rect);
            });
            if develop_t >= 0.99
                && (self.lightbox_zoom - 1.0).abs() < 0.001
                && self.lightbox_zoom_offset == Vec2::ZERO
            {
                let reflection_painter = painter.with_clip_rect(viewer_rect);
                widgets::reflection_quad(&reflection_painter, texture_id, draw_rect, 88.0, 0.30);
            }
        } else {
            widgets::soft_shadow(&painter, image_rect, 4.0, 0.9);
            widgets::fill_rounded(&painter, image_rect, 4.0, Color32::from_rgb(22, 22, 26));
            if let Some((texture_id, texture_size)) = thumb_texture {
                let clip_rect = draw_rect.intersect(viewer_rect);
                ui.scope_builder(egui::UiBuilder::new().max_rect(clip_rect), |image_ui| {
                    image_ui.set_clip_rect(clip_rect);
                    egui::Image::new((texture_id, texture_size))
                        .corner_radius(CornerRadius::same(4))
                        .tint(Color32::from_white_alpha(develop_alpha))
                        .fit_to_exact_size(draw_rect.size())
                        .paint_at(image_ui, draw_rect);
                });
            } else {
                self.paint_icon(
                    ctx,
                    &painter,
                    "ImageIcon",
                    Rect::from_center_size(image_rect.center(), Vec2::splat(44.0)),
                    Color32::from_gray(90),
                );
            }
            let loading_text = if self.preview_failed.contains(&item.rel_path) {
                "预览生成失败"
            } else {
                "正在生成预览…"
            };
            let badge = Rect::from_center_size(
                egui::pos2(viewer_rect.center().x, area.top() + 32.0),
                Vec2::new(148.0, 30.0),
            );
            widgets::fill_rounded(&painter, badge, 15.0, Color32::from_black_alpha(140));
            widgets::stroke_rounded(&painter, badge, 15.0, Color32::from_white_alpha(26), 1.0);
            if !self.preview_failed.contains(&item.rel_path) {
                self.paint_icon(
                    ctx,
                    &painter,
                    "Loader2",
                    Rect::from_center_size(
                        egui::pos2(badge.left() + 20.0, badge.center().y),
                        Vec2::splat(16.0),
                    ),
                    Color32::from_white_alpha(204),
                );
            }
            painter.text(
                egui::pos2(badge.center().x + 8.0, badge.center().y),
                Align2::CENTER_CENTER,
                loading_text,
                fonts::regular(13.0),
                Color32::from_white_alpha(217),
            );
        }

        let can_prev = self.lightbox_index > 0;
        let can_next = self.lightbox_index + 1 < self.lightbox_items.len();
        if !blocked && !self.lightbox_overview_open {
            let arrow_y = viewer_rect.center().y;
            for (show, center_x, icon, id, delta) in [
                (
                    can_prev,
                    viewer_rect.left() + 56.0,
                    "ChevronLeft",
                    "lightbox-prev",
                    -1isize,
                ),
                (
                    can_next,
                    viewer_rect.right() - 56.0,
                    "ChevronRight",
                    "lightbox-next",
                    1isize,
                ),
            ] {
                if !show {
                    continue;
                }
                let arrow_rect =
                    Rect::from_center_size(egui::pos2(center_x, arrow_y), Vec2::splat(48.0));
                let response = ui.interact(arrow_rect, Id::unique(id), Sense::click());
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    widgets::fill_rounded(
                        &painter,
                        arrow_rect,
                        24.0,
                        Color32::from_white_alpha(51),
                    );
                } else {
                    widgets::fill_rounded(
                        &painter,
                        arrow_rect,
                        24.0,
                        Color32::from_white_alpha(26),
                    );
                }
                self.paint_icon(
                    ctx,
                    &painter,
                    icon,
                    Rect::from_center_size(arrow_rect.center(), Vec2::splat(32.0)),
                    Color32::from_white_alpha(242),
                );
                if response.clicked() {
                    self.lightbox_step(delta);
                }
            }
        }

        let hud_toggle_rect = Rect::from_min_size(
            egui::pos2(area.left() + 16.0, area.top() + 16.0),
            Vec2::splat(32.0),
        );
        let hud_toggle_response = if blocked {
            None
        } else {
            Some(ui.interact(
                hud_toggle_rect,
                Id::unique("lightbox-hud-toggle"),
                Sense::click(),
            ))
        };
        if hud_toggle_response
            .as_ref()
            .map(|response| response.hovered())
            .unwrap_or(false)
        {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            widgets::fill_rounded(
                &painter,
                hud_toggle_rect,
                16.0,
                Color32::from_white_alpha(38),
            );
        }
        widgets::fill_rounded(
            &painter,
            hud_toggle_rect,
            16.0,
            Color32::from_black_alpha(178),
        );
        widgets::stroke_rounded(
            &painter,
            hud_toggle_rect,
            16.0,
            Color32::from_white_alpha(38),
            1.0,
        );
        self.paint_icon(
            ctx,
            &painter,
            "Sparkles",
            Rect::from_center_size(hud_toggle_rect.center(), Vec2::splat(16.0)),
            if self.lightbox_hud_visible {
                Color32::from_rgb(147, 197, 253)
            } else {
                Color32::from_white_alpha(204)
            },
        );
        if hud_toggle_response
            .as_ref()
            .map(|response| response.clicked())
            .unwrap_or(false)
        {
            self.lightbox_hud_visible = !self.lightbox_hud_visible;
        }
        if self.lightbox_hud_visible {
            let model = detail
                .as_ref()
                .map(|value| value.model.clone())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| item.model.clone());
            let loras = detail
                .as_ref()
                .map(|value| value.loras.clone())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| item.loras.clone());
            let sampler = detail
                .as_ref()
                .map(|value| value.sampler.clone())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| item.sampler.clone());
            let mut chips: Vec<(&str, String)> = Vec::new();
            if !model.trim().is_empty() {
                chips.push(("模型", model));
            }
            if !loras.is_empty() {
                chips.push(("LoRA", loras.join(", ")));
            }
            if !sampler.trim().is_empty() {
                chips.push(("采样器", sampler));
            }
            if let Some(detail) = &detail {
                if !detail.scheduler.trim().is_empty() {
                    chips.push(("调度器", detail.scheduler.clone()));
                }
                if !detail.seed.trim().is_empty() {
                    chips.push(("Seed", detail.seed.clone()));
                }
                if !detail.steps.trim().is_empty() {
                    chips.push(("Steps", detail.steps.clone()));
                }
                if !detail.cfg.trim().is_empty() {
                    chips.push(("CFG", detail.cfg.clone()));
                }
            }
            let mut chip_y = area.top() + 56.0;
            let hud_max_w = (image_rect.left() - 8.0 - (area.left() + 16.0)).clamp(120.0, 220.0);
            for (label, value) in &chips {
                let label_galley = widgets::single_line(
                    &painter,
                    label,
                    fonts::regular(11.0),
                    Color32::from_white_alpha(178),
                    80.0,
                );
                let value_max = (hud_max_w - 16.0 - label_galley.size().x - 6.0).max(24.0);
                let value_galley = widgets::single_line(
                    &painter,
                    value,
                    fonts::mono(11.0),
                    Color32::from_white_alpha(242),
                    value_max,
                );
                let chip_w = (label_galley.size().x + 6.0 + value_galley.size().x + 16.0)
                    .clamp(48.0, hud_max_w);
                let chip_rect = Rect::from_min_size(
                    egui::pos2(area.left() + 16.0, chip_y),
                    Vec2::new(chip_w, 24.0),
                );
                widgets::fill_rounded(&painter, chip_rect, 6.0, Color32::from_black_alpha(191));
                widgets::stroke_rounded(
                    &painter,
                    chip_rect,
                    6.0,
                    Color32::from_white_alpha(26),
                    1.0,
                );
                painter.galley(
                    egui::pos2(
                        chip_rect.left() + 8.0,
                        chip_rect.center().y - label_galley.size().y / 2.0,
                    ),
                    label_galley.clone(),
                    Color32::from_white_alpha(178),
                );
                painter.galley(
                    egui::pos2(
                        chip_rect.left() + 8.0 + label_galley.size().x + 6.0,
                        chip_rect.center().y - value_galley.size().y / 2.0,
                    ),
                    value_galley,
                    Color32::from_white_alpha(242),
                );
                chip_y += 30.0;
            }
        }

        if self.lightbox_zoom > 1.0 {
            if let Some((texture_id, texture_size)) = preview_texture.or(thumb_texture) {
                let aspect = if item.width > 0 && item.height > 0 {
                    item.width as f32 / item.height as f32
                } else {
                    (texture_size.x / texture_size.y.max(1.0)).max(0.05)
                };
                let mut thumb_w = 112.0_f32;
                let mut thumb_h = thumb_w / aspect.max(0.05);
                if thumb_h > 84.0 {
                    thumb_h = 84.0;
                    thumb_w = thumb_h * aspect;
                }
                let minimap = Rect::from_min_size(
                    egui::pos2(
                        viewer_rect.right() - 16.0 - thumb_w,
                        area.bottom() - 48.0 - thumb_h,
                    ),
                    Vec2::new(thumb_w, thumb_h),
                );
                widgets::fill_rounded(&painter, minimap, 6.0, Color32::from_black_alpha(153));
                let clip_rect = minimap;
                ui.scope_builder(egui::UiBuilder::new().max_rect(clip_rect), |mini_ui| {
                    mini_ui.set_clip_rect(clip_rect);
                    egui::Image::new((texture_id, texture_size))
                        .corner_radius(CornerRadius::same(6))
                        .fit_to_exact_size(minimap.size())
                        .tint(Color32::from_white_alpha(178))
                        .paint_at(mini_ui, minimap);
                });
                widgets::stroke_rounded(&painter, minimap, 6.0, Color32::from_white_alpha(38), 1.0);
                let scaled_w = image_w * self.lightbox_zoom;
                let scaled_h = image_h * self.lightbox_zoom;
                let left = viewer_rect.width() / 2.0 + self.lightbox_zoom_offset.x - scaled_w / 2.0;
                let top = viewer_rect.height() / 2.0 + self.lightbox_zoom_offset.y - scaled_h / 2.0;
                let x = (-left / scaled_w).clamp(0.0, 1.0);
                let y = (-top / scaled_h).clamp(0.0, 1.0);
                let width = (viewer_rect.width() / scaled_w).clamp(0.0, 1.0 - x);
                let height = (viewer_rect.height() / scaled_h).clamp(0.0, 1.0 - y);
                let viewport = Rect::from_min_size(
                    egui::pos2(
                        minimap.left() + x * minimap.width(),
                        minimap.top() + y * minimap.height(),
                    ),
                    Vec2::new(width * minimap.width(), height * minimap.height()),
                );
                widgets::fill_rounded(
                    &painter,
                    viewport,
                    0.0,
                    Color32::from_rgba_unmultiplied(96, 165, 250, 51),
                );
                widgets::stroke_rounded(
                    &painter,
                    viewport,
                    0.0,
                    Color32::from_rgb(96, 165, 250),
                    1.0,
                );
            }
        }

        widgets::soft_shadow(&painter, info_rect, 12.0, 0.5);
        widgets::fill_rounded(&painter, info_rect, 12.0, Color32::from_black_alpha(178));
        widgets::stroke_rounded(
            &painter,
            info_rect,
            12.0,
            Color32::from_white_alpha(26),
            1.0,
        );
        painter.galley(
            egui::pos2(info_rect.left() + 16.0, info_rect.top() + 16.0),
            name_galley,
            Color32::from_white_alpha(230),
        );
        painter.line_segment(
            [
                egui::pos2(info_rect.left() + 16.0, info_rect.top() + 52.0),
                egui::pos2(info_rect.right() - 16.0, info_rect.top() + 52.0),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(26)),
        );
        let row_y = info_rect.top() + 75.0;
        let counter = format!(
            "{} / {}",
            self.lightbox_index + 1,
            self.lightbox_items.len()
        );
        let counter_galley = widgets::single_line(
            &painter,
            &counter,
            fonts::mono(12.0),
            Color32::from_white_alpha(153),
            90.0,
        );
        painter.galley(
            egui::pos2(
                info_rect.left() + 16.0,
                row_y - counter_galley.size().y / 2.0,
            ),
            counter_galley.clone(),
            Color32::from_white_alpha(153),
        );
        let separator_x = info_rect.left() + 16.0 + counter_galley.size().x + 12.0;
        painter.line_segment(
            [
                egui::pos2(separator_x, row_y - 6.0),
                egui::pos2(separator_x, row_y + 6.0),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(51)),
        );
        let zoom_text = format!("{:.0}%", self.lightbox_zoom * 100.0);
        let zoom_color = if (self.lightbox_zoom - 1.0).abs() > 0.001 {
            Color32::from_rgb(96, 165, 250)
        } else {
            Color32::from_white_alpha(153)
        };
        let zoom_galley =
            widgets::single_line(&painter, &zoom_text, fonts::mono(12.0), zoom_color, 60.0);
        painter.galley(
            egui::pos2(separator_x + 12.0, row_y - zoom_galley.size().y / 2.0),
            zoom_galley,
            zoom_color,
        );
        if (self.lightbox_zoom - 1.0).abs() > 0.001 || self.lightbox_zoom_offset != Vec2::ZERO {
            let reset_w = 84.0;
            let reset_rect = Rect::from_min_size(
                egui::pos2(info_rect.right() - 16.0 - reset_w, row_y - 12.0),
                Vec2::new(reset_w, 24.0),
            );
            let reset_response = if blocked {
                None
            } else {
                Some(ui.interact(
                    reset_rect,
                    Id::unique("lightbox-reset-zoom"),
                    Sense::click(),
                ))
            };
            if reset_response
                .as_ref()
                .map(|response| response.hovered())
                .unwrap_or(false)
            {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                widgets::fill_rounded(&painter, reset_rect, 6.0, Color32::from_white_alpha(51));
            }
            self.paint_icon(
                ctx,
                &painter,
                "RotateCcw",
                Rect::from_center_size(
                    egui::pos2(reset_rect.left() + 8.0 + 7.0, reset_rect.center().y),
                    Vec2::splat(14.0),
                ),
                Color32::from_rgb(147, 197, 253),
            );
            painter.text(
                egui::pos2(reset_rect.left() + 8.0 + 14.0 + 6.0, reset_rect.center().y),
                Align2::LEFT_CENTER,
                "重置视图",
                fonts::regular(12.0),
                Color32::from_rgb(147, 197, 253),
            );
            if reset_response
                .as_ref()
                .map(|response| response.clicked())
                .unwrap_or(false)
            {
                self.reset_lightbox_zoom();
            }
        }

        if show_filmstrip {
            painter.rect_filled(filmstrip_rect, 0.0, Color32::from_black_alpha(178));
            painter.line_segment(
                [
                    egui::pos2(filmstrip_rect.left(), filmstrip_rect.top()),
                    egui::pos2(filmstrip_rect.right(), filmstrip_rect.top()),
                ],
                Stroke::new(1.0, Color32::from_white_alpha(26)),
            );
            let button_y = filmstrip_rect.center().y;
            let prev_rect = Rect::from_center_size(
                egui::pos2(filmstrip_rect.left() + 12.0 + 14.0, button_y),
                Vec2::splat(28.0),
            );
            let overview_rect = Rect::from_center_size(
                egui::pos2(filmstrip_rect.right() - 12.0 - 14.0, button_y),
                Vec2::splat(28.0),
            );
            let next_rect = Rect::from_center_size(
                egui::pos2(overview_rect.left() - 8.0 - 14.0, button_y),
                Vec2::splat(28.0),
            );
            let track_rect = Rect::from_min_max(
                egui::pos2(prev_rect.right() + 8.0, filmstrip_rect.top()),
                egui::pos2(next_rect.left() - 8.0, filmstrip_rect.bottom()),
            );
            for (enabled, rect, icon, id, delta) in [
                (can_prev, prev_rect, "ChevronLeft", "strip-left", -1isize),
                (can_next, next_rect, "ChevronRight", "strip-right", 1isize),
            ] {
                let response = if blocked || !enabled {
                    None
                } else {
                    Some(ui.interact(rect, Id::unique(id), Sense::click()))
                };
                let hovered = response
                    .as_ref()
                    .map(|value| value.hovered())
                    .unwrap_or(false);
                if hovered {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    widgets::fill_rounded(&painter, rect, 14.0, Color32::from_white_alpha(26));
                }
                self.paint_icon(
                    ctx,
                    &painter,
                    icon,
                    Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
                    if enabled {
                        Color32::from_white_alpha(191)
                    } else {
                        Color32::from_white_alpha(64)
                    },
                );
                if response
                    .as_ref()
                    .map(|value| value.clicked())
                    .unwrap_or(false)
                {
                    self.lightbox_step(delta);
                }
            }
            let overview_response = if blocked {
                None
            } else {
                Some(ui.interact(
                    overview_rect,
                    Id::unique("filmstrip-overview"),
                    Sense::click(),
                ))
            };
            if overview_response
                .as_ref()
                .map(|value| value.hovered())
                .unwrap_or(false)
            {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                widgets::fill_rounded(&painter, overview_rect, 14.0, Color32::from_white_alpha(26));
            }
            if self.lightbox_overview_open {
                widgets::fill_rounded(&painter, overview_rect, 14.0, Color32::from_white_alpha(38));
            }
            self.paint_icon(
                ctx,
                &painter,
                "LayoutGrid",
                Rect::from_center_size(overview_rect.center(), Vec2::splat(16.0)),
                Color32::from_white_alpha(191),
            );
            if overview_response
                .as_ref()
                .map(|value| value.clicked())
                .unwrap_or(false)
            {
                let was_open = self.lightbox_overview_open;
                self.lightbox_overview_open = !self.lightbox_overview_open;
                if self.lightbox_overview_open && !was_open {
                    overview_just_opened = true;
                }
                self.lightbox_overview_scroll = 0.0;
                self.lightbox_tags_open = false;
            }
            let track_painter = painter.with_clip_rect(track_rect);
            for (offset, strip_item) in strip_items.iter().enumerate() {
                let thumb_index = strip_start + offset;
                let thumb_rect = Rect::from_min_size(
                    egui::pos2(track_rect.left() + offset as f32 * 46.0, button_y - 20.0),
                    Vec2::splat(40.0),
                );
                let response = if blocked {
                    None
                } else {
                    Some(ui.interact(
                        thumb_rect,
                        Id::unique(("filmstrip", thumb_index)),
                        Sense::click(),
                    ))
                };
                let hovered = response
                    .as_ref()
                    .map(|value| value.hovered())
                    .unwrap_or(false);
                if hovered {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let is_current = thumb_index == self.lightbox_index;
                let strip_texture = self
                    .thumbs
                    .get(&strip_item.rel_path)
                    .map(|handle| (handle.id(), handle.resolution_vec2()));
                if let Some((thumb_id, thumb_size)) = strip_texture {
                    let uv = cover_uv(thumb_size, thumb_rect.size());
                    ui.scope_builder(egui::UiBuilder::new().max_rect(thumb_rect), |thumb_ui| {
                        thumb_ui.set_clip_rect(thumb_rect);
                        egui::Image::new((thumb_id, thumb_size))
                            .uv(uv)
                            .corner_radius(CornerRadius::same(4))
                            .fit_to_exact_size(thumb_rect.size())
                            .paint_at(thumb_ui, thumb_rect);
                    });
                } else {
                    widgets::fill_rounded(
                        &track_painter,
                        thumb_rect,
                        4.0,
                        Color32::from_rgb(30, 30, 36),
                    );
                }
                if !is_current {
                    widgets::fill_rounded(
                        &track_painter,
                        thumb_rect,
                        4.0,
                        Color32::from_black_alpha(if hovered { 40 } else { 110 }),
                    );
                }
                if is_current {
                    widgets::stroke_rounded(
                        &track_painter,
                        thumb_rect,
                        4.0,
                        Color32::from_rgb(96, 165, 250),
                        2.0,
                    );
                } else if hovered {
                    widgets::stroke_rounded(
                        &track_painter,
                        thumb_rect,
                        4.0,
                        Color32::from_white_alpha(153),
                        1.0,
                    );
                }
                if response
                    .as_ref()
                    .map(|value| value.clicked())
                    .unwrap_or(false)
                {
                    self.lightbox_index = thumb_index;
                    self.lightbox_stack_index = 0;
                    self.reset_lightbox_zoom();
                    self.lightbox_panel_scroll = 0.0;
                    self.lightbox_panel_max_scroll = 0.0;
                    self.lightbox_tags_open = false;
                    self.lightbox_prompt_debug_expanded = false;
                    self.lightbox_text_scroll.clear();
                    self.preview = None;
                    self.preview_request = None;
                }
            }
        }

        self.draw_stack_fan(ctx, ui, viewer_rect, blocked);

        self.draw_lightbox_metadata_panel(
            ctx,
            ui,
            &painter,
            panel_rect,
            &item,
            detail.as_ref(),
            &meta_positive,
            &meta_negative,
            has_metadata,
            blocked,
        );

        if self.lightbox_tags_open {
            let backdrop = ui.interact(area, Id::unique("lightbox-tags-backdrop"), Sense::click());
            if backdrop.clicked() {
                self.lightbox_tags_open = false;
            }
            self.draw_lightbox_tags_popover(
                ctx, ui, &painter, area, tags_rect, &item, &tag_list, &assigned,
            );
        }

        if self.lightbox_overview_open && !overview_just_opened {
            self.draw_lightbox_overview(ctx, ui, area);
        }
    }

    fn flush_lightbox_note(&mut self) {
        if self.note_draft_rel.is_empty() {
            return;
        }
        let stored = self
            .notes
            .get(&self.note_draft_rel)
            .cloned()
            .unwrap_or_default();
        if self.note_draft != stored {
            let rel_path = self.note_draft_rel.clone();
            let text = self.note_draft.clone();
            self.save_lightbox_note(&rel_path, &text);
        }
    }

    fn save_lightbox_note(&mut self, rel_path: &str, text: &str) {
        if text.trim().is_empty() {
            self.notes.remove(rel_path);
        } else {
            self.notes.insert(rel_path.to_owned(), text.to_owned());
        }
        if let Err(error) = comfy_core::library::save_image_notes(&self.data_dir, &self.notes) {
            self.set_status(format!("保存笔记失败：{error}"));
        }
    }

    fn download_lightbox_item(&mut self, item: &GalleryImage) {
        let source = if !item.abs_path.as_os_str().is_empty() {
            item.abs_path.clone()
        } else if let Some(root) = &self.root_dir {
            root.join(&item.rel_path)
        } else {
            std::path::PathBuf::new()
        };
        if source.as_os_str().is_empty() || !source.exists() {
            self.set_status("下载失败：找不到源文件");
            return;
        }
        let downloads = std::env::var_os("USERPROFILE")
            .map(std::path::PathBuf::from)
            .map(|home| home.join("Downloads"))
            .filter(|dir| dir.exists())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(std::path::PathBuf::from)
                    .map(|home| home.join("Downloads"))
                    .filter(|dir| dir.exists())
            })
            .unwrap_or_else(std::env::temp_dir);
        let file_name = source
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| item.name.clone());
        let mut destination = downloads.join(&file_name);
        if destination.exists() {
            let stem = source
                .file_stem()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "image".to_owned());
            let ext = source
                .extension()
                .map(|ext| format!(".{}", ext.to_string_lossy()))
                .unwrap_or_default();
            for index in 1..1000 {
                let candidate = downloads.join(format!("{stem}_{index}{ext}"));
                if !candidate.exists() {
                    destination = candidate;
                    break;
                }
            }
        }
        match std::fs::copy(&source, &destination) {
            Ok(_) => self.set_status(format!("已下载到 {}", destination.display())),
            Err(error) => self.set_status(format!("下载失败：{error}")),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lightbox_text_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        icon: &str,
        label: &str,
        blocked: bool,
        clip: Rect,
    ) -> bool {
        let response = if blocked || !clip.intersects(rect) {
            None
        } else {
            Some(ui.interact(
                rect,
                Id::unique((
                    "lightbox-text-btn",
                    label,
                    rect.left() as i32,
                    rect.top() as i32,
                )),
                Sense::click(),
            ))
        };
        let hovered = response
            .as_ref()
            .map(|value| value.hovered())
            .unwrap_or(false);
        if hovered {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            widgets::fill_rounded(painter, rect, 6.0, Color32::from_white_alpha(26));
        }
        let color = if hovered {
            Color32::WHITE
        } else {
            Color32::from_white_alpha(191)
        };
        self.paint_icon(
            ctx,
            painter,
            icon,
            Rect::from_center_size(
                egui::pos2(rect.left() + 8.0 + 7.0, rect.center().y),
                Vec2::splat(14.0),
            ),
            color,
        );
        painter.text(
            egui::pos2(rect.left() + 8.0 + 14.0 + 6.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            fonts::regular(12.0),
            color,
        );
        response
            .as_ref()
            .map(|value| value.clicked())
            .unwrap_or(false)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_lightbox_scroll_text(
        &mut self,
        ctx: &Context,
        painter: &egui::Painter,
        rect: Rect,
        key: String,
        text: &str,
        font: egui::FontId,
        color: Color32,
        line_height: f32,
        pad: f32,
        blocked: bool,
        clip: Rect,
    ) {
        widgets::fill_rounded(painter, rect, 6.0, Color32::from_black_alpha(51));
        widgets::stroke_rounded(painter, rect, 6.0, Color32::from_white_alpha(26), 1.0);
        self.lightbox_inner_rects.push(rect);
        let inner = rect.shrink(pad);
        let galley =
            widgets::wrapped_lh(painter, text, font, color, inner.width(), 200, line_height);
        let content_h = galley.size().y;
        let max_scroll = (content_h - inner.height()).max(0.0);
        let mut scroll = self.lightbox_text_scroll.get(&key).copied().unwrap_or(0.0);
        if !blocked && clip.intersects(rect) {
            if let Some(pointer) = ctx.pointer_hover_pos() {
                if rect.contains(pointer) {
                    let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                    if delta.abs() > 0.0 {
                        scroll = (scroll - delta).clamp(0.0, max_scroll);
                    }
                }
            }
        }
        scroll = scroll.clamp(0.0, max_scroll);
        self.lightbox_text_scroll.insert(key, scroll);
        let clip_painter = painter.with_clip_rect(inner.intersect(clip));
        clip_painter.galley(
            egui::pos2(inner.left(), inner.top() - scroll),
            galley,
            color,
        );
        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(rect.right() - 4.0, rect.top() + 4.0),
                Vec2::new(3.0, rect.height() - 8.0),
            );
            widgets::fill_rounded(painter, track, 1.5, Color32::from_white_alpha(18));
            let thumb_h =
                widgets::scrollbar_thumb_height(track.height(), inner.height(), content_h, 16.0);
            let thumb_y =
                track.top() + (track.height() - thumb_h) * (scroll / max_scroll).clamp(0.0, 1.0);
            widgets::fill_rounded(
                painter,
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(3.0, thumb_h)),
                1.5,
                Color32::from_white_alpha(90),
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_lightbox_metadata_panel(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        base_painter: &egui::Painter,
        panel_rect: Rect,
        item: &GalleryImage,
        detail: Option<&comfy_core::types::ImageMetadata>,
        positive: &str,
        negative: &str,
        has_metadata: bool,
        blocked: bool,
    ) {
        let header_h = 60.0;
        let body_rect = Rect::from_min_max(
            egui::pos2(panel_rect.left(), panel_rect.top() + header_h),
            panel_rect.max,
        );
        widgets::soft_shadow(base_painter, panel_rect, 12.0, 0.6);
        widgets::fill_rounded(
            base_painter,
            panel_rect,
            12.0,
            Color32::from_black_alpha(178),
        );
        widgets::stroke_rounded(
            base_painter,
            panel_rect,
            12.0,
            Color32::from_white_alpha(26),
            1.0,
        );
        let icon_box = Rect::from_min_size(
            egui::pos2(panel_rect.left() + 16.0, panel_rect.top() + 12.0),
            Vec2::splat(36.0),
        );
        widgets::fill_rounded(base_painter, icon_box, 8.0, Color32::from_white_alpha(26));
        self.paint_icon(
            ctx,
            base_painter,
            "Info",
            Rect::from_center_size(icon_box.center(), Vec2::splat(16.0)),
            Color32::from_rgb(191, 219, 254),
        );
        base_painter.text(
            egui::pos2(icon_box.right() + 12.0, panel_rect.top() + 22.0),
            Align2::LEFT_CENTER,
            "PNG 元数据",
            fonts::bold(14.0),
            Color32::from_white_alpha(242),
        );
        base_painter.text(
            egui::pos2(icon_box.right() + 12.0, panel_rect.top() + 41.0),
            Align2::LEFT_CENTER,
            if has_metadata {
                "可查看并复制 prompt / workflow"
            } else {
                "按需读取当前图片信息"
            },
            fonts::regular(11.0),
            Color32::from_white_alpha(191),
        );
        base_painter.line_segment(
            [
                egui::pos2(panel_rect.left(), panel_rect.top() + header_h),
                egui::pos2(panel_rect.right(), panel_rect.top() + header_h),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(26)),
        );

        if let Some(pointer) = ctx.pointer_hover_pos() {
            if body_rect.contains(pointer)
                && !self
                    .lightbox_inner_rects
                    .iter()
                    .any(|rect| rect.contains(pointer))
            {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.lightbox_panel_scroll = (self.lightbox_panel_scroll - delta)
                        .clamp(0.0, self.lightbox_panel_max_scroll);
                }
            }
        }
        self.lightbox_panel_scroll = self
            .lightbox_panel_scroll
            .clamp(0.0, self.lightbox_panel_max_scroll);
        let scroll = self.lightbox_panel_scroll;
        self.lightbox_inner_rects.clear();

        let body_painter = base_painter.with_clip_rect(body_rect);
        let mut body_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        body_ui.set_clip_rect(body_rect);

        let content_x = panel_rect.left() + 16.0;
        let content_w = panel_rect.width() - 32.0;
        let mut y = body_rect.top() + 16.0 - scroll;

        let stored_note = self.notes.get(&item.rel_path).cloned().unwrap_or_default();
        let has_note = !stored_note.trim().is_empty();
        let note_card_h = if self.lightbox_note_expanded {
            144.0
        } else {
            34.0
        };
        let note_card =
            Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, note_card_h));
        widgets::fill_rounded(&body_painter, note_card, 8.0, Color32::from_white_alpha(13));
        widgets::stroke_rounded(
            &body_painter,
            note_card,
            8.0,
            Color32::from_white_alpha(26),
            1.0,
        );
        let note_header = Rect::from_min_size(note_card.min, Vec2::new(content_w, 34.0));
        let note_header_response = if blocked || !body_rect.intersects(note_header) {
            None
        } else {
            Some(body_ui.interact(
                note_header,
                Id::unique("lightbox-note-toggle"),
                Sense::click(),
            ))
        };
        if note_header_response
            .as_ref()
            .map(|response| response.hovered())
            .unwrap_or(false)
        {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            widgets::fill_rounded(
                &body_painter,
                note_header,
                8.0,
                Color32::from_white_alpha(13),
            );
        }
        let note_color = if has_note {
            Color32::from_rgb(252, 211, 77)
        } else {
            Color32::from_white_alpha(191)
        };
        self.paint_icon(
            ctx,
            &body_painter,
            "StickyNote",
            Rect::from_center_size(
                egui::pos2(note_card.left() + 19.0, note_card.top() + 17.0),
                Vec2::splat(14.0),
            ),
            note_color,
        );
        body_painter.text(
            egui::pos2(note_card.left() + 34.0, note_card.top() + 17.0),
            Align2::LEFT_CENTER,
            "笔记",
            fonts::bold(11.0),
            note_color,
        );
        self.paint_icon(
            ctx,
            &body_painter,
            if self.lightbox_note_expanded {
                "ChevronUp"
            } else {
                "ChevronDown"
            },
            Rect::from_center_size(
                egui::pos2(note_card.right() - 19.0, note_card.top() + 17.0),
                Vec2::splat(14.0),
            ),
            Color32::from_white_alpha(191),
        );
        if note_header_response
            .as_ref()
            .map(|response| response.clicked())
            .unwrap_or(false)
        {
            self.lightbox_note_expanded = !self.lightbox_note_expanded;
        }
        if self.lightbox_note_expanded {
            let text_rect = Rect::from_min_size(
                egui::pos2(note_card.left() + 12.0, note_card.top() + 34.0),
                Vec2::new(content_w - 24.0, 76.0),
            );
            if body_rect.intersects(text_rect) {
                let frame = egui::Frame::NONE
                    .fill(Color32::from_black_alpha(77))
                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(26)))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::same(8));
                let response = body_ui.put(
                    text_rect,
                    egui::TextEdit::multiline(&mut self.note_draft)
                        .id(Id::unique(("lightbox-note", &item.rel_path)))
                        .frame(frame)
                        .desired_width(text_rect.width())
                        .desired_rows(3)
                        .font(fonts::regular(13.0))
                        .text_color(Color32::from_white_alpha(230))
                        .hint_text(
                            egui::RichText::new("添加笔记... (Ctrl+S / Ctrl+Enter 保存)")
                                .color(Color32::from_white_alpha(153)),
                        ),
                );
                let ctrl_save = response.has_focus()
                    && ctx.input(|input| {
                        input.modifiers.ctrl
                            && (input.key_pressed(Key::S) || input.key_pressed(Key::Enter))
                    });
                if response.lost_focus() || ctrl_save {
                    let text = self.note_draft.clone();
                    self.save_lightbox_note(&item.rel_path, &text);
                }
            }
            let status = if self.note_draft == stored_note {
                if has_note {
                    "已保存"
                } else {
                    ""
                }
            } else {
                "未保存"
            };
            if !status.is_empty() {
                body_painter.text(
                    egui::pos2(note_card.left() + 12.0, text_rect.bottom() + 10.0),
                    Align2::LEFT_CENTER,
                    status,
                    fonts::regular(11.0),
                    Color32::from_white_alpha(178),
                );
            }
        }
        y += note_card_h + 12.0;

        let loading = detail.is_none() && !item.rel_path.starts_with(DEMO_PREFIX);
        if loading {
            let row = Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, 24.0));
            self.paint_icon(
                ctx,
                &body_painter,
                "Loader2",
                Rect::from_center_size(
                    egui::pos2(row.left() + 8.0, row.center().y),
                    Vec2::splat(16.0),
                ),
                Color32::from_white_alpha(217),
            );
            body_painter.text(
                egui::pos2(row.left() + 24.0, row.center().y),
                Align2::LEFT_CENTER,
                "正在读取图片元数据...",
                fonts::regular(13.0),
                Color32::from_white_alpha(217),
            );
            y += 36.0;
        } else if let Some(detail) = detail {
            let mut facts: Vec<(&str, String)> = Vec::new();
            let model = if !detail.model.trim().is_empty() {
                detail.model.clone()
            } else {
                item.model.clone()
            };
            if !model.trim().is_empty() {
                facts.push(("模型", model));
            }
            let sampler = if !detail.sampler.trim().is_empty() {
                detail.sampler.clone()
            } else {
                item.sampler.clone()
            };
            if !sampler.trim().is_empty() {
                facts.push(("采样器", sampler));
            }
            if !detail.scheduler.trim().is_empty() {
                facts.push(("调度器", detail.scheduler.clone()));
            }
            if !detail.seed.trim().is_empty() {
                facts.push(("Seed", detail.seed.clone()));
            }
            if !detail.steps.trim().is_empty() {
                facts.push(("Steps", detail.steps.clone()));
            }
            if !detail.cfg.trim().is_empty() {
                facts.push(("CFG", detail.cfg.clone()));
            }
            let width = if detail.width > 0 {
                detail.width
            } else {
                item.width
            };
            let height = if detail.height > 0 {
                detail.height
            } else {
                item.height
            };
            if width > 0 && height > 0 {
                facts.push(("尺寸", format!("{width} × {height}")));
            }
            if detail.node_count > 0 {
                facts.push(("Workflow 节点", detail.node_count.to_string()));
            }
            if !facts.is_empty() {
                let gap = 8.0;
                let card_w = (content_w - gap) / 2.0;
                let card_h = 50.0;
                let rows = facts.len().div_ceil(2);
                for (index, (label, value)) in facts.iter().enumerate() {
                    let col = index % 2;
                    let row = index / 2;
                    let rect = Rect::from_min_size(
                        egui::pos2(
                            content_x + col as f32 * (card_w + gap),
                            y + row as f32 * (card_h + gap),
                        ),
                        Vec2::new(card_w, card_h),
                    );
                    widgets::fill_rounded(&body_painter, rect, 8.0, Color32::from_white_alpha(13));
                    widgets::stroke_rounded(
                        &body_painter,
                        rect,
                        8.0,
                        Color32::from_white_alpha(26),
                        1.0,
                    );
                    body_painter.text(
                        egui::pos2(rect.left() + 10.0, rect.top() + 14.0),
                        Align2::LEFT_CENTER,
                        *label,
                        fonts::regular(11.0),
                        Color32::from_white_alpha(191),
                    );
                    let value_rect = Rect::from_min_size(
                        egui::pos2(rect.left() + 10.0, rect.top() + 24.0),
                        Vec2::new(card_w - 20.0, 22.0),
                    );
                    if body_rect.intersects(value_rect) {
                        let clicked = body_ui
                            .scope_builder(
                                egui::UiBuilder::new()
                                    .max_rect(value_rect)
                                    .layout(egui::Layout::left_to_right(egui::Align::Center))
                                    .id_salt(("lightbox-fact", &item.rel_path, index)),
                                |fact_ui| {
                                    fact_ui
                                        .add(
                                            egui::Label::new(
                                                egui::RichText::new(value)
                                                    .font(fonts::regular(14.0))
                                                    .color(Color32::from_white_alpha(230)),
                                            )
                                            .truncate()
                                            .selectable(true),
                                        )
                                        .clicked()
                                },
                            )
                            .inner;
                        if clicked {
                            ctx.copy_text(value.clone());
                            self.set_status(format!("{label}已复制"));
                        }
                    }
                }
                y += rows as f32 * card_h + (rows.saturating_sub(1)) as f32 * gap + 12.0;
            }

            let loras = if !detail.loras.is_empty() {
                detail.loras.clone()
            } else {
                item.loras.clone()
            };
            if !loras.is_empty() {
                body_painter.text(
                    egui::pos2(content_x, y + 7.0),
                    Align2::LEFT_CENTER,
                    "LoRA",
                    fonts::bold(11.0),
                    Color32::from_white_alpha(191),
                );
                y += 22.0;
                let mut chip_x = content_x;
                let mut chip_y = y;
                for lora in &loras {
                    let galley = widgets::single_line(
                        &body_painter,
                        lora,
                        fonts::regular(12.0),
                        Color32::from_white_alpha(217),
                        content_w - 16.0,
                    );
                    let chip_w = (galley.size().x + 16.0).min(content_w);
                    if chip_x > content_x && chip_x + chip_w > content_x + content_w {
                        chip_x = content_x;
                        chip_y += 24.0 + 8.0;
                    }
                    let rect =
                        Rect::from_min_size(egui::pos2(chip_x, chip_y), Vec2::new(chip_w, 24.0));
                    widgets::fill_rounded(&body_painter, rect, 6.0, Color32::from_white_alpha(26));
                    widgets::stroke_rounded(
                        &body_painter,
                        rect,
                        6.0,
                        Color32::from_white_alpha(26),
                        1.0,
                    );
                    body_painter.galley(
                        egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0),
                        galley,
                        Color32::from_white_alpha(217),
                    );
                    chip_x += chip_w + 8.0;
                }
                y = chip_y + 24.0 + 12.0;
            }

            let show_positive = !positive.trim().is_empty();
            let show_negative = !negative.trim().is_empty();
            let show_prompt = !detail.prompt.trim().is_empty();
            let show_workflow = !detail.workflow.trim().is_empty();
            let debug_sections: Vec<(&str, &comfy_core::types::PromptSelectionDebug)> = detail
                .prompt_debug
                .as_ref()
                .map(prompt_debug_sections)
                .unwrap_or_default();
            let show_prompt_debug = !debug_sections.is_empty();
            let show_raw_params = !show_positive
                && !show_negative
                && detail
                    .extra_fields
                    .get("parameters")
                    .map(|value| !value.trim().is_empty())
                    .unwrap_or(false);
            let extra_entries: Vec<(String, String)> = detail
                .extra_fields
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            let show_extra = !extra_entries.is_empty();
            let show_card = show_positive
                || show_negative
                || show_prompt
                || show_workflow
                || show_prompt_debug
                || show_raw_params
                || show_extra;
            if show_card {
                let inner_w = content_w - 24.0;
                let prompt_desc_text =
                    "已检测到 ComfyUI prompt 节点图，可直接复制 JSON 用于恢复或分析。";
                let prompt_desc = widgets::wrapped_lh(
                    &body_painter,
                    prompt_desc_text,
                    fonts::regular(12.0),
                    Color32::from_white_alpha(204),
                    inner_w,
                    4,
                    20.0,
                );
                let workflow_desc_text = if detail.node_count > 0 {
                    format!(
                        "已检测到 {} 个 workflow 节点，可直接复制回 ComfyUI。",
                        detail.node_count
                    )
                } else {
                    "已检测到 workflow JSON，可直接复制回 ComfyUI。".to_owned()
                };
                let workflow_desc = widgets::wrapped_lh(
                    &body_painter,
                    &workflow_desc_text,
                    fonts::regular(12.0),
                    Color32::from_white_alpha(204),
                    inner_w,
                    4,
                    20.0,
                );
                let h_positive = if show_positive { 196.0 } else { 0.0 };
                let h_negative = if show_negative { 196.0 } else { 0.0 };
                let h_prompt = if show_prompt {
                    36.0 + prompt_desc.size().y
                        + if !show_positive && !show_negative {
                            8.0 + 128.0
                        } else {
                            0.0
                        }
                } else {
                    0.0
                };
                let h_workflow = if show_workflow {
                    36.0 + workflow_desc.size().y
                } else {
                    0.0
                };
                let debug_section_heights: Vec<f32> = if show_prompt_debug
                    && self.lightbox_prompt_debug_expanded
                {
                    debug_sections
                        .iter()
                        .map(|(_, data)| prompt_debug_section_height(&body_painter, data, inner_w))
                        .collect()
                } else {
                    Vec::new()
                };
                let h_debug = if show_prompt_debug {
                    40.0 + if self.lightbox_prompt_debug_expanded {
                        8.0 + debug_section_heights.iter().sum::<f32>()
                            + (debug_section_heights.len().saturating_sub(1)) as f32 * 8.0
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                let h_raw = if show_raw_params { 150.0 } else { 0.0 };
                let mut extra_layout: Vec<(String, String, std::sync::Arc<egui::Galley>, f32)> =
                    Vec::new();
                let mut extra_total = 0.0;
                if show_extra {
                    for (key, value) in &extra_entries {
                        let galley = widgets::wrapped_lh(
                            &body_painter,
                            value,
                            fonts::regular(12.0),
                            Color32::from_white_alpha(217),
                            inner_w - 24.0,
                            3,
                            20.0,
                        );
                        let card_h = 12.0 + 16.0 + 8.0 + galley.size().y + 12.0;
                        extra_total += card_h;
                        extra_layout.push((key.clone(), value.clone(), galley, card_h));
                    }
                    extra_total += (extra_layout.len().saturating_sub(1)) as f32 * 8.0;
                }
                let h_extra = if show_extra {
                    14.0 + 8.0 + extra_total
                } else {
                    0.0
                };
                let mut heights: Vec<f32> = Vec::new();
                for height in [
                    h_positive, h_negative, h_prompt, h_workflow, h_debug, h_raw, h_extra,
                ] {
                    if height > 0.0 {
                        heights.push(height);
                    }
                }
                let card_h = 24.0
                    + heights.iter().sum::<f32>()
                    + (heights.len().saturating_sub(1)) as f32 * 16.0;
                let card =
                    Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, card_h));
                widgets::fill_rounded(&body_painter, card, 8.0, Color32::from_white_alpha(13));
                widgets::stroke_rounded(
                    &body_painter,
                    card,
                    8.0,
                    Color32::from_white_alpha(26),
                    1.0,
                );
                let inner_x = card.left() + 12.0;
                let mut sy = card.top() + 12.0;
                let copy_w = 60.0;
                let save_w = 84.0;
                if show_positive {
                    body_painter.text(
                        egui::pos2(inner_x, sy + 14.0),
                        Align2::LEFT_CENTER,
                        "正向 Prompt",
                        fonts::bold(11.0),
                        Color32::from_white_alpha(191),
                    );
                    let copy_rect = Rect::from_min_size(
                        egui::pos2(inner_x + inner_w - copy_w, sy),
                        Vec2::new(copy_w, 28.0),
                    );
                    let save_rect = Rect::from_min_size(
                        egui::pos2(copy_rect.left() - 4.0 - save_w, sy),
                        Vec2::new(save_w, 28.0),
                    );
                    if self.lightbox_text_button(
                        ctx,
                        &mut body_ui,
                        &body_painter,
                        copy_rect,
                        "Copy",
                        "复制",
                        blocked,
                        body_rect,
                    ) {
                        ctx.copy_text(positive.to_owned());
                        self.set_status("正向 Prompt已复制");
                    }
                    if self.lightbox_text_button(
                        ctx,
                        &mut body_ui,
                        &body_painter,
                        save_rect,
                        "Bookmark",
                        "存为模板",
                        blocked,
                        body_rect,
                    ) {
                        self.open_prompt_template_dialog_with_content(positive, "positive");
                    }
                    let box_rect = Rect::from_min_size(
                        egui::pos2(inner_x, sy + 36.0),
                        Vec2::new(inner_w, 160.0),
                    );
                    self.draw_lightbox_scroll_text(
                        ctx,
                        &body_painter,
                        box_rect,
                        format!("{}:positive", item.rel_path),
                        positive,
                        fonts::regular(14.0),
                        Color32::from_white_alpha(224),
                        24.0,
                        12.0,
                        blocked,
                        body_rect,
                    );
                    sy += h_positive + 16.0;
                }
                if show_negative {
                    body_painter.text(
                        egui::pos2(inner_x, sy + 14.0),
                        Align2::LEFT_CENTER,
                        "反向 Prompt",
                        fonts::bold(11.0),
                        Color32::from_white_alpha(191),
                    );
                    let copy_rect = Rect::from_min_size(
                        egui::pos2(inner_x + inner_w - copy_w, sy),
                        Vec2::new(copy_w, 28.0),
                    );
                    let save_rect = Rect::from_min_size(
                        egui::pos2(copy_rect.left() - 4.0 - save_w, sy),
                        Vec2::new(save_w, 28.0),
                    );
                    if self.lightbox_text_button(
                        ctx,
                        &mut body_ui,
                        &body_painter,
                        copy_rect,
                        "Copy",
                        "复制",
                        blocked,
                        body_rect,
                    ) {
                        ctx.copy_text(negative.to_owned());
                        self.set_status("反向 Prompt已复制");
                    }
                    if self.lightbox_text_button(
                        ctx,
                        &mut body_ui,
                        &body_painter,
                        save_rect,
                        "Bookmark",
                        "存为模板",
                        blocked,
                        body_rect,
                    ) {
                        self.open_prompt_template_dialog_with_content(negative, "negative");
                    }
                    let box_rect = Rect::from_min_size(
                        egui::pos2(inner_x, sy + 36.0),
                        Vec2::new(inner_w, 160.0),
                    );
                    self.draw_lightbox_scroll_text(
                        ctx,
                        &body_painter,
                        box_rect,
                        format!("{}:negative", item.rel_path),
                        negative,
                        fonts::regular(14.0),
                        Color32::from_white_alpha(224),
                        24.0,
                        12.0,
                        blocked,
                        body_rect,
                    );
                    sy += h_negative + 16.0;
                }
                if show_prompt {
                    body_painter.text(
                        egui::pos2(inner_x, sy + 14.0),
                        Align2::LEFT_CENTER,
                        "ComfyUI 提示词",
                        fonts::bold(11.0),
                        Color32::from_white_alpha(191),
                    );
                    let copy_rect = Rect::from_min_size(
                        egui::pos2(inner_x + inner_w - 88.0, sy),
                        Vec2::new(88.0, 28.0),
                    );
                    if self.lightbox_text_button(
                        ctx,
                        &mut body_ui,
                        &body_painter,
                        copy_rect,
                        "FileJson",
                        "复制 JSON",
                        blocked,
                        body_rect,
                    ) {
                        ctx.copy_text(detail.prompt.clone());
                        self.set_status("Prompt JSON已复制");
                    }
                    body_painter.galley(
                        egui::pos2(inner_x, sy + 36.0),
                        prompt_desc.clone(),
                        Color32::from_white_alpha(204),
                    );
                    if !show_positive && !show_negative {
                        let box_rect = Rect::from_min_size(
                            egui::pos2(inner_x, sy + 36.0 + prompt_desc.size().y + 8.0),
                            Vec2::new(inner_w, 128.0),
                        );
                        self.draw_lightbox_scroll_text(
                            ctx,
                            &body_painter,
                            box_rect,
                            format!("{}:prompt", item.rel_path),
                            &detail.prompt,
                            fonts::mono(12.0),
                            Color32::from_white_alpha(191),
                            20.0,
                            12.0,
                            blocked,
                            body_rect,
                        );
                    }
                    sy += h_prompt + 16.0;
                }
                if show_workflow {
                    body_painter.text(
                        egui::pos2(inner_x, sy + 14.0),
                        Align2::LEFT_CENTER,
                        "工作流",
                        fonts::bold(11.0),
                        Color32::from_white_alpha(191),
                    );
                    let copy_rect = Rect::from_min_size(
                        egui::pos2(inner_x + inner_w - 88.0, sy),
                        Vec2::new(88.0, 28.0),
                    );
                    if self.lightbox_text_button(
                        ctx,
                        &mut body_ui,
                        &body_painter,
                        copy_rect,
                        "FileJson",
                        "复制 JSON",
                        blocked,
                        body_rect,
                    ) {
                        ctx.copy_text(detail.workflow.clone());
                        self.set_status("Workflow JSON已复制");
                    }
                    body_painter.galley(
                        egui::pos2(inner_x, sy + 36.0),
                        workflow_desc.clone(),
                        Color32::from_white_alpha(204),
                    );
                    sy += h_workflow + 16.0;
                }
                if show_prompt_debug {
                    let header_rect =
                        Rect::from_min_size(egui::pos2(inner_x, sy), Vec2::new(inner_w, 40.0));
                    let header_response = if blocked || !body_rect.intersects(header_rect) {
                        None
                    } else {
                        Some(body_ui.interact(
                            header_rect,
                            Id::unique("lightbox-prompt-debug-toggle"),
                            Sense::click(),
                        ))
                    };
                    if header_response
                        .as_ref()
                        .map(|response| response.hovered())
                        .unwrap_or(false)
                    {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    body_painter.text(
                        egui::pos2(inner_x, sy + 9.0),
                        Align2::LEFT_CENTER,
                        "提示词解析调试",
                        fonts::bold(11.0),
                        Color32::from_white_alpha(191),
                    );
                    body_painter.text(
                        egui::pos2(inner_x, sy + 25.0),
                        Align2::LEFT_CENTER,
                        "查看本次命中的节点来源、策略和候选排序。",
                        fonts::regular(11.0),
                        Color32::from_white_alpha(178),
                    );
                    self.paint_icon(
                        ctx,
                        &body_painter,
                        if self.lightbox_prompt_debug_expanded {
                            "ChevronUp"
                        } else {
                            "ChevronDown"
                        },
                        Rect::from_center_size(
                            egui::pos2(inner_x + inner_w - 8.0, sy + 20.0),
                            Vec2::splat(16.0),
                        ),
                        Color32::from_white_alpha(191),
                    );
                    if header_response
                        .as_ref()
                        .map(|response| response.clicked())
                        .unwrap_or(false)
                    {
                        self.lightbox_prompt_debug_expanded = !self.lightbox_prompt_debug_expanded;
                    }
                    if self.lightbox_prompt_debug_expanded {
                        let mut debug_y = sy + 48.0;
                        for ((label, data), section_h) in
                            debug_sections.iter().zip(debug_section_heights.iter())
                        {
                            let section_rect = Rect::from_min_size(
                                egui::pos2(inner_x, debug_y),
                                Vec2::new(inner_w, *section_h),
                            );
                            draw_prompt_debug_section(
                                ctx,
                                &body_painter,
                                section_rect,
                                label,
                                data,
                            );
                            debug_y += *section_h + 8.0;
                        }
                    }
                    sy += h_debug + 16.0;
                }
                if show_raw_params {
                    body_painter.text(
                        egui::pos2(inner_x, sy + 7.0),
                        Align2::LEFT_CENTER,
                        "原始参数",
                        fonts::bold(11.0),
                        Color32::from_white_alpha(191),
                    );
                    let box_rect = Rect::from_min_size(
                        egui::pos2(inner_x, sy + 22.0),
                        Vec2::new(inner_w, 128.0),
                    );
                    if let Some(parameters) = detail.extra_fields.get("parameters") {
                        self.draw_lightbox_scroll_text(
                            ctx,
                            &body_painter,
                            box_rect,
                            format!("{}:parameters", item.rel_path),
                            parameters,
                            fonts::regular(12.0),
                            Color32::from_white_alpha(204),
                            20.0,
                            12.0,
                            blocked,
                            body_rect,
                        );
                    }
                    sy += h_raw + 16.0;
                }
                if show_extra {
                    body_painter.text(
                        egui::pos2(inner_x, sy + 7.0),
                        Align2::LEFT_CENTER,
                        "其他字段",
                        fonts::bold(11.0),
                        Color32::from_white_alpha(191),
                    );
                    sy += 22.0;
                    for (key, value, galley, extra_card_h) in &extra_layout {
                        let extra_card = Rect::from_min_size(
                            egui::pos2(inner_x, sy),
                            Vec2::new(inner_w, *extra_card_h),
                        );
                        widgets::fill_rounded(
                            &body_painter,
                            extra_card,
                            8.0,
                            Color32::from_black_alpha(51),
                        );
                        widgets::stroke_rounded(
                            &body_painter,
                            extra_card,
                            8.0,
                            Color32::from_white_alpha(26),
                            1.0,
                        );
                        body_painter.text(
                            egui::pos2(extra_card.left() + 12.0, extra_card.top() + 20.0),
                            Align2::LEFT_CENTER,
                            key,
                            fonts::regular(11.0),
                            Color32::from_white_alpha(191),
                        );
                        let copy_rect = Rect::from_min_size(
                            egui::pos2(extra_card.right() - 12.0 - 60.0, extra_card.top() + 8.0),
                            Vec2::new(60.0, 24.0),
                        );
                        if self.lightbox_text_button(
                            ctx,
                            &mut body_ui,
                            &body_painter,
                            copy_rect,
                            "Copy",
                            "复制",
                            blocked,
                            body_rect,
                        ) {
                            ctx.copy_text(value.clone());
                            self.set_status(format!("{key}已复制"));
                        }
                        body_painter.galley(
                            egui::pos2(extra_card.left() + 12.0, extra_card.top() + 36.0),
                            galley.clone(),
                            Color32::from_white_alpha(217),
                        );
                        sy += *extra_card_h + 8.0;
                    }
                }
                y += card_h + 12.0;
            } else if !has_metadata {
                let text = "当前图片没有检测到可读取的 ComfyUI PNG 元数据。";
                let galley = widgets::wrapped_lh(
                    &body_painter,
                    text,
                    fonts::regular(14.0),
                    Color32::from_white_alpha(204),
                    content_w - 24.0,
                    4,
                    24.0,
                );
                let empty_h = 32.0 + galley.size().y;
                let empty_card =
                    Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, empty_h));
                widgets::fill_rounded(
                    &body_painter,
                    empty_card,
                    8.0,
                    Color32::from_white_alpha(13),
                );
                widgets::stroke_rounded(
                    &body_painter,
                    empty_card,
                    8.0,
                    Color32::from_white_alpha(26),
                    1.0,
                );
                body_painter.galley(
                    egui::pos2(empty_card.left() + 12.0, empty_card.top() + 16.0),
                    galley,
                    Color32::from_white_alpha(204),
                );
                y += empty_h + 12.0;
            }
        }

        let content_bottom = (y - 12.0 + scroll).max(body_rect.top() + 16.0);
        let max_scroll = (content_bottom - (body_rect.bottom() - 16.0)).max(0.0);
        self.lightbox_panel_max_scroll = max_scroll;
        self.lightbox_panel_scroll = self.lightbox_panel_scroll.clamp(0.0, max_scroll);
        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(panel_rect.right() - 4.0, body_rect.top() + 4.0),
                Vec2::new(3.0, body_rect.height() - 8.0),
            );
            widgets::fill_rounded(base_painter, track, 1.5, Color32::from_white_alpha(18));
            let content_h = (content_bottom - body_rect.top()).max(1.0);
            let thumb_h = widgets::scrollbar_thumb_height(
                track.height(),
                body_rect.height(),
                content_h,
                18.0,
            );
            let thumb_y = track.top()
                + (track.height() - thumb_h)
                    * (self.lightbox_panel_scroll / max_scroll).clamp(0.0, 1.0);
            widgets::fill_rounded(
                base_painter,
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(3.0, thumb_h)),
                1.5,
                Color32::from_white_alpha(90),
            );
            if !blocked {
                let drag = body_ui.interact(
                    track.expand2(Vec2::new(4.0, 0.0)),
                    Id::unique("lightbox-panel-scrollbar"),
                    Sense::click_and_drag(),
                );
                if drag.dragged() || drag.clicked() {
                    if let Some(pointer) = ctx.input(|input| input.pointer.interact_pos()) {
                        let ratio =
                            ((pointer.y - track.top()) / track.height().max(1.0)).clamp(0.0, 1.0);
                        self.lightbox_panel_scroll = ratio * max_scroll;
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_lightbox_tags_popover(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        area: Rect,
        tags_rect: Rect,
        item: &GalleryImage,
        tag_list: &[Tag],
        assigned: &[String],
    ) {
        let current: Vec<&Tag> = tag_list
            .iter()
            .filter(|tag| assigned.iter().any(|id| id == &tag.id))
            .collect();
        let available: Vec<&Tag> = tag_list
            .iter()
            .filter(|tag| !assigned.iter().any(|id| id == &tag.id))
            .collect();
        let popover_w = 288.0;
        let inner_w = popover_w - 24.0;
        let popover_right = tags_rect.right().min(area.right() - 16.0);
        let popover_left = popover_right - popover_w;
        let popover_top = tags_rect.bottom() + 8.0;
        let mut layout: Vec<(&Tag, Rect, bool)> = Vec::new();
        let mut cursor_y = 12.0;
        if !current.is_empty() {
            cursor_y += 20.0;
            let mut x = 0.0;
            let mut row_y = cursor_y;
            for tag in &current {
                let name_galley = widgets::single_line(
                    painter,
                    &tag.name,
                    fonts::regular(12.0),
                    Color32::WHITE,
                    180.0,
                );
                let badge_w = (name_galley.size().x + 16.0 + 18.0).min(inner_w);
                if x > 0.0 && x + badge_w > inner_w {
                    x = 0.0;
                    row_y += 24.0 + 8.0;
                }
                layout.push((
                    *tag,
                    Rect::from_min_size(egui::pos2(x, row_y), Vec2::new(badge_w, 24.0)),
                    true,
                ));
                x += badge_w + 8.0;
            }
            cursor_y = row_y + 24.0 + 12.0;
        }
        if !available.is_empty() {
            cursor_y += 20.0;
            let mut x = 0.0;
            let mut row_y = cursor_y;
            for tag in &available {
                let name_galley = widgets::single_line(
                    painter,
                    &tag.name,
                    fonts::regular(12.0),
                    Color32::WHITE,
                    200.0,
                );
                let badge_w = (name_galley.size().x + 16.0).min(inner_w);
                if x > 0.0 && x + badge_w > inner_w {
                    x = 0.0;
                    row_y += 24.0 + 8.0;
                }
                layout.push((
                    *tag,
                    Rect::from_min_size(egui::pos2(x, row_y), Vec2::new(badge_w, 24.0)),
                    false,
                ));
                x += badge_w + 8.0;
            }
            cursor_y = row_y + 24.0 + 12.0;
        }
        if current.is_empty() && available.is_empty() {
            cursor_y += 40.0;
        }
        let popover_h = cursor_y.max(48.0);
        let popover_top = popover_top.min(area.bottom() - 16.0 - popover_h);
        let popover = Rect::from_min_size(
            egui::pos2(popover_left, popover_top),
            Vec2::new(popover_w, popover_h),
        );
        widgets::soft_shadow(painter, popover, 12.0, 0.6);
        widgets::fill_rounded(painter, popover, 12.0, Color32::from_rgb(24, 24, 28));
        widgets::stroke_rounded(painter, popover, 12.0, Color32::from_white_alpha(26), 1.0);
        let mut label_y = popover.top() + 12.0;
        if !current.is_empty() {
            painter.text(
                egui::pos2(popover.left() + 12.0, label_y + 7.0),
                Align2::LEFT_CENTER,
                "当前标签",
                fonts::regular(12.0),
                Color32::from_white_alpha(153),
            );
            label_y += 20.0;
        }
        if !available.is_empty() {
            let current_rows = layout
                .iter()
                .filter(|(_, _, is_current)| *is_current)
                .map(|(_, rect, _)| rect.bottom())
                .fold(label_y, f32::max);
            if !current.is_empty() {
                label_y = current_rows + 12.0;
            }
            painter.text(
                egui::pos2(popover.left() + 12.0, label_y + 7.0),
                Align2::LEFT_CENTER,
                "添加标签",
                fonts::regular(12.0),
                Color32::from_white_alpha(153),
            );
        }
        if current.is_empty() && available.is_empty() {
            painter.text(
                egui::pos2(popover.center().x, popover.center().y),
                Align2::CENTER_CENTER,
                "暂无可用标签，请先在侧边栏创建标签",
                fonts::regular(13.0),
                Color32::from_white_alpha(153),
            );
        }
        let mut action: Option<(String, bool)> = None;
        for (tag, rel_rect, is_current) in &layout {
            let rect = Rect::from_min_size(
                egui::pos2(
                    popover.left() + 12.0 + rel_rect.left(),
                    popover.top() + rel_rect.top(),
                ),
                rel_rect.size(),
            );
            let response = ui.interact(
                rect,
                Id::unique(("lightbox-tag-popover", &tag.id, *is_current)),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let color = parse_tag_color(&tag.color);
            widgets::fill_rounded(painter, rect, 12.0, color);
            let name_galley = widgets::single_line(
                painter,
                &tag.name,
                fonts::regular(12.0),
                Color32::WHITE,
                rect.width() - if *is_current { 34.0 } else { 16.0 },
            );
            painter.galley(
                egui::pos2(
                    rect.left() + 8.0,
                    rect.center().y - name_galley.size().y / 2.0,
                ),
                name_galley,
                Color32::WHITE,
            );
            if *is_current {
                self.paint_icon(
                    ctx,
                    painter,
                    "X",
                    Rect::from_center_size(
                        egui::pos2(rect.right() - 12.0, rect.center().y),
                        Vec2::splat(12.0),
                    ),
                    Color32::WHITE,
                );
            }
            if response.clicked() {
                action = Some((tag.id.clone(), *is_current));
            }
        }
        if let Some((tag_id, is_current)) = action {
            let result = if is_current {
                comfy_core::library::remove_tag_from_image(&self.data_dir, &item.rel_path, &tag_id)
            } else {
                comfy_core::library::add_tag_to_image(&self.data_dir, &item.rel_path, &tag_id)
            };
            match result {
                Ok(_) => {
                    self.image_tags = comfy_core::library::load_image_tags(&self.data_dir);
                    self.refresh_page(ctx);
                    ctx.request_repaint();
                }
                Err(error) => self.set_status(format!("更新标签失败：{error}")),
            }
        }
    }

    fn draw_stack_fan(&mut self, ctx: &Context, ui: &mut Ui, viewer: Rect, blocked: bool) {
        let Some(primary) = self.lightbox_items.get(self.lightbox_index).cloned() else {
            return;
        };
        if !primary.is_stack_primary || primary.stack_count <= 1 {
            return;
        }
        let mut items: Vec<GalleryImage> = Vec::with_capacity(1 + primary.stack_children.len());
        items.push(primary.clone());
        items.extend(primary.stack_children.iter().cloned());
        let total = items.len();
        if total <= 1 {
            return;
        }
        let active = self.lightbox_stack_index.min(total - 1);
        let max_visible = 9usize;
        let (start, count) = if total <= max_visible {
            (0, total)
        } else {
            let mut start = active.saturating_sub(max_visible / 2);
            if start + max_visible > total {
                start = total - max_visible;
            }
            (start, max_visible)
        };
        let visible: Vec<(usize, GalleryImage)> = (start..start + count)
            .map(|index| (index, items[index].clone()))
            .collect();
        let painter = ui.painter().with_clip_rect(viewer);
        let card_w = 38.0;
        let card_h = 60.0;
        let base_bottom = viewer.bottom() - 72.0;
        let label_y = base_bottom - card_h - 22.0;
        let stage_w_expanded = (count.saturating_sub(1)) as f32 * 38.0 + card_w + 28.0;
        let hover_rect = Rect::from_center_size(
            egui::pos2(viewer.center().x, base_bottom - card_h / 2.0 - 8.0),
            Vec2::new(stage_w_expanded.max(120.0) + 24.0, card_h + 48.0),
        );
        let expanded = ctx
            .pointer_hover_pos()
            .map(|pointer| hover_rect.contains(pointer))
            .unwrap_or(false);
        let spread = if expanded { 38.0 } else { 14.0 };
        painter.text(
            egui::pos2(viewer.center().x - 6.0, label_y),
            Align2::RIGHT_CENTER,
            "连拍组",
            fonts::bold(10.5),
            Color32::from_white_alpha(191),
        );
        painter.text(
            egui::pos2(viewer.center().x + 6.0, label_y),
            Align2::LEFT_CENTER,
            format!("{} / {}", active + 1, total),
            fonts::mono(11.0),
            Color32::from_white_alpha(204),
        );
        let center = (count as f32 - 1.0) / 2.0;
        let mut order: Vec<(usize, usize, f32)> = visible
            .iter()
            .enumerate()
            .map(|(position, (index, _))| {
                let distance = position as f32 - center;
                let z = 100.0 - (distance.abs() * 2.0).round();
                (position, *index, z)
            })
            .collect();
        order.sort_by(|left, right| {
            left.2
                .partial_cmp(&right.2)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut clicked: Option<usize> = None;
        for (position, index, _) in order {
            let distance = position as f32 - center;
            let is_active = index == active;
            let lift = distance.abs() * if expanded { 3.0 } else { 5.0 };
            let rotate = distance * if expanded { 1.8 } else { 1.2 };
            let scale = if is_active { 1.18 } else { 1.0 };
            let center_pos = egui::pos2(
                viewer.center().x + distance * spread,
                base_bottom - card_h / 2.0 - lift,
            );
            let size = Vec2::new(card_w, card_h) * scale;
            let hit_rect = Rect::from_center_size(center_pos, size);
            let response = if blocked {
                None
            } else {
                Some(ui.interact(hit_rect, Id::unique(("stack-fan", index)), Sense::click()))
            };
            let hovered = response
                .as_ref()
                .map(|value| value.hovered())
                .unwrap_or(false);
            if hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let (sin, cos) = rotate.to_radians().sin_cos();
            let rotate_point = |point: Vec2| {
                Vec2::new(point.x * cos - point.y * sin, point.x * sin + point.y * cos)
            };
            let half = size / 2.0;
            let corners = [
                center_pos + rotate_point(Vec2::new(-half.x, -half.y)),
                center_pos + rotate_point(Vec2::new(half.x, -half.y)),
                center_pos + rotate_point(Vec2::new(half.x, half.y)),
                center_pos + rotate_point(Vec2::new(-half.x, half.y)),
            ];
            let texture = self
                .thumbs
                .get(&items[index].rel_path)
                .map(|handle| (handle.id(), handle.resolution_vec2()));
            if let Some((texture_id, texture_size)) = texture {
                let uv = cover_uv(texture_size, size);
                let mut mesh = egui::Mesh {
                    texture_id,
                    ..Default::default()
                };
                let uvs = [
                    uv.left_top(),
                    uv.right_top(),
                    uv.right_bottom(),
                    uv.left_bottom(),
                ];
                for (corner, uv) in corners.iter().zip(uvs.iter()) {
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: *corner,
                        uv: *uv,
                        color: Color32::WHITE,
                    });
                }
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                painter.add(egui::Shape::mesh(mesh));
            } else {
                painter.add(egui::Shape::convex_polygon(
                    corners.to_vec(),
                    Color32::from_black_alpha(153),
                    Stroke::NONE,
                ));
            }
            let border = if is_active {
                Color32::from_rgb(96, 165, 250)
            } else if hovered {
                Color32::from_white_alpha(153)
            } else {
                Color32::from_white_alpha(64)
            };
            painter.add(egui::Shape::closed_line(
                corners.to_vec(),
                Stroke::new(if is_active { 2.0 } else { 1.0 }, border),
            ));
            if is_active {
                widgets::radial_glow(
                    &painter,
                    center_pos,
                    46.0,
                    Color32::from_rgb(96, 165, 250),
                    0.35,
                );
            }
            if response
                .as_ref()
                .map(|value| value.clicked())
                .unwrap_or(false)
            {
                clicked = Some(index);
            }
        }
        if let Some(index) = clicked {
            self.lightbox_stack_index = index;
            self.preview = None;
            self.preview_request = None;
        }
    }

    fn draw_lightbox_overview(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let Some(current) = self.current_lightbox_display() else {
            return;
        };
        let mode = self.lightbox_overview_mode;
        let stack_key = |img: &GalleryImage| -> String {
            if !img.prompt.trim().is_empty() {
                let model = if img.model.is_empty() {
                    "unknown"
                } else {
                    img.model.as_str()
                };
                let prompt: String = img.prompt.chars().take(100).collect();
                format!("meta_{model}_{prompt}")
            } else {
                let (stem, ext) = img.name.rsplit_once('.').unwrap_or((&img.name, ""));
                let trimmed = stem
                    .trim_end_matches('_')
                    .trim_end_matches(|ch: char| ch.is_ascii_digit())
                    .trim_end_matches('_');
                format!("name_{trimmed}.{ext}")
            }
        };
        let key_of = |img: &GalleryImage| -> String {
            match mode {
                LightboxOverviewMode::Day => {
                    let key = image_date_key(img);
                    if key.is_empty() {
                        "__unknown__".to_owned()
                    } else {
                        key
                    }
                }
                LightboxOverviewMode::Model => {
                    if img.model.trim().is_empty() {
                        "__unknown__".to_owned()
                    } else {
                        img.model.clone()
                    }
                }
                LightboxOverviewMode::Prompt => {
                    if img.prompt.trim().is_empty() {
                        "__unknown__".to_owned()
                    } else {
                        img.prompt.clone()
                    }
                }
                LightboxOverviewMode::Stack => stack_key(img),
            }
        };
        let target_key = key_of(&current);
        let cache_key = format!(
            "{:?}|{}|{}",
            mode,
            current.rel_path,
            self.lightbox_items.len()
        );
        if cache_key != self.lightbox_overview_cache_key {
            let mut indices: Vec<usize> = self
                .lightbox_items
                .iter()
                .enumerate()
                .filter(|(_, img)| key_of(img) == target_key)
                .map(|(index, _)| index)
                .collect();
            if mode == LightboxOverviewMode::Stack {
                indices.sort_by(|left, right| {
                    self.lightbox_items[*right]
                        .mod_time
                        .cmp(&self.lightbox_items[*left].mod_time)
                });
            }
            self.lightbox_overview_entries = indices;
            self.lightbox_overview_cache_key = cache_key;
        }
        let entries: Vec<usize> = self.lightbox_overview_entries.clone();
        let label = match mode {
            LightboxOverviewMode::Day => {
                if target_key == "__unknown__" {
                    "未识别".to_owned()
                } else {
                    target_key.clone()
                }
            }
            LightboxOverviewMode::Model | LightboxOverviewMode::Prompt => {
                if target_key == "__unknown__" {
                    "未识别".to_owned()
                } else {
                    truncate_overview_label(&target_key, 36)
                }
            }
            LightboxOverviewMode::Stack => "当前连拍组".to_owned(),
        };
        ui.interact(
            area,
            Id::unique("lightbox-overview-backdrop"),
            Sense::click(),
        );
        let painter = ui.painter().with_clip_rect(area);
        painter.rect_filled(area, 0.0, Color32::from_black_alpha(252));
        let header = Rect::from_min_size(area.min, Vec2::new(area.width(), 64.0));
        let title_galley = painter.layout_no_wrap(
            "批次概览".to_owned(),
            fonts::bold(13.0),
            Color32::from_white_alpha(217),
        );
        let title_x = area.left() + 24.0;
        painter.galley(
            egui::pos2(title_x, header.center().y - title_galley.size().y / 2.0),
            title_galley.clone(),
            Color32::from_white_alpha(217),
        );
        let label_x = title_x + title_galley.size().x + 12.0;
        let label_galley = widgets::single_line(
            &painter,
            &format!("{} · {} 张", label, entries.len()),
            fonts::mono(11.0),
            Color32::from_white_alpha(178),
            (area.right() - 330.0 - label_x).max(120.0),
        );
        painter.galley(
            egui::pos2(label_x, header.center().y - label_galley.size().y / 2.0),
            label_galley,
            Color32::from_white_alpha(178),
        );
        let close_rect = Rect::from_center_size(
            egui::pos2(area.right() - 36.0, header.center().y),
            Vec2::splat(32.0),
        );
        let tabs_width = 4.0 * 60.0 + 4.0;
        let tabs_rect = Rect::from_min_size(
            egui::pos2(
                close_rect.left() - 12.0 - tabs_width,
                header.center().y - 14.0,
            ),
            Vec2::new(tabs_width, 28.0),
        );
        widgets::fill_rounded(&painter, tabs_rect, 14.0, Color32::from_white_alpha(12));
        widgets::stroke_rounded(
            &painter,
            tabs_rect,
            14.0,
            Color32::from_white_alpha(26),
            1.0,
        );
        let modes = [
            (LightboxOverviewMode::Day, "同日"),
            (LightboxOverviewMode::Model, "同模型"),
            (LightboxOverviewMode::Prompt, "同提示词"),
            (LightboxOverviewMode::Stack, "连拍组"),
        ];
        let mut clicked_mode: Option<LightboxOverviewMode> = None;
        for (index, (option, option_label)) in modes.iter().enumerate() {
            let tab_rect = Rect::from_min_size(
                egui::pos2(
                    tabs_rect.left() + 2.0 + index as f32 * 56.0,
                    tabs_rect.top() + 2.0,
                ),
                Vec2::new(58.0, 24.0),
            );
            let response = ui.interact(
                tab_rect,
                Id::unique(("overview-mode", index)),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let active = mode == *option;
            if active {
                widgets::fill_rounded(&painter, tab_rect, 12.0, Color32::from_white_alpha(38));
            }
            painter.text(
                tab_rect.center(),
                Align2::CENTER_CENTER,
                *option_label,
                if active {
                    fonts::bold(11.0)
                } else {
                    fonts::regular(11.0)
                },
                if active {
                    Color32::WHITE
                } else {
                    Color32::from_white_alpha(140)
                },
            );
            if response.clicked() && !active {
                clicked_mode = Some(*option);
            }
        }
        if let Some(next_mode) = clicked_mode {
            self.lightbox_overview_mode = next_mode;
            self.lightbox_overview_scroll = 0.0;
        }
        let close_response = ui.interact(close_rect, Id::unique("overview-close"), Sense::click());
        if close_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            widgets::fill_rounded(&painter, close_rect, 16.0, Color32::from_white_alpha(26));
        }
        self.paint_icon(
            ctx,
            &painter,
            "X",
            Rect::from_center_size(close_rect.center(), Vec2::splat(16.0)),
            Color32::from_white_alpha(if close_response.hovered() { 255 } else { 160 }),
        );
        if close_response.clicked() {
            self.lightbox_overview_open = false;
            return;
        }

        let grid_rect = Rect::from_min_max(
            egui::pos2(area.left() + 24.0, header.bottom()),
            egui::pos2(area.right() - 24.0, area.bottom() - 24.0),
        );
        if entries.is_empty() {
            painter.text(
                grid_rect.center(),
                Align2::CENTER_CENTER,
                "当前批次没有可展示的图片",
                fonts::regular(12.0),
                Color32::from_white_alpha(178),
            );
            return;
        }
        let gap = 8.0;
        let columns = (((grid_rect.width() + gap) / (112.0 + gap)).floor() as usize).max(1);
        let card_w =
            ((grid_rect.width() - gap * (columns as f32 - 1.0)) / columns as f32).max(60.0);
        let card_h = card_w;
        let rows = entries.len().div_ceil(columns);
        let content_h = rows as f32 * card_h + (rows.saturating_sub(1)) as f32 * gap;
        let max_scroll = (content_h - grid_rect.height()).max(0.0);
        let pointer = ctx.pointer_hover_pos();
        let wheel_delta = ctx.input(|input| input.smooth_scroll_delta.y);
        if let Some(pointer) = pointer {
            if grid_rect.contains(pointer) && wheel_delta.abs() > 0.0 {
                self.lightbox_overview_scroll =
                    (self.lightbox_overview_scroll - wheel_delta).clamp(0.0, max_scroll);
            }
        }
        self.lightbox_overview_scroll = self.lightbox_overview_scroll.clamp(0.0, max_scroll);
        let grid_painter = ui.painter().with_clip_rect(grid_rect);
        let mut jump_index: Option<usize> = None;
        let mut clicked_card = false;
        for (position, index) in entries.iter().enumerate() {
            let row = position / columns;
            let col = position % columns;
            let card_rect = Rect::from_min_size(
                egui::pos2(
                    grid_rect.left() + col as f32 * (card_w + gap),
                    grid_rect.top() + row as f32 * (card_h + gap) - self.lightbox_overview_scroll,
                ),
                Vec2::new(card_w, card_h),
            );
            if card_rect.bottom() < grid_rect.top() || card_rect.top() > grid_rect.bottom() {
                continue;
            }
            let Some(img) = self.lightbox_items.get(*index).cloned() else {
                continue;
            };
            let response = ui.interact(
                card_rect,
                Id::unique(("overview-card", *index)),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            self.request_thumb(ctx, &img.rel_path);
            let texture = self
                .thumbs
                .get(&img.rel_path)
                .map(|handle| (handle.id(), handle.resolution_vec2()));
            if let Some((thumb_id, thumb_size)) = texture {
                let uv = cover_uv(thumb_size, card_rect.size());
                grid_painter.image(thumb_id, card_rect, uv, Color32::WHITE);
            } else {
                widgets::fill_rounded(&grid_painter, card_rect, 8.0, Color32::from_rgb(30, 30, 36));
                self.paint_icon(
                    ctx,
                    &grid_painter,
                    "ImageIcon",
                    Rect::from_center_size(card_rect.center(), Vec2::splat(24.0)),
                    Color32::from_gray(120),
                );
            }
            let is_current = *index == self.lightbox_index;
            if is_current {
                widgets::stroke_rounded(
                    &grid_painter,
                    card_rect.expand(2.0),
                    10.0,
                    Color32::from_rgba_unmultiplied(96, 165, 250, 110),
                    2.0,
                );
                widgets::stroke_rounded(
                    &grid_painter,
                    card_rect,
                    8.0,
                    Color32::from_rgb(96, 165, 250),
                    2.0,
                );
            } else if response.hovered() {
                widgets::stroke_rounded(
                    &grid_painter,
                    card_rect,
                    8.0,
                    Color32::from_white_alpha(110),
                    1.0,
                );
            } else {
                widgets::stroke_rounded(
                    &grid_painter,
                    card_rect,
                    8.0,
                    Color32::from_white_alpha(26),
                    1.0,
                );
            }
            if response.hovered() {
                let overlay = Rect::from_min_size(
                    egui::pos2(card_rect.left(), card_rect.bottom() - 22.0),
                    Vec2::new(card_rect.width(), 22.0),
                );
                grid_painter.rect_filled(overlay, 0.0, Color32::from_black_alpha(180));
                let name_galley = widgets::single_line(
                    &grid_painter,
                    &img.name,
                    fonts::regular(10.5),
                    Color32::from_white_alpha(220),
                    (card_rect.width() - 10.0).max(20.0),
                );
                grid_painter.galley(
                    egui::pos2(
                        overlay.left() + 5.0,
                        overlay.center().y - name_galley.size().y / 2.0,
                    ),
                    name_galley,
                    Color32::from_white_alpha(220),
                );
            }
            if response.clicked() {
                clicked_card = true;
                jump_index = Some(*index);
            }
        }
        if let Some(index) = jump_index {
            self.lightbox_index = index.min(self.lightbox_items.len().saturating_sub(1));
            self.lightbox_stack_index = 0;
            self.reset_lightbox_zoom();
            self.lightbox_panel_scroll = 0.0;
            self.lightbox_panel_max_scroll = 0.0;
            self.preview = None;
            self.preview_request = None;
            self.lightbox_overview_open = false;
            self.lightbox_overview_scroll = 0.0;
            return;
        }
        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(area.right() - 10.0, grid_rect.top()),
                Vec2::new(4.0, grid_rect.height()),
            );
            widgets::fill_rounded(&grid_painter, track, 2.0, Color32::from_white_alpha(24));
            let thumb_h = widgets::scrollbar_thumb_height(
                track.height(),
                grid_rect.height(),
                content_h,
                24.0,
            );
            let thumb_y = track.top()
                + (track.height() - thumb_h)
                    * (self.lightbox_overview_scroll / max_scroll).clamp(0.0, 1.0);
            let thumb =
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(4.0, thumb_h));
            widgets::fill_rounded(&grid_painter, thumb, 2.0, Color32::from_white_alpha(120));
        }
        let clicked = ctx.input(|input| input.pointer.primary_clicked());
        if clicked && !clicked_card {
            if let Some(pointer) = pointer {
                if grid_rect.contains(pointer) {
                    self.lightbox_overview_open = false;
                }
            }
        }
    }
}

fn truncate_overview_label(value: &str, max: usize) -> String {
    let text = value.trim();
    if text.chars().count() > max {
        let mut result: String = text.chars().take(max).collect();
        result.push('…');
        result
    } else {
        text.to_owned()
    }
}

fn prompt_debug_sections(
    debug: &comfy_core::types::PromptDebugInfo,
) -> Vec<(&'static str, &comfy_core::types::PromptSelectionDebug)> {
    let mut sections = Vec::new();
    if !debug.positive.selected_text.is_empty() || !debug.positive.candidates.is_empty() {
        sections.push(("正向解析", &debug.positive));
    }
    if !debug.negative.selected_text.is_empty() || !debug.negative.candidates.is_empty() {
        sections.push(("反向解析", &debug.negative));
    }
    sections
}

fn prompt_debug_strategy_label(strategy: &str) -> String {
    let label = match strategy {
        "preferred-key" => "优先字段",
        "semantic-key" => "语义字段",
        "mce-config" => "多角色编辑器",
        "direct-value" => "直接值",
        "fallback/fallback-positive-node" | "fallback/fallback-negative-node" => "全图兜底",
        "" => "未标记",
        other => other,
    };
    if let Some(inner) = strategy.strip_prefix("sdxl-tuple/") {
        let inner_label = match inner {
            "preferred-key" => "优先字段",
            "semantic-key" => "语义字段",
            "mce-config" => "多角色编辑器",
            "direct-value" => "直接值",
            other => other,
        };
        return format!("SDXL 回退 / {inner_label}");
    }
    if let Some(inner) = strategy.strip_prefix("fallback/") {
        let inner_label = match inner {
            "preferred-key" => "优先字段",
            "semantic-key" => "语义字段",
            "mce-config" => "多角色编辑器",
            "direct-value" => "直接值",
            other => other,
        };
        return format!("全图兜底 / {inner_label}");
    }
    label.to_owned()
}

fn prompt_debug_source_label(node_id: &str, class_type: &str, title: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !node_id.is_empty() {
        parts.push(format!("#{node_id}"));
    }
    if !title.is_empty() {
        parts.push(title.to_owned());
    }
    if !class_type.is_empty() {
        parts.push(class_type.to_owned());
    }
    parts.join(" ")
}

fn prompt_debug_source_text(
    node_id: &str,
    class_type: &str,
    title: &str,
    source_key: &str,
) -> String {
    let label = prompt_debug_source_label(node_id, class_type, title);
    if label.is_empty() {
        return String::new();
    }
    if source_key.is_empty() {
        format!("来源：{label}")
    } else {
        format!("来源：{label} / {source_key}")
    }
}

fn prompt_debug_section_height(
    painter: &egui::Painter,
    data: &comfy_core::types::PromptSelectionDebug,
    width: f32,
) -> f32 {
    let inner_w = width - 24.0;
    let mut height = 12.0 + 16.0;
    if !data.selected_text.is_empty() {
        let selected = widgets::wrapped_lh(
            painter,
            &data.selected_text,
            fonts::regular(12.0),
            Color32::from_white_alpha(230),
            inner_w - 16.0,
            8,
            20.0,
        );
        let source_text = prompt_debug_source_text(
            &data.source_node_id,
            &data.source_class,
            &data.source_title,
            &data.source_key,
        );
        let source_h = if source_text.is_empty() {
            0.0
        } else {
            widgets::wrapped_lh(
                painter,
                &source_text,
                fonts::regular(11.0),
                Color32::from_white_alpha(191),
                inner_w - 16.0,
                4,
                20.0,
            )
            .size()
            .y
        };
        height += 8.0 + 8.0 + 14.0 + 4.0 + selected.size().y;
        if source_h > 0.0 {
            height += 4.0 + source_h;
        }
        height += 8.0;
    }
    if !data.candidates.is_empty() {
        height += 8.0 + 14.0 + 8.0;
        for candidate in data.candidates.iter().take(5) {
            let text = widgets::wrapped_lh(
                painter,
                &candidate.text,
                fonts::regular(12.0),
                Color32::from_white_alpha(217),
                inner_w - 16.0,
                6,
                20.0,
            );
            let source_text = prompt_debug_source_text(
                &candidate.source_node_id,
                &candidate.source_class,
                &candidate.source_title,
                &candidate.source_key,
            );
            let source_h = if source_text.is_empty() {
                0.0
            } else {
                widgets::wrapped_lh(
                    painter,
                    &source_text,
                    fonts::regular(11.0),
                    Color32::from_white_alpha(191),
                    inner_w - 16.0,
                    4,
                    20.0,
                )
                .size()
                .y
            };
            height += 8.0 + 14.0 + 4.0 + text.size().y;
            if source_h > 0.0 {
                height += 4.0 + source_h;
            }
            height += 8.0 + 8.0;
        }
        height -= 8.0;
    }
    height + 12.0
}

fn draw_prompt_debug_section(
    ctx: &Context,
    painter: &egui::Painter,
    rect: Rect,
    label: &str,
    data: &comfy_core::types::PromptSelectionDebug,
) {
    widgets::fill_rounded(painter, rect, 8.0, Color32::from_white_alpha(13));
    widgets::stroke_rounded(painter, rect, 8.0, Color32::from_white_alpha(26), 1.0);
    let inner_x = rect.left() + 12.0;
    let inner_w = rect.width() - 24.0;
    let mut y = rect.top() + 12.0;
    painter.text(
        egui::pos2(inner_x, y + 8.0),
        Align2::LEFT_CENTER,
        label,
        fonts::bold(12.0),
        Color32::from_white_alpha(204),
    );
    let strategy = prompt_debug_strategy_label(&data.strategy);
    painter.text(
        egui::pos2(inner_x + inner_w, y + 8.0),
        Align2::RIGHT_CENTER,
        strategy,
        fonts::regular(11.0),
        Color32::from_white_alpha(191),
    );
    y += 16.0;
    if !data.selected_text.is_empty() {
        y += 8.0;
        let selected = widgets::wrapped_lh(
            painter,
            &data.selected_text,
            fonts::regular(12.0),
            Color32::from_white_alpha(230),
            inner_w - 16.0,
            8,
            20.0,
        );
        let source_text = prompt_debug_source_text(
            &data.source_node_id,
            &data.source_class,
            &data.source_title,
            &data.source_key,
        );
        let source_h = if source_text.is_empty() {
            0.0
        } else {
            widgets::wrapped_lh(
                painter,
                &source_text,
                fonts::regular(11.0),
                Color32::from_white_alpha(191),
                inner_w - 16.0,
                4,
                20.0,
            )
            .size()
            .y
        };
        let box_h = 8.0
            + 14.0
            + 4.0
            + selected.size().y
            + if source_h > 0.0 { 4.0 + source_h } else { 0.0 }
            + 8.0;
        let box_rect = Rect::from_min_size(egui::pos2(inner_x, y), Vec2::new(inner_w, box_h));
        widgets::fill_rounded(
            painter,
            box_rect,
            6.0,
            Color32::from_rgba_unmultiplied(52, 211, 153, 13),
        );
        widgets::stroke_rounded(
            painter,
            box_rect,
            6.0,
            Color32::from_rgba_unmultiplied(52, 211, 153, 51),
            1.0,
        );
        painter.text(
            egui::pos2(box_rect.left() + 8.0, box_rect.top() + 8.0 + 7.0),
            Align2::LEFT_CENTER,
            "当前命中",
            fonts::regular(11.0),
            Color32::from_rgba_unmultiplied(209, 250, 229, 178),
        );
        painter.galley(
            egui::pos2(box_rect.left() + 8.0, box_rect.top() + 8.0 + 14.0 + 4.0),
            selected.clone(),
            Color32::from_white_alpha(230),
        );
        if source_h > 0.0 {
            let source = widgets::wrapped_lh(
                painter,
                &source_text,
                fonts::regular(11.0),
                Color32::from_white_alpha(191),
                inner_w - 16.0,
                4,
                20.0,
            );
            painter.galley(
                egui::pos2(
                    box_rect.left() + 8.0,
                    box_rect.top() + 8.0 + 14.0 + 4.0 + selected.size().y + 4.0,
                ),
                source,
                Color32::from_white_alpha(191),
            );
        }
        y += box_h + 8.0;
    }
    if !data.candidates.is_empty() {
        painter.text(
            egui::pos2(inner_x, y + 7.0),
            Align2::LEFT_CENTER,
            "候选排序",
            fonts::regular(11.0),
            Color32::from_white_alpha(191),
        );
        y += 14.0 + 8.0;
        for candidate in data.candidates.iter().take(5) {
            let text = widgets::wrapped_lh(
                painter,
                &candidate.text,
                fonts::regular(12.0),
                Color32::from_white_alpha(217),
                inner_w - 16.0,
                6,
                20.0,
            );
            let source_text = prompt_debug_source_text(
                &candidate.source_node_id,
                &candidate.source_class,
                &candidate.source_title,
                &candidate.source_key,
            );
            let source_h = if source_text.is_empty() {
                0.0
            } else {
                widgets::wrapped_lh(
                    painter,
                    &source_text,
                    fonts::regular(11.0),
                    Color32::from_white_alpha(191),
                    inner_w - 16.0,
                    4,
                    20.0,
                )
                .size()
                .y
            };
            let card_h = 8.0
                + 14.0
                + 4.0
                + text.size().y
                + if source_h > 0.0 { 4.0 + source_h } else { 0.0 }
                + 8.0;
            let card_rect = Rect::from_min_size(egui::pos2(inner_x, y), Vec2::new(inner_w, card_h));
            widgets::fill_rounded(painter, card_rect, 6.0, Color32::from_black_alpha(51));
            widgets::stroke_rounded(painter, card_rect, 6.0, Color32::from_white_alpha(26), 1.0);
            painter.text(
                egui::pos2(card_rect.left() + 8.0, card_rect.top() + 8.0 + 7.0),
                Align2::LEFT_CENTER,
                prompt_debug_strategy_label(&candidate.strategy),
                fonts::regular(11.0),
                Color32::from_white_alpha(191),
            );
            painter.text(
                egui::pos2(card_rect.right() - 8.0, card_rect.top() + 8.0 + 7.0),
                Align2::RIGHT_CENTER,
                format!("分数 {}", candidate.score),
                fonts::regular(11.0),
                Color32::from_white_alpha(178),
            );
            painter.galley(
                egui::pos2(card_rect.left() + 8.0, card_rect.top() + 8.0 + 14.0 + 4.0),
                text.clone(),
                Color32::from_white_alpha(217),
            );
            if source_h > 0.0 {
                let source = widgets::wrapped_lh(
                    painter,
                    &source_text,
                    fonts::regular(11.0),
                    Color32::from_white_alpha(191),
                    inner_w - 16.0,
                    4,
                    20.0,
                );
                painter.galley(
                    egui::pos2(
                        card_rect.left() + 8.0,
                        card_rect.top() + 8.0 + 14.0 + 4.0 + text.size().y + 4.0,
                    ),
                    source,
                    Color32::from_white_alpha(191),
                );
            }
            y += card_h + 8.0;
        }
    }
    let _ = ctx;
}

fn glow_color(color: Color32) -> Color32 {
    let peak = color.r().max(color.g()).max(color.b()).max(1) as f32;
    let gain = (255.0 / peak).min(2.2);
    Color32::from_rgb(
        (color.r() as f32 * gain).min(255.0) as u8,
        (color.g() as f32 * gain).min(255.0) as u8,
        (color.b() as f32 * gain).min(255.0) as u8,
    )
}
