use egui::{Align2, Color32, Context, CornerRadius, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::gallery::{image_date_key, GalleryImage};
use comfy_core::types::Tag;
use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::proto_common::{cover_uv, parse_tag_color};
use crate::samples::{accent_for, make_image, seed_from_key, DEMO_PREFIX};
use crate::worker::WorkerRequest;
use crate::{
    format_size, GateScreen, LightboxOverviewMode, Modal, PreviewTexture, PromptEditorTab,
    PrototypeApp,
};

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
        self.lightbox_index = (current + delta).rem_euclid(len as isize) as usize;
        self.lightbox_stack_index = 0;
        self.reset_lightbox_zoom();
        self.lightbox_panel_scroll = 0.0;
        self.lightbox_panel_max_scroll = 0.0;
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
        self.preview = None;
        self.preview_request = None;
    }

    pub fn draw_lightbox(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        if self.lightbox_items.is_empty() {
            self.gate = self.lightbox_return;
            return;
        }
        // keyboard navigation
        if ctx.input(|input| input.key_pressed(egui::Key::Space)) {
            self.lightbox_overview_open = !self.lightbox_overview_open;
            self.lightbox_overview_scroll = 0.0;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            if self.lightbox_overview_open {
                self.lightbox_overview_open = false;
                return;
            }
            self.gate = self.lightbox_return;
            self.preview = None;
            return;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowRight)) {
            self.lightbox_step(1);
        }
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowLeft)) {
            self.lightbox_step(-1);
        }
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowUp)) {
            self.lightbox_stack_step(-1);
        }
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowDown)) {
            self.lightbox_stack_step(1);
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Num0) && input.modifiers.ctrl) {
            self.reset_lightbox_zoom();
        }
        self.lightbox_index %= self.lightbox_items.len();
        self.ensure_preview(ctx);

        let item: GalleryImage = self
            .current_lightbox_display()
            .unwrap_or_else(|| self.lightbox_items[self.lightbox_index].clone());
        let detail = self.metadata_details.get(&item.rel_path).cloned();
        self.ensure_details(&item.rel_path);

        // filmstrip window: make sure thumbnails for the visible strip are requested
        let strip_start = self
            .lightbox_index
            .saturating_sub(4)
            .min(self.lightbox_items.len().saturating_sub(9));
        let strip_items: Vec<GalleryImage> = self
            .lightbox_items
            .iter()
            .enumerate()
            .skip(strip_start)
            .take(9)
            .map(|(_, entry)| entry.clone())
            .collect();
        for strip_item in &strip_items {
            self.request_thumb(ctx, &strip_item.rel_path);
        }
        for rel_path in self.lightbox_stack_visible_rels() {
            self.request_thumb(ctx, &rel_path);
        }

        let accent = accent_for(seed_from_key(&item.rel_path));
        let positive = if !item.prompt.trim().is_empty() {
            item.prompt.clone()
        } else if let Some(detail) = &detail {
            if !detail.positive.trim().is_empty() {
                detail.positive.clone()
            } else if !detail.prompt.trim().is_empty() {
                detail.prompt.clone()
            } else {
                "（此图片没有内嵌提示词元数据）".to_owned()
            }
        } else {
            "（正在读取元数据…）".to_owned()
        };
        let negative = if !item.negative.trim().is_empty() {
            item.negative.clone()
        } else if let Some(detail) = &detail {
            if !detail.negative.trim().is_empty() {
                detail.negative.clone()
            } else {
                "（无反向提示词）".to_owned()
            }
        } else {
            "（无反向提示词）".to_owned()
        };

        let painter = ui.painter().with_clip_rect(area);
        painter.rect_filled(area, 0.0, Color32::from_rgb(7, 7, 9));

        // ambient glow from the current image's dominant color
        widgets::radial_glow(
            &painter,
            egui::pos2(area.center().x, area.top() + area.height() * 0.36),
            area.width() * 0.46,
            accent,
            0.30,
        );
        widgets::radial_glow(
            &painter,
            egui::pos2(area.center().x - 260.0, area.top() + area.height() * 0.58),
            area.width() * 0.24,
            accent,
            0.16,
        );

        // top bar
        let close_rect = Rect::from_min_size(area.min + Vec2::new(20.0, 16.0), Vec2::splat(36.0));
        if self.icon_button(ctx, ui, close_rect, "X", "lightbox-close") {
            self.gate = self.lightbox_return;
            self.preview = None;
            return;
        }
        painter.text(
            egui::pos2(close_rect.right() + 12.0, close_rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            &item.name,
            fonts::bold(14.0),
            Color32::from_rgb(244, 244, 245),
        );
        let resolution_text = if item.width > 0 && item.height > 0 {
            format!("{}×{}", item.width, item.height)
        } else {
            "读取中".to_owned()
        };
        painter.text(
            egui::pos2(close_rect.right() + 12.0, close_rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            if (self.lightbox_zoom - 1.0).abs() > 0.001 {
                format!(
                    "{} / {} · {} · {} · {:.0}%",
                    self.lightbox_index + 1,
                    self.lightbox_items.len(),
                    resolution_text,
                    format_size(item.size),
                    self.lightbox_zoom * 100.0
                )
            } else {
                format!(
                    "{} / {} · {} · {}",
                    self.lightbox_index + 1,
                    self.lightbox_items.len(),
                    resolution_text,
                    format_size(item.size)
                )
            },
            fonts::regular(11.0),
            Color32::from_gray(150),
        );

        let favorite = self.is_favorite(&item.rel_path);
        let toolbar_icons = [
            "Heart",
            "FileImage",
            "FolderOpen",
            "Copy",
            "Info",
            "Trash2",
            "Sparkles",
            "FileJson",
            "Download",
        ];
        let mut toolbar_action: Option<&str> = None;
        for (icon_index, icon) in toolbar_icons.iter().enumerate() {
            let center = egui::pos2(
                area.right() - 26.0 - icon_index as f32 * 44.0,
                close_rect.center().y,
            );
            let button_rect = Rect::from_center_size(center, Vec2::splat(36.0));
            let response = ui.interact(
                button_rect,
                Id::unique(("lightbox-tool", icon_index)),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                widgets::fill_rounded(&painter, button_rect, 10.0, Color32::from_white_alpha(18));
            }
            let color = if *icon == "Heart" && favorite {
                Color32::from_rgb(248, 113, 113)
            } else {
                Color32::from_gray(220)
            };
            self.paint_icon(
                ctx,
                &painter,
                icon,
                Rect::from_center_size(center, Vec2::splat(17.0)),
                color,
            );
            if response.clicked() {
                toolbar_action = Some(icon);
            }
        }
        match toolbar_action {
            Some("Heart") => {
                self.toggle_favorite(&item.rel_path);
                self.refresh_page(ctx);
            }
            Some("FileImage") => {
                self.open_image_location(&item.rel_path);
            }
            Some("FolderOpen") => {
                self.open_favorite_groups_modal(&item.rel_path, &item.name);
            }
            Some("Copy") => {
                if !positive.starts_with('（') {
                    ctx.copy_text(positive.clone());
                }
            }
            Some("Info") => {
                let summary = format!(
                    "{} · {}×{} · {} · {} · seed {} · steps {} · cfg {}",
                    item.name,
                    item.width,
                    item.height,
                    if item.model.trim().is_empty() {
                        "未知模型"
                    } else {
                        item.model.as_str()
                    },
                    if item.sampler.trim().is_empty() {
                        "未知采样器"
                    } else {
                        item.sampler.as_str()
                    },
                    detail
                        .as_ref()
                        .map(|value| value.seed.as_str())
                        .unwrap_or("—"),
                    detail
                        .as_ref()
                        .map(|value| value.steps.as_str())
                        .unwrap_or("—"),
                    detail
                        .as_ref()
                        .map(|value| value.cfg.as_str())
                        .unwrap_or("—"),
                );
                ctx.copy_text(summary);
            }
            Some("Download") => {
                let source = if !item.abs_path.as_os_str().is_empty() {
                    item.abs_path.clone()
                } else if let Some(root) = &self.root_dir {
                    root.join(&item.rel_path)
                } else {
                    std::path::PathBuf::new()
                };
                if source.as_os_str().is_empty() || !source.exists() {
                    self.set_status("下载失败：找不到源文件");
                } else {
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
            }
            Some("FileJson") => {
                let workflow = detail
                    .as_ref()
                    .map(|value| value.workflow.trim().to_owned())
                    .unwrap_or_default();
                if !workflow.is_empty() {
                    ctx.copy_text(workflow);
                    self.set_status("已复制 Workflow JSON");
                } else if let Some(value) = detail
                    .as_ref()
                    .map(|value| value.prompt.trim().to_owned())
                    .filter(|value| !value.is_empty())
                {
                    ctx.copy_text(value);
                    self.set_status("已复制 Prompt JSON");
                } else {
                    self.set_status("当前图片没有 Workflow / Prompt JSON");
                }
            }
            Some("Sparkles") => {
                if !positive.starts_with('（') {
                    self.prompt_positive = positive.clone();
                }
                if !negative.starts_with('（') {
                    self.prompt_negative = negative.clone();
                }
                self.prompt_editor = PromptEditorTab::Positive;
                self.gate = GateScreen::Prompt;
                self.preview = None;
                return;
            }
            Some("Trash2") => {
                self.modal = Some(crate::Modal::ConfirmDelete {
                    rel_path: item.rel_path.clone(),
                    name: item.name.clone(),
                });
            }
            _ => {}
        }

        painter.line_segment(
            [
                egui::pos2(area.left(), area.top() + 60.0),
                egui::pos2(area.right(), area.top() + 60.0),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(14)),
        );

        // main image geometry
        let filmstrip_h = 108.0;
        let usable_top = area.top() + 84.0;
        let usable_bottom = area.bottom() - filmstrip_h - 8.0;
        let target_h = ((usable_bottom - usable_top) * 0.74).clamp(320.0, 520.0);
        let aspect = if item.width > 0 && item.height > 0 {
            item.width as f32 / item.height as f32
        } else if let Some(preview) = &self.preview {
            let size = preview.handle.resolution_vec2();
            (size.x / size.y.max(1.0)).max(0.05)
        } else {
            0.75
        };
        let max_w = (area.width() * 0.42).max(240.0);
        let mut image_w = target_h * aspect;
        let mut image_h = target_h;
        if image_w > max_w {
            image_w = max_w;
            image_h = max_w / aspect.max(0.05);
        }
        let image_center = egui::pos2(area.center().x - 40.0, usable_top + image_h / 2.0);
        let image_rect = Rect::from_center_size(image_center, Vec2::new(image_w, image_h));
        let hud_left = image_rect.right() + 44.0;
        let viewer_rect = Rect::from_min_max(
            egui::pos2(area.left(), area.top() + 60.0),
            egui::pos2(area.right(), area.bottom() - filmstrip_h),
        );
        let image_clip_rect = Rect::from_min_max(
            viewer_rect.min,
            egui::pos2(
                (hud_left - 12.0).max(image_rect.right() + 24.0),
                viewer_rect.bottom(),
            ),
        );
        if !self.lightbox_overview_open {
            if let Some(pointer) = ctx.pointer_hover_pos() {
                if viewer_rect.contains(pointer) {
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
            }
            let primary_down = ctx.input(|input| input.pointer.primary_down());
            let pointer_in_viewer = ctx
                .pointer_hover_pos()
                .map(|pointer| viewer_rect.contains(pointer))
                .unwrap_or(false);
            if self.lightbox_zoom > 1.0 && primary_down && pointer_in_viewer {
                let delta = ctx.input(|input| input.pointer.delta());
                if delta != Vec2::ZERO {
                    self.lightbox_zoom_offset += delta;
                }
                self.lightbox_zoom_dragging = true;
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            } else {
                self.lightbox_zoom_dragging = false;
                if self.lightbox_zoom > 1.0 && pointer_in_viewer {
                    ctx.set_cursor_icon(egui::CursorIcon::Grab);
                }
            }
        }
        let draw_rect = Rect::from_center_size(
            image_center + self.lightbox_zoom_offset,
            Vec2::new(image_w, image_h) * self.lightbox_zoom,
        );

        if !self.lightbox_overview_open {
            let arrow_y = viewer_rect.center().y;
            for (arrow_rect, icon, id, delta) in [
                (
                    Rect::from_center_size(
                        egui::pos2(area.left() + 32.0, arrow_y),
                        Vec2::splat(44.0),
                    ),
                    "ChevronLeft",
                    "lightbox-prev",
                    -1isize,
                ),
                (
                    Rect::from_center_size(
                        egui::pos2(area.right() - 32.0, arrow_y),
                        Vec2::splat(44.0),
                    ),
                    "ChevronRight",
                    "lightbox-next",
                    1isize,
                ),
            ] {
                let response = ui.interact(arrow_rect, Id::unique(id), Sense::click());
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    widgets::fill_rounded(
                        &painter,
                        arrow_rect,
                        22.0,
                        Color32::from_white_alpha(28),
                    );
                } else {
                    widgets::fill_rounded(
                        &painter,
                        arrow_rect,
                        22.0,
                        Color32::from_white_alpha(14),
                    );
                }
                self.paint_icon(
                    ctx,
                    &painter,
                    icon,
                    Rect::from_center_size(arrow_rect.center(), Vec2::splat(22.0)),
                    Color32::from_gray(230),
                );
                if response.clicked() {
                    self.lightbox_step(delta);
                }
            }
        }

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
                widgets::soft_shadow(&painter, draw_rect, tokens::RADIUS_XL + 2.0, 0.9);
            }
            let clip_rect = draw_rect.intersect(image_clip_rect);
            ui.scope_builder(egui::UiBuilder::new().max_rect(clip_rect), |image_ui| {
                image_ui.set_clip_rect(clip_rect);
                egui::Image::new((texture_id, texture_size))
                    .corner_radius(CornerRadius::same(tokens::RADIUS_XL as u8 + 2))
                    .fit_to_exact_size(draw_rect.size())
                    .paint_at(image_ui, draw_rect);
            });
            if (self.lightbox_zoom - 1.0).abs() < 0.001 && self.lightbox_zoom_offset == Vec2::ZERO {
                widgets::reflection_quad(&painter, texture_id, draw_rect, 88.0, 0.30);
            }
        } else {
            widgets::soft_shadow(&painter, image_rect, tokens::RADIUS_XL + 2.0, 0.9);
            widgets::fill_rounded(
                &painter,
                image_rect,
                tokens::RADIUS_XL,
                Color32::from_rgb(22, 22, 26),
            );
            if let Some((texture_id, texture_size)) = thumb_texture {
                let clip_rect = draw_rect.intersect(image_clip_rect);
                ui.scope_builder(egui::UiBuilder::new().max_rect(clip_rect), |image_ui| {
                    image_ui.set_clip_rect(clip_rect);
                    egui::Image::new((texture_id, texture_size))
                        .corner_radius(CornerRadius::same(tokens::RADIUS_XL as u8 + 2))
                        .fit_to_exact_size(draw_rect.size())
                        .paint_at(image_ui, draw_rect);
                });
            } else {
                self.paint_icon(
                    ctx,
                    &painter,
                    "Image",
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
                egui::pos2(image_rect.center().x, image_rect.bottom() - 26.0),
                Vec2::new(132.0, 26.0),
            );
            widgets::fill_rounded(&painter, badge, 13.0, Color32::from_black_alpha(150));
            painter.text(
                badge.center(),
                Align2::CENTER_CENTER,
                loading_text,
                fonts::regular(11.0),
                Color32::from_gray(220),
            );
        }

        if (self.lightbox_zoom - 1.0).abs() > 0.001 || self.lightbox_zoom_offset != Vec2::ZERO {
            let reset_rect = Rect::from_min_size(
                egui::pos2(area.left() + 24.0, area.bottom() - filmstrip_h - 42.0),
                Vec2::new(96.0, 30.0),
            );
            let reset_response = ui.interact(
                reset_rect,
                Id::unique("lightbox-reset-zoom"),
                Sense::click(),
            );
            if reset_response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            widgets::fill_rounded(
                &painter,
                reset_rect,
                15.0,
                if reset_response.hovered() {
                    Color32::from_white_alpha(34)
                } else {
                    Color32::from_black_alpha(170)
                },
            );
            widgets::stroke_rounded(
                &painter,
                reset_rect,
                15.0,
                Color32::from_white_alpha(40),
                1.0,
            );
            painter.text(
                reset_rect.center(),
                Align2::CENTER_CENTER,
                "重置视图",
                fonts::regular(11.5),
                Color32::from_gray(230),
            );
            if reset_response.clicked() {
                self.reset_lightbox_zoom();
            }
        }

        // right HUD panel
        let panel_rect = Rect::from_min_max(
            egui::pos2(hud_left, image_rect.top() + 4.0),
            egui::pos2(hud_left + 248.0, area.bottom() - filmstrip_h - 4.0),
        );
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if panel_rect.contains(pointer) {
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
        let panel_scroll = self.lightbox_panel_scroll;
        let mut panel_content_bottom = image_rect.top() + 4.0;
        {
            let painter = painter.with_clip_rect(panel_rect);
            let hud_rect = Rect::from_min_size(
                egui::pos2(hud_left, image_rect.top() + 4.0 - panel_scroll),
                Vec2::new(248.0, 0.0),
            );
            let model_text = if !item.model.trim().is_empty() {
                item.model.clone()
            } else {
                "—".to_owned()
            };
            let lora_text = if !item.loras.is_empty() {
                item.loras.join(", ")
            } else {
                "—".to_owned()
            };
            let sampler_text = if !item.sampler.trim().is_empty() {
                item.sampler.clone()
            } else {
                "—".to_owned()
            };
            let scheduler_text = detail
                .as_ref()
                .map(|value| value.scheduler.clone())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| "—".to_owned());
            let seed_text = detail
                .as_ref()
                .map(|value| value.seed.clone())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| "—".to_owned());
            let steps_cfg_text = match &detail {
                Some(value) if !value.steps.is_empty() || !value.cfg.is_empty() => format!(
                    "{} / {}",
                    if value.steps.is_empty() {
                        "—"
                    } else {
                        &value.steps
                    },
                    if value.cfg.is_empty() {
                        "—"
                    } else {
                        &value.cfg
                    }
                ),
                _ => "— / —".to_owned(),
            };
            let hud_rows: [(&str, String); 6] = [
                ("模型", model_text),
                ("LoRA", lora_text),
                ("采样器", sampler_text),
                ("调度器", scheduler_text),
                ("种子", seed_text),
                ("步数 / CFG", steps_cfg_text),
            ];
            let hud_height = 56.0 + hud_rows.len() as f32 * 26.0 + 54.0;
            let hud_rect =
                Rect::from_min_size(hud_rect.min, Vec2::new(hud_rect.width(), hud_height));
            widgets::fill_rounded(
                &painter,
                hud_rect,
                tokens::RADIUS_XL,
                Color32::from_rgba_unmultiplied(22, 22, 26, 215),
            );
            widgets::stroke_rounded(
                &painter,
                hud_rect,
                tokens::RADIUS_XL,
                Color32::from_white_alpha(16),
                1.0,
            );
            painter.text(
                egui::pos2(hud_rect.left() + 16.0, hud_rect.top() + 16.0),
                Align2::LEFT_CENTER,
                "生成参数",
                fonts::bold(12.5),
                Color32::from_gray(190),
            );
            let mut row_y = hud_rect.top() + 44.0;
            for (label, display) in &hud_rows {
                painter.text(
                    egui::pos2(hud_rect.left() + 16.0, row_y),
                    Align2::LEFT_CENTER,
                    *label,
                    fonts::regular(11.5),
                    Color32::from_gray(140),
                );
                let galley = widgets::single_line(
                    &painter,
                    display,
                    fonts::regular(11.5),
                    Color32::from_gray(235),
                    140.0,
                );
                painter.galley(
                    egui::pos2(
                        hud_rect.right() - 16.0 - galley.size().x,
                        row_y - galley.size().y / 2.0,
                    ),
                    galley,
                    Color32::from_gray(235),
                );
                row_y += 26.0;
            }

            // primary action button inside HUD
            let action_rect = Rect::from_min_size(
                egui::pos2(hud_rect.left() + 16.0, hud_rect.bottom() - 44.0),
                Vec2::new(hud_rect.width() - 32.0, 30.0),
            );
            let action_response = ui.interact(
                action_rect,
                Id::unique("lightbox-use-prompt"),
                Sense::click(),
            );
            if action_response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            widgets::fill_rounded(&painter, action_rect, 10.0, Color32::from_gray(245));
            painter.text(
                action_rect.center(),
                Align2::CENTER_CENTER,
                "用此提示词",
                fonts::bold(12.0),
                Color32::from_rgb(24, 24, 27),
            );
            if action_response.clicked() && !positive.starts_with('（') {
                self.prompt_positive = positive.clone();
                self.prompt_editor = PromptEditorTab::Positive;
                self.gate = GateScreen::Prompt;
                self.preview = None;
                return;
            }

            // prompt card under HUD
            let prompt_card = Rect::from_min_size(
                egui::pos2(hud_rect.left(), hud_rect.bottom() + 14.0),
                Vec2::new(hud_rect.width(), 148.0),
            );
            if prompt_card.bottom() < area.bottom() - filmstrip_h {
                widgets::fill_rounded(
                    &painter,
                    prompt_card,
                    tokens::RADIUS_XL,
                    Color32::from_rgba_unmultiplied(22, 22, 26, 190),
                );
                widgets::stroke_rounded(
                    &painter,
                    prompt_card,
                    tokens::RADIUS_XL,
                    Color32::from_white_alpha(12),
                    1.0,
                );
                painter.text(
                    egui::pos2(prompt_card.left() + 16.0, prompt_card.top() + 18.0),
                    Align2::LEFT_CENTER,
                    "正向提示词",
                    fonts::bold(12.0),
                    Color32::from_gray(190),
                );
                let mut prompt_action: Option<(&str, &str)> = None;
                for (icon, id, action) in [
                    ("Copy", "lightbox-copy-positive", "copy-positive"),
                    ("Bookmark", "lightbox-save-positive", "save-positive"),
                ] {
                    let button_rect = Rect::from_center_size(
                        egui::pos2(
                            prompt_card.right()
                                - 20.0
                                - if action == "copy-positive" { 24.0 } else { 0.0 },
                            prompt_card.top() + 18.0,
                        ),
                        Vec2::splat(22.0),
                    );
                    let response = ui.interact(button_rect, Id::unique(id), Sense::click());
                    if response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        widgets::fill_rounded(
                            &painter,
                            button_rect,
                            6.0,
                            Color32::from_white_alpha(20),
                        );
                    }
                    self.paint_icon(
                        ctx,
                        &painter,
                        icon,
                        Rect::from_center_size(button_rect.center(), Vec2::splat(13.0)),
                        Color32::from_gray(180),
                    );
                    if response.clicked() {
                        prompt_action = Some((action, "positive"));
                    }
                }
                if let Some((action, kind)) = prompt_action {
                    if action.starts_with("copy") {
                        if !positive.starts_with('（') {
                            ctx.copy_text(positive.clone());
                            self.set_status("已复制正向提示词");
                        }
                    } else if !positive.starts_with('（') {
                        self.modal = Some(Modal::SaveTemplate {
                            name: format!("模板 {}", self.prompt_templates.len() + 1),
                            content: positive.clone(),
                            kind: kind.to_owned(),
                            error: None,
                        });
                    }
                }
                let galley = widgets::wrapped(
                    &painter,
                    &positive,
                    fonts::regular(11.5),
                    Color32::from_gray(200),
                    prompt_card.width() - 32.0,
                    4,
                );
                painter.galley(
                    egui::pos2(prompt_card.left() + 16.0, prompt_card.top() + 34.0),
                    galley,
                    Color32::from_gray(200),
                );

                let negative_card = Rect::from_min_size(
                    egui::pos2(prompt_card.left(), prompt_card.bottom() + 10.0),
                    Vec2::new(prompt_card.width(), 74.0),
                );
                if negative_card.bottom() < area.bottom() - filmstrip_h {
                    widgets::fill_rounded(
                        &painter,
                        negative_card,
                        tokens::RADIUS_LG,
                        Color32::from_rgba_unmultiplied(22, 22, 26, 150),
                    );
                    widgets::stroke_rounded(
                        &painter,
                        negative_card,
                        tokens::RADIUS_LG,
                        Color32::from_white_alpha(10),
                        1.0,
                    );
                    painter.text(
                        egui::pos2(negative_card.left() + 14.0, negative_card.top() + 15.0),
                        Align2::LEFT_CENTER,
                        "反向提示词",
                        fonts::bold(11.0),
                        Color32::from_gray(150),
                    );
                    let mut negative_action: Option<&str> = None;
                    for (icon, id, action) in [
                        ("Copy", "lightbox-copy-negative", "copy"),
                        ("Bookmark", "lightbox-save-negative", "save"),
                    ] {
                        let button_rect = Rect::from_center_size(
                            egui::pos2(
                                negative_card.right()
                                    - 18.0
                                    - if action == "copy" { 24.0 } else { 0.0 },
                                negative_card.top() + 15.0,
                            ),
                            Vec2::splat(20.0),
                        );
                        let response = ui.interact(button_rect, Id::unique(id), Sense::click());
                        if response.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            widgets::fill_rounded(
                                &painter,
                                button_rect,
                                6.0,
                                Color32::from_white_alpha(20),
                            );
                        }
                        self.paint_icon(
                            ctx,
                            &painter,
                            icon,
                            Rect::from_center_size(button_rect.center(), Vec2::splat(12.0)),
                            Color32::from_gray(170),
                        );
                        if response.clicked() {
                            negative_action = Some(action);
                        }
                    }
                    if let Some(action) = negative_action {
                        if action == "copy" {
                            if !negative.starts_with('（') {
                                ctx.copy_text(negative.clone());
                                self.set_status("已复制反向提示词");
                            }
                        } else if !negative.starts_with('（') {
                            self.modal = Some(Modal::SaveTemplate {
                                name: format!("模板 {}", self.prompt_templates.len() + 1),
                                content: negative.clone(),
                                kind: "negative".to_owned(),
                                error: None,
                            });
                        }
                    }
                    let galley = widgets::wrapped(
                        &painter,
                        &negative,
                        fonts::regular(11.0),
                        Color32::from_gray(150),
                        negative_card.width() - 28.0,
                        2,
                    );
                    painter.galley(
                        egui::pos2(negative_card.left() + 14.0, negative_card.top() + 28.0),
                        galley,
                        Color32::from_gray(150),
                    );
                }
            }

            // tags & note editor card (below prompt cards when space allows)
            let prompt_bottom = hud_rect.bottom() + 14.0 + 148.0;
            let negative_bottom = prompt_bottom + 10.0 + 74.0;
            let info_top = negative_bottom + 10.0;
            let info_bottom_limit = panel_rect.bottom() + panel_scroll + 1000.0;
            if info_top + 76.0 <= info_bottom_limit {
                let can_two_rows = info_top + 110.0 <= info_bottom_limit;
                let tag_list: Vec<Tag> = self.tags.clone();
                let assigned: Vec<String> = self
                    .image_tags
                    .get(&item.rel_path)
                    .cloned()
                    .unwrap_or_default();
                let card_left = hud_rect.left();
                let card_w = hud_rect.width();
                let chips_left = card_left + 14.0;
                let chips_right = card_left + card_w - 14.0;
                let max_rows = if can_two_rows { 2usize } else { 1usize };
                let chip_h = 22.0;
                let row_step = 26.0;
                let usable_right = chips_right - if tag_list.len() > 1 { 30.0 } else { 0.0 };
                let mut placed: Vec<(Tag, Rect)> = Vec::new();
                let mut hidden = 0usize;
                let mut cx = chips_left;
                let mut row = 0usize;
                for tag in &tag_list {
                    let width = 20.0 + tag.name.chars().count() as f32 * 10.5;
                    if cx + width > usable_right && cx > chips_left + 0.5 {
                        if row + 1 < max_rows {
                            row += 1;
                            cx = chips_left;
                        } else {
                            hidden += 1;
                            continue;
                        }
                    }
                    let chip_rect = Rect::from_min_size(
                        egui::pos2(cx, info_top + 28.0 + row as f32 * row_step),
                        Vec2::new(width.min(usable_right - chips_left), chip_h),
                    );
                    placed.push((tag.clone(), chip_rect));
                    cx += width + 6.0;
                }
                let used_rows = placed
                    .iter()
                    .map(|(_, rect)| ((rect.top() - info_top - 28.0) / row_step).round() as usize)
                    .max()
                    .map(|row| row + 1)
                    .unwrap_or(1);
                let card_h = 84.0 + (used_rows.saturating_sub(1)) as f32 * row_step;
                let info_card =
                    Rect::from_min_size(egui::pos2(card_left, info_top), Vec2::new(card_w, card_h));
                panel_content_bottom = info_card.bottom();
                widgets::fill_rounded(
                    &painter,
                    info_card,
                    tokens::RADIUS_LG,
                    Color32::from_rgba_unmultiplied(22, 22, 26, 170),
                );
                widgets::stroke_rounded(
                    &painter,
                    info_card,
                    tokens::RADIUS_LG,
                    Color32::from_white_alpha(10),
                    1.0,
                );
                painter.text(
                    egui::pos2(info_card.left() + 14.0, info_card.top() + 15.0),
                    Align2::LEFT_CENTER,
                    "标签与备注",
                    fonts::bold(11.5),
                    Color32::from_gray(170),
                );

                let mut clicked_tag: Option<String> = None;
                for (tag, chip_rect) in &placed {
                    let active = assigned.iter().any(|id| id == &tag.id);
                    let response = ui.interact(
                        *chip_rect,
                        Id::unique(("lightbox-tag", &tag.id)),
                        Sense::click(),
                    );
                    if response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let color = parse_tag_color(&tag.color);
                    if active {
                        widgets::fill_rounded(&painter, *chip_rect, 11.0, color);
                        painter.text(
                            chip_rect.center(),
                            Align2::CENTER_CENTER,
                            &tag.name,
                            fonts::bold(10.5),
                            Color32::from_rgb(18, 18, 22),
                        );
                    } else {
                        widgets::fill_rounded(
                            &painter,
                            *chip_rect,
                            11.0,
                            Color32::from_white_alpha(18),
                        );
                        widgets::stroke_rounded(
                            &painter,
                            *chip_rect,
                            11.0,
                            Color32::from_white_alpha(36),
                            1.0,
                        );
                        painter.text(
                            chip_rect.center(),
                            Align2::CENTER_CENTER,
                            &tag.name,
                            fonts::regular(10.5),
                            Color32::from_gray(210),
                        );
                    }
                    if response.clicked() {
                        clicked_tag = Some(tag.id.clone());
                    }
                }
                if let Some(tag_id) = clicked_tag {
                    let is_active = self
                        .image_tags
                        .get(&item.rel_path)
                        .map(|ids| ids.iter().any(|id| id == &tag_id))
                        .unwrap_or(false);
                    let result = if is_active {
                        comfy_core::library::remove_tag_from_image(
                            &self.data_dir,
                            &item.rel_path,
                            &tag_id,
                        )
                    } else {
                        comfy_core::library::add_tag_to_image(
                            &self.data_dir,
                            &item.rel_path,
                            &tag_id,
                        )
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
                if tag_list.is_empty() {
                    painter.text(
                        egui::pos2(info_card.left() + 14.0, info_card.top() + 39.0),
                        Align2::LEFT_CENTER,
                        "还没有标签（可在个人中心的标签管理中创建）",
                        fonts::regular(10.5),
                        Color32::from_gray(130),
                    );
                } else if hidden > 0 {
                    let last_row_y =
                        info_card.top() + 28.0 + (used_rows.saturating_sub(1)) as f32 * row_step;
                    painter.text(
                        egui::pos2(chips_right, last_row_y + chip_h / 2.0),
                        Align2::RIGHT_CENTER,
                        format!("+{hidden}"),
                        fonts::regular(10.0),
                        Color32::from_gray(140),
                    );
                }

                if self.note_draft_rel != item.rel_path {
                    self.note_draft_rel = item.rel_path.clone();
                    self.note_draft = self.notes.get(&item.rel_path).cloned().unwrap_or_default();
                }
                let note_rect = Rect::from_min_size(
                    egui::pos2(
                        info_card.left() + 14.0,
                        info_card.top() + 54.0 + (used_rows.saturating_sub(1)) as f32 * row_step,
                    ),
                    Vec2::new(info_card.width() - 28.0, 22.0),
                );
                let note_frame = egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(12, 12, 16, 180))
                    .stroke(egui::Stroke::new(1.0, Color32::from_white_alpha(22)))
                    .corner_radius(7.0)
                    .inner_margin(egui::Margin::symmetric(8, 3));
                let note_response = ui.put(
                    note_rect,
                    egui::TextEdit::singleline(&mut self.note_draft)
                        .id(Id::unique(("lightbox-note", &item.rel_path)))
                        .frame(note_frame)
                        .desired_width(f32::INFINITY)
                        .font(fonts::regular(11.0))
                        .text_color(Color32::from_gray(225))
                        .hint_text(
                            egui::RichText::new("添加备注（自动保存）")
                                .color(Color32::from_gray(120)),
                        ),
                );
                if note_response.changed() {
                    if self.note_draft.trim().is_empty() {
                        self.notes.remove(&item.rel_path);
                    } else {
                        self.notes
                            .insert(item.rel_path.clone(), self.note_draft.clone());
                    }
                    if let Err(error) =
                        comfy_core::library::save_image_notes(&self.data_dir, &self.notes)
                    {
                        self.set_status(format!("保存备注失败：{error}"));
                    }
                }
                if let Some(detail) = &detail {
                    let entries: Vec<(String, String)> = detail
                        .extra_fields
                        .iter()
                        .map(|(key, value)| (key.clone(), value.clone()))
                        .collect();
                    if !entries.is_empty() {
                        let rows = entries.len().min(8);
                        let extra_h = 38.0 + rows as f32 * 24.0;
                        let extra_card = Rect::from_min_size(
                            egui::pos2(info_card.left(), info_card.bottom() + 10.0),
                            Vec2::new(info_card.width(), extra_h),
                        );
                        widgets::fill_rounded(
                            &painter,
                            extra_card,
                            tokens::RADIUS_LG,
                            Color32::from_rgba_unmultiplied(22, 22, 26, 170),
                        );
                        widgets::stroke_rounded(
                            &painter,
                            extra_card,
                            tokens::RADIUS_LG,
                            Color32::from_white_alpha(10),
                            1.0,
                        );
                        painter.text(
                            egui::pos2(extra_card.left() + 14.0, extra_card.top() + 15.0),
                            Align2::LEFT_CENTER,
                            "额外字段",
                            fonts::bold(11.5),
                            Color32::from_gray(170),
                        );
                        for (index, (key, value)) in entries.iter().take(8).enumerate() {
                            let row = Rect::from_min_size(
                                egui::pos2(
                                    extra_card.left() + 8.0,
                                    extra_card.top() + 30.0 + index as f32 * 24.0,
                                ),
                                Vec2::new(extra_card.width() - 16.0, 22.0),
                            );
                            let response = ui.interact(
                                row,
                                Id::unique(("lightbox-extra-field", index)),
                                Sense::click(),
                            );
                            if response.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                widgets::fill_rounded(
                                    &painter,
                                    row,
                                    6.0,
                                    Color32::from_white_alpha(14),
                                );
                            }
                            let key_galley = widgets::single_line(
                                &painter,
                                key,
                                fonts::regular(10.5),
                                Color32::from_gray(150),
                                74.0,
                            );
                            painter.galley(
                                egui::pos2(
                                    row.left() + 6.0,
                                    row.center().y - key_galley.size().y / 2.0,
                                ),
                                key_galley,
                                Color32::from_gray(150),
                            );
                            let value_galley = widgets::single_line(
                                &painter,
                                value,
                                fonts::regular(10.5),
                                Color32::from_gray(210),
                                row.width() - 88.0,
                            );
                            painter.galley(
                                egui::pos2(
                                    row.left() + 82.0,
                                    row.center().y - value_galley.size().y / 2.0,
                                ),
                                value_galley,
                                Color32::from_gray(210),
                            );
                            if response.clicked() {
                                ctx.copy_text(value.clone());
                                self.set_status(format!("已复制 {key}"));
                            }
                        }
                        panel_content_bottom = extra_card.bottom();
                    }
                }
            }
        }
        let max_scroll = (panel_content_bottom - panel_rect.bottom()).max(0.0);
        self.lightbox_panel_max_scroll = max_scroll;
        self.lightbox_panel_scroll = self.lightbox_panel_scroll.clamp(0.0, max_scroll);
        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(panel_rect.right() - 4.0, panel_rect.top()),
                Vec2::new(3.0, panel_rect.height()),
            );
            widgets::fill_rounded(&painter, track, 1.5, Color32::from_white_alpha(18));
            let content_h = (panel_content_bottom - panel_rect.top()).max(1.0);
            let thumb_h = widgets::scrollbar_thumb_height(
                track.height(),
                panel_rect.height(),
                content_h,
                18.0,
            );
            let thumb_y = track.top()
                + (track.height() - thumb_h)
                    * (self.lightbox_panel_scroll / max_scroll).clamp(0.0, 1.0);
            widgets::fill_rounded(
                &painter,
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(3.0, thumb_h)),
                1.5,
                Color32::from_white_alpha(90),
            );
        }

        // filmstrip
        let strip_y = area.bottom() - filmstrip_h + 10.0;
        let thumb_wrap_w = 9.0 * 52.0 + 8.0 * 8.0;
        let strip_rect = Rect::from_min_size(
            egui::pos2(area.center().x - thumb_wrap_w / 2.0, strip_y),
            Vec2::new(thumb_wrap_w, 76.0),
        );
        let left_arrow = Rect::from_center_size(
            egui::pos2(strip_rect.left() - 30.0, strip_rect.center().y),
            Vec2::splat(32.0),
        );
        let right_arrow = Rect::from_center_size(
            egui::pos2(strip_rect.right() + 30.0, strip_rect.center().y),
            Vec2::splat(32.0),
        );
        for (arrow_rect, icon, id, delta) in [
            (left_arrow, "ChevronLeft", "strip-left", -1isize),
            (right_arrow, "ChevronRight", "strip-right", 1isize),
        ] {
            let response = ui.interact(arrow_rect, Id::unique(id), Sense::click());
            if response.clicked() {
                self.lightbox_step(delta);
            }
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                widgets::fill_rounded(&painter, arrow_rect, 16.0, Color32::from_white_alpha(22));
            }
            self.paint_icon(
                ctx,
                &painter,
                icon,
                Rect::from_center_size(arrow_rect.center(), Vec2::splat(16.0)),
                Color32::from_gray(220),
            );
        }

        let overview_rect = Rect::from_center_size(
            egui::pos2(right_arrow.right() + 18.0, right_arrow.center().y),
            Vec2::splat(32.0),
        );
        let overview_response = ui.interact(
            overview_rect,
            Id::unique("filmstrip-overview"),
            Sense::click(),
        );
        if overview_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            widgets::fill_rounded(&painter, overview_rect, 16.0, Color32::from_white_alpha(22));
        }
        if self.lightbox_overview_open {
            widgets::fill_rounded(&painter, overview_rect, 16.0, Color32::from_white_alpha(30));
        }
        self.paint_icon(
            ctx,
            &painter,
            "LayoutGrid",
            Rect::from_center_size(overview_rect.center(), Vec2::splat(16.0)),
            Color32::from_gray(220),
        );
        if overview_response.clicked() {
            self.lightbox_overview_open = !self.lightbox_overview_open;
            self.lightbox_overview_scroll = 0.0;
        }

        for (offset, strip_item) in strip_items.iter().enumerate() {
            let thumb_index = strip_start + offset;
            let thumb_rect = Rect::from_min_size(
                egui::pos2(
                    strip_rect.left() + offset as f32 * 60.0,
                    strip_rect.top() + 4.0,
                ),
                Vec2::new(52.0, 68.0),
            );
            let response = ui.interact(
                thumb_rect,
                Id::unique(("filmstrip", thumb_index)),
                Sense::click(),
            );
            if response.clicked() {
                self.lightbox_index = thumb_index;
                self.lightbox_stack_index = 0;
                self.reset_lightbox_zoom();
                self.lightbox_panel_scroll = 0.0;
                self.lightbox_panel_max_scroll = 0.0;
                self.preview = None;
                self.preview_request = None;
            }
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let is_current = thumb_index == self.lightbox_index;
            let paint_rect = if is_current {
                Rect::from_center_size(thumb_rect.center(), thumb_rect.size() * 1.06)
            } else {
                thumb_rect
            };
            let strip_texture = self
                .thumbs
                .get(&strip_item.rel_path)
                .map(|handle| (handle.id(), handle.resolution_vec2()));
            if let Some((thumb_id, thumb_size)) = strip_texture {
                let uv = cover_uv(thumb_size, paint_rect.size());
                ui.scope_builder(egui::UiBuilder::new().max_rect(paint_rect), |thumb_ui| {
                    thumb_ui.set_clip_rect(paint_rect);
                    egui::Image::new((thumb_id, thumb_size))
                        .uv(uv)
                        .corner_radius(CornerRadius::same(8))
                        .fit_to_exact_size(paint_rect.size())
                        .paint_at(thumb_ui, paint_rect);
                });
            } else {
                widgets::fill_rounded(&painter, paint_rect, 8.0, Color32::from_rgb(30, 30, 36));
            }
            if is_current {
                widgets::stroke_rounded(&painter, paint_rect, 8.0, Color32::from_gray(245), 2.0);
            } else {
                widgets::stroke_rounded(
                    &painter,
                    paint_rect,
                    8.0,
                    Color32::from_white_alpha(26),
                    1.0,
                );
            }
        }

        self.draw_stack_fan(ctx, ui, area);

        // HUD toggle hint
        let back_label = if self.lightbox_return == GateScreen::Home {
            "返回工作台"
        } else {
            "返回图库"
        };
        let hint = if item.rel_path.starts_with(DEMO_PREFIX) {
            format!("← / → 切换  ·  空格 批次概览  ·  Esc {back_label}  ·  当前为演示数据")
        } else {
            format!(
                "← / → 切换  ·  空格 批次概览  ·  Esc {back_label}  ·  {}",
                item.rel_path
            )
        };
        painter.text(
            egui::pos2(area.center().x, area.bottom() - 10.0),
            Align2::CENTER_BOTTOM,
            hint,
            fonts::regular(10.5),
            Color32::from_gray(110),
        );
        if self.lightbox_overview_open {
            self.draw_lightbox_overview(ctx, ui, area);
        }
    }

    fn draw_stack_fan(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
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
        let painter = ui.painter().with_clip_rect(area);
        let card_w = 38.0;
        let card_h = 60.0;
        let base_bottom = area.bottom() - 108.0 - 4.0;
        let label_y = base_bottom - card_h - 22.0;
        let stage_w_expanded = (count.saturating_sub(1)) as f32 * 38.0 + card_w + 28.0;
        let hover_rect = Rect::from_center_size(
            egui::pos2(area.center().x, base_bottom - card_h / 2.0 - 8.0),
            Vec2::new(stage_w_expanded.max(120.0) + 24.0, card_h + 48.0),
        );
        let expanded = ctx
            .pointer_hover_pos()
            .map(|pointer| hover_rect.contains(pointer))
            .unwrap_or(false);
        let spread = if expanded { 38.0 } else { 14.0 };
        painter.text(
            egui::pos2(area.center().x - 6.0, label_y),
            Align2::RIGHT_CENTER,
            "连拍组",
            fonts::bold(10.5),
            Color32::from_white_alpha(191),
        );
        painter.text(
            egui::pos2(area.center().x + 6.0, label_y),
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
                area.center().x + distance * spread,
                base_bottom - card_h / 2.0 - lift,
            );
            let size = Vec2::new(card_w, card_h) * scale;
            let hit_rect = Rect::from_center_size(center_pos, size);
            let response = ui.interact(hit_rect, Id::unique(("stack-fan", index)), Sense::click());
            if response.hovered() {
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
            } else if response.hovered() {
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
            if response.clicked() {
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
                    "Image",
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
