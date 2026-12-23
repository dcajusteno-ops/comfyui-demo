use egui::{Align2, Color32, Context, CornerRadius, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::samples::make_image;
use crate::{GateScreen, PreviewTexture, PrototypeApp};

impl PrototypeApp {
    fn ensure_preview(&mut self, ctx: &Context) {
        let index = self.lightbox_index % self.samples.len();
        if let Some(preview) = &self.preview {
            if preview.sample == index {
                return;
            }
        }
        let image = make_image(720, 960, (index + 1) as u32);
        let handle = ctx.load_texture(
            format!("lightbox-preview-{index}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        // Dropping the previous handle releases its GPU texture immediately.
        self.preview = Some(PreviewTexture {
            sample: index,
            handle,
        });
    }

    pub fn draw_lightbox(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        // keyboard navigation
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.gate = GateScreen::Gallery;
            return;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowRight)) {
            self.lightbox_index = (self.lightbox_index + 1) % self.samples.len();
        }
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowLeft)) {
            self.lightbox_index =
                (self.lightbox_index + self.samples.len() - 1) % self.samples.len();
        }
        self.lightbox_index %= self.samples.len();
        self.ensure_preview(ctx);

        let sample_index = self.lightbox_index;
        let file_name = self.samples[sample_index].file_name;
        let model = self.samples[sample_index].model;
        let lora = self.samples[sample_index].lora;
        let sampler = self.samples[sample_index].sampler;
        let scheduler = self.samples[sample_index].scheduler;
        let seed = self.samples[sample_index].seed.clone();
        let steps = self.samples[sample_index].steps;
        let cfg = self.samples[sample_index].cfg;
        let prompt = self.samples[sample_index].prompt;
        let negative = self.samples[sample_index].negative;
        let accent = self.samples[sample_index].accent;
        let preview_id = self.preview.as_ref().map(|preview| preview.handle.id());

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
            self.gate = GateScreen::Gallery;
            return;
        }
        painter.text(
            egui::pos2(close_rect.right() + 12.0, close_rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            file_name,
            fonts::bold(14.0),
            Color32::from_rgb(244, 244, 245),
        );
        painter.text(
            egui::pos2(close_rect.right() + 12.0, close_rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            format!("{} / {} · 4K 预览", sample_index + 1, self.samples.len()),
            fonts::regular(11.0),
            Color32::from_gray(150),
        );

        let toolbar_icons = ["Info", "Heart", "Copy", "Download", "Trash2"];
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
            let color = if *icon == "Heart" {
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
        let image_h = ((usable_bottom - usable_top) * 0.74).clamp(320.0, 520.0);
        let image_w = image_h * 0.75;
        let image_center = egui::pos2(area.center().x - 40.0, usable_top + image_h / 2.0);
        let image_rect = Rect::from_center_size(image_center, Vec2::new(image_w, image_h));

        if let Some(texture_id) = preview_id {
            widgets::soft_shadow(&painter, image_rect, tokens::RADIUS_XL + 2.0, 0.9);
            ui.scope_builder(egui::UiBuilder::new().max_rect(image_rect), |image_ui| {
                image_ui.set_clip_rect(image_rect);
                egui::Image::new((texture_id, Vec2::new(720.0, 960.0)))
                    .corner_radius(CornerRadius::same(tokens::RADIUS_XL as u8 + 2))
                    .fit_to_exact_size(image_rect.size())
                    .paint_at(image_ui, image_rect);
            });

            // ground reflection
            widgets::reflection_quad(&painter, texture_id, image_rect, 88.0, 0.30);
        }

        // right HUD panel
        let hud_rect = Rect::from_min_size(
            egui::pos2(image_rect.right() + 44.0, image_rect.top() + 4.0),
            Vec2::new(248.0, 0.0),
        );
        let hud_rows: [(&str, &str); 6] = [
            ("模型", model),
            ("LoRA", lora),
            ("采样器", sampler),
            ("调度器", scheduler),
            ("种子", seed.as_str()),
            ("步数 / CFG", ""),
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
        for (label, value) in hud_rows {
            let display = if label == "步数 / CFG" {
                format!("{steps} / {cfg}")
            } else {
                value.to_owned()
            };
            painter.text(
                egui::pos2(hud_rect.left() + 16.0, row_y),
                Align2::LEFT_CENTER,
                label,
                fonts::regular(11.5),
                Color32::from_gray(140),
            );
            let galley = widgets::single_line(
                &painter,
                &display,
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
        widgets::fill_rounded(&painter, action_rect, 10.0, Color32::from_gray(245));
        painter.text(
            action_rect.center(),
            Align2::CENTER_CENTER,
            "用此提示词",
            fonts::bold(12.0),
            Color32::from_rgb(24, 24, 27),
        );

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
                prompt,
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
                    negative,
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

        // filmstrip
        let strip_y = area.bottom() - filmstrip_h + 10.0;
        let thumb_wrap_w = 9.0 * 52.0 + 8.0 * 8.0;
        let strip_rect = Rect::from_min_size(
            egui::pos2(area.center().x - thumb_wrap_w / 2.0, strip_y),
            Vec2::new(thumb_wrap_w, 76.0),
        );
        // left/right arrows
        let left_arrow = Rect::from_center_size(
            egui::pos2(strip_rect.left() - 30.0, strip_rect.center().y),
            Vec2::splat(32.0),
        );
        let right_arrow = Rect::from_center_size(
            egui::pos2(strip_rect.right() + 30.0, strip_rect.center().y),
            Vec2::splat(32.0),
        );
        for (arrow_rect, icon, id, delta) in [
            (
                left_arrow,
                "ChevronLeft",
                "strip-left",
                self.samples.len() - 1,
            ),
            (right_arrow, "ChevronRight", "strip-right", 1),
        ] {
            let response = ui.interact(arrow_rect, Id::unique(id), Sense::click());
            if response.clicked() {
                self.lightbox_index = (self.lightbox_index + delta) % self.samples.len();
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

        // visible window of 9 thumbnails centered on the current image
        let start = self
            .lightbox_index
            .saturating_sub(4)
            .min(self.samples.len().saturating_sub(9));
        for offset in 0..9 {
            let thumb_index = start + offset;
            if thumb_index >= self.samples.len() {
                break;
            }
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
            }
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let is_current = thumb_index == self.lightbox_index;
            let thumb_id = self.samples[thumb_index].thumb.id();
            let thumb_size = self.samples[thumb_index].thumb.resolution_vec2();
            let paint_rect = if is_current {
                Rect::from_center_size(thumb_rect.center(), thumb_rect.size() * 1.06)
            } else {
                thumb_rect
            };
            ui.scope_builder(egui::UiBuilder::new().max_rect(paint_rect), |thumb_ui| {
                thumb_ui.set_clip_rect(paint_rect);
                egui::Image::new((thumb_id, thumb_size))
                    .corner_radius(CornerRadius::same(8))
                    .fit_to_exact_size(paint_rect.size())
                    .paint_at(thumb_ui, paint_rect);
            });
            if is_current {
                widgets::stroke_rounded(&painter, paint_rect, 8.0, Color32::from_gray(245), 2.0);
            } else {
                widgets::stroke_rounded(
                    &painter,
                    thumb_rect,
                    8.0,
                    Color32::from_white_alpha(26),
                    1.0,
                );
            }
        }

        // HUD toggle hint
        painter.text(
            egui::pos2(area.center().x, area.bottom() - 10.0),
            Align2::CENTER_BOTTOM,
            "← / → 切换  ·  Esc 返回图库  ·  当前样张为程序生成的占位图",
            fonts::regular(10.5),
            Color32::from_gray(110),
        );
    }
}
