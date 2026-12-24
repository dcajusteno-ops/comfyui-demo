use egui::{Align2, Color32, Context, CornerRadius, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::gallery::GalleryImage;
use comfy_core::types::Tag;
use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::proto_common::{cover_uv, parse_tag_color};
use crate::samples::{accent_for, make_image, seed_from_key, DEMO_PREFIX};
use crate::worker::WorkerRequest;
use crate::{format_size, GateScreen, PreviewTexture, PromptEditorTab, PrototypeApp};

impl PrototypeApp {
    fn ensure_preview(&mut self, ctx: &Context) {
        let Some(item) = self.lightbox_items.get(self.lightbox_index).cloned() else {
            return;
        };
        let rel_path = item.rel_path;
        if let Some(preview) = &self.preview {
            if preview.rel_path == rel_path {
                return;
            }
        }
        if self.preview_failed.contains(&rel_path) {
            self.preview = None;
            return;
        }
        if rel_path.starts_with(DEMO_PREFIX) {
            let seed = seed_from_key(&rel_path);
            let image = make_image(720, 960, seed);
            let handle = ctx.load_texture(
                format!("preview:{rel_path}"),
                image,
                egui::TextureOptions::LINEAR,
            );
            self.preview = Some(PreviewTexture { rel_path, handle });
            return;
        }
        // Release the previous preview texture before requesting the next one.
        self.preview = None;
        if self.preview_request.as_deref() == Some(rel_path.as_str()) {
            return;
        }
        let (Some(root), Some(tx)) = (&self.root_dir, &self.worker_tx) else {
            return;
        };
        let _ = tx.send(WorkerRequest::LoadPreview {
            root_dir: root.clone(),
            rel_path: rel_path.clone(),
        });
        self.preview_request = Some(rel_path);
    }

    fn lightbox_step(&mut self, delta: isize) {
        let len = self.lightbox_items.len();
        if len == 0 {
            return;
        }
        let current = self.lightbox_index as isize;
        self.lightbox_index = (current + delta).rem_euclid(len as isize) as usize;
        self.preview = None;
        self.preview_request = None;
    }

    pub fn draw_lightbox(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        if self.lightbox_items.is_empty() {
            self.gate = self.lightbox_return;
            return;
        }
        // keyboard navigation
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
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
        self.lightbox_index %= self.lightbox_items.len();
        self.ensure_preview(ctx);

        let item: GalleryImage = self.lightbox_items[self.lightbox_index].clone();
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
            format!(
                "{} / {} · {} · {}",
                self.lightbox_index + 1,
                self.lightbox_items.len(),
                resolution_text,
                format_size(item.size)
            ),
            fonts::regular(11.0),
            Color32::from_gray(150),
        );

        let favorite = self.is_favorite(&item.rel_path);
        let toolbar_icons = ["Heart", "FileImage", "FolderOpen", "Copy", "Info", "Trash2"];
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
            widgets::soft_shadow(&painter, image_rect, tokens::RADIUS_XL + 2.0, 0.9);
            ui.scope_builder(egui::UiBuilder::new().max_rect(image_rect), |image_ui| {
                image_ui.set_clip_rect(image_rect);
                egui::Image::new((texture_id, texture_size))
                    .corner_radius(CornerRadius::same(tokens::RADIUS_XL as u8 + 2))
                    .fit_to_exact_size(image_rect.size())
                    .paint_at(image_ui, image_rect);
            });
            widgets::reflection_quad(&painter, texture_id, image_rect, 88.0, 0.30);
        } else {
            widgets::soft_shadow(&painter, image_rect, tokens::RADIUS_XL + 2.0, 0.9);
            widgets::fill_rounded(
                &painter,
                image_rect,
                tokens::RADIUS_XL,
                Color32::from_rgb(22, 22, 26),
            );
            if let Some((texture_id, texture_size)) = thumb_texture {
                ui.scope_builder(egui::UiBuilder::new().max_rect(image_rect), |image_ui| {
                    image_ui.set_clip_rect(image_rect);
                    egui::Image::new((texture_id, texture_size))
                        .corner_radius(CornerRadius::same(tokens::RADIUS_XL as u8 + 2))
                        .fit_to_exact_size(image_rect.size())
                        .paint_at(image_ui, image_rect);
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

        // right HUD panel
        let hud_rect = Rect::from_min_size(
            egui::pos2(image_rect.right() + 44.0, image_rect.top() + 4.0),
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
        let hud_rect = Rect::from_min_size(hud_rect.min, Vec2::new(hud_rect.width(), hud_height));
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
        let info_bottom_limit = area.bottom() - filmstrip_h - 4.0;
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
                        egui::RichText::new("添加备注（自动保存）").color(Color32::from_gray(120)),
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

        // HUD toggle hint
        let back_label = if self.lightbox_return == GateScreen::Home {
            "返回工作台"
        } else {
            "返回图库"
        };
        let hint = if item.rel_path.starts_with(DEMO_PREFIX) {
            format!("← / → 切换  ·  Esc {back_label}  ·  当前为演示数据")
        } else {
            format!("← / → 切换  ·  Esc {back_label}  ·  {}", item.rel_path)
        };
        painter.text(
            egui::pos2(area.center().x, area.bottom() - 10.0),
            Align2::CENTER_BOTTOM,
            hint,
            fonts::regular(10.5),
            Color32::from_gray(110),
        );
    }
}
