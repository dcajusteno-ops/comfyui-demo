use egui::{Align2, Color32, Context, CornerRadius, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::{GateScreen, PrototypeApp};

impl PrototypeApp {
    pub fn draw_gallery(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let theme = self.theme.clone();
        let painter = ui.painter().with_clip_rect(area);
        painter.rect_filled(area, 0.0, theme.background());

        let sidebar_rect = Rect::from_min_size(area.min, Vec2::new(240.0, area.height()));
        let main_rect = Rect::from_min_max(egui::pos2(sidebar_rect.right(), area.top()), area.max);
        self.draw_sidebar(ctx, ui, sidebar_rect, "默认目录");

        let painter = ui.painter().with_clip_rect(main_rect);
        let pad = 24.0;
        let left = main_rect.left() + pad;
        let right = main_rect.right() - pad;
        let header_top = main_rect.top() + 22.0;

        painter.text(
            egui::pos2(left, header_top),
            Align2::LEFT_TOP,
            "默认目录",
            fonts::bold(22.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left, header_top + 32.0),
            Align2::LEFT_TOP,
            "共 12 张作品 · 模型 6 个 · LoRA 6 个 · 最近更新 2026-12-23 20:41",
            fonts::regular(12.0),
            theme.muted_fg(),
        );

        // header controls, laid out right-to-left
        let controls_y = header_top + 4.0;
        let refresh_rect =
            Rect::from_min_size(egui::pos2(right - 36.0, controls_y), Vec2::splat(36.0));
        let sliders_rect = Rect::from_min_size(
            egui::pos2(refresh_rect.left() - 6.0 - 36.0, controls_y),
            Vec2::splat(36.0),
        );
        let sort_rect = Rect::from_min_size(
            egui::pos2(sliders_rect.left() - 8.0 - 108.0, controls_y),
            Vec2::new(108.0, 36.0),
        );
        let lora_rect = Rect::from_min_size(
            egui::pos2(sort_rect.left() - 8.0 - 108.0, controls_y),
            Vec2::new(108.0, 36.0),
        );
        let model_rect = Rect::from_min_size(
            egui::pos2(lora_rect.left() - 8.0 - 124.0, controls_y),
            Vec2::new(124.0, 36.0),
        );
        let search_rect = Rect::from_min_max(
            egui::pos2(model_rect.left() - 8.0 - 232.0, controls_y),
            egui::pos2(model_rect.left() - 8.0, controls_y + 36.0),
        );

        self.search_box(
            ctx,
            ui,
            search_rect,
            "搜索文件名、Prompt、模型…",
            "gallery-search",
        );
        let _ = self.select_pill(ctx, ui, model_rect, "全部模型", "model");
        let _ = self.select_pill(ctx, ui, lora_rect, "全部 LoRA", "lora");
        let _ = self.select_pill(ctx, ui, sort_rect, "最新优先", "sort");
        if self.icon_button(ctx, ui, sliders_rect, "SlidersHorizontal", "filters") {
            // prototype only
        }
        if self.icon_button(ctx, ui, refresh_rect, "RefreshCw", "refresh") {
            // prototype only
        }

        // active filter chips
        let chips_y = header_top + 68.0;
        let chip_labels = [("最近 7 天", true), ("仅收藏", false), ("有备注", false)];
        let mut chip_x = left;
        for (label, active) in chip_labels {
            let width = 30.0 + label.chars().count() as f32 * 12.0;
            let chip_rect =
                Rect::from_min_size(egui::pos2(chip_x, chips_y), Vec2::new(width, 26.0));
            if active {
                widgets::fill_rounded(&painter, chip_rect, 13.0, theme.primary());
                painter.text(
                    chip_rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    fonts::regular(11.5),
                    theme.primary_fg(),
                );
            } else {
                widgets::fill_rounded(&painter, chip_rect, 13.0, theme.secondary());
                widgets::stroke_rounded(
                    &painter,
                    chip_rect,
                    13.0,
                    theme.tokens.border.to_color32(),
                    1.0,
                );
                painter.text(
                    chip_rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
            }
            chip_x += width + 8.0;
        }
        painter.text(
            egui::pos2(right, chips_y + 13.0),
            Align2::RIGHT_CENTER,
            "共 12 张 · 已选 0 张",
            fonts::regular(11.5),
            theme.muted_fg(),
        );

        // grid area
        let grid_rect = Rect::from_min_max(
            egui::pos2(main_rect.left(), chips_y + 42.0),
            egui::pos2(main_rect.right(), main_rect.bottom()),
        );
        // mouse wheel scrolling
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if grid_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.gallery_scroll = (self.gallery_scroll - delta).clamp(0.0, 1200.0);
                }
            }
        }

        let gap = 24.0;
        let min_card_w = 300.0;
        let avail_w = (main_rect.width() - pad * 2.0).max(min_card_w);
        let columns = (((avail_w + gap) / (min_card_w + gap)).floor() as usize).max(1);
        let card_w = (avail_w - gap * (columns as f32 - 1.0)) / columns as f32;
        let image_h = card_w * 4.0 / 3.0;
        let footer_h = 56.0;
        let card_h = image_h + footer_h;

        let grid_painter = ui.painter().with_clip_rect(grid_rect);
        let content_top = grid_rect.top() + 4.0 - self.gallery_scroll;

        let pointer = ctx.pointer_hover_pos();
        let click = ctx.input(|input| input.pointer.primary_clicked());

        for index in 0..self.samples.len() {
            let row = index / columns;
            let col = index % columns;
            let x = left + col as f32 * (card_w + gap);
            let y = content_top + row as f32 * (card_h + gap);
            let card_rect = Rect::from_min_size(egui::pos2(x, y), Vec2::new(card_w, card_h));
            if card_rect.bottom() < grid_rect.top() - 8.0
                || card_rect.top() > grid_rect.bottom() + 8.0
            {
                continue;
            }

            let id = Id::unique(("gallery-card", index));
            let response = ui.interact(card_rect, id, Sense::click());
            let hovered = response.hovered();
            if hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let hover_t = ctx.animate_bool_with_time(id.with("hover"), hovered, 0.18);
            let scale = 1.0 + 0.025 * hover_t;
            let draw_rect = Rect::from_center_size(card_rect.center(), card_rect.size() * scale);

            if response.clicked() || (hovered && click) {
                self.gate = GateScreen::Lightbox;
                self.lightbox_index = index;
            }

            // shadow on hover
            if hover_t > 0.01 {
                widgets::soft_shadow(&grid_painter, draw_rect, 14.0, 0.5 * hover_t);
            }

            // card background
            widgets::fill_rounded(&grid_painter, draw_rect, tokens::RADIUS_XL, theme.card());
            widgets::stroke_rounded(
                &grid_painter,
                draw_rect,
                tokens::RADIUS_XL,
                if hover_t > 0.5 {
                    theme.control_border()
                } else {
                    theme.border()
                },
                1.0,
            );

            // image (rounded top corners)
            let image_rect = Rect::from_min_size(
                draw_rect.min,
                Vec2::new(draw_rect.width(), draw_rect.height() - footer_h),
            );
            let sample = &self.samples[index];
            let image_clip = image_rect.intersect(grid_rect);
            let thumb_id = sample.thumb.id();
            let thumb_size = sample.thumb.resolution_vec2();
            ui.scope_builder(egui::UiBuilder::new().max_rect(image_clip), |image_ui| {
                image_ui.set_clip_rect(image_clip);
                egui::Image::new((thumb_id, thumb_size))
                    .corner_radius(CornerRadius {
                        nw: tokens::RADIUS_XL as u8,
                        ne: tokens::RADIUS_XL as u8,
                        sw: 0,
                        se: 0,
                    })
                    .fit_to_exact_size(image_rect.size())
                    .paint_at(image_ui, image_rect);
            });

            // bottom gradient for footer readability
            let footer_rect = Rect::from_min_max(
                egui::pos2(draw_rect.left(), draw_rect.bottom() - footer_h),
                draw_rect.max,
            );
            widgets::fill_rounded(&grid_painter, footer_rect, tokens::RADIUS_XL, theme.card());

            // filename + meta
            let name_galley = widgets::single_line(
                &grid_painter,
                sample.file_name,
                fonts::bold(13.5),
                theme.fg().gamma_multiply(0.92),
                footer_rect.width() - 92.0,
            );
            grid_painter.galley(
                egui::pos2(footer_rect.left() + 16.0, footer_rect.top() + 12.0),
                name_galley,
                theme.fg().gamma_multiply(0.92),
            );
            grid_painter.text(
                egui::pos2(footer_rect.left() + 16.0, footer_rect.top() + 32.0),
                Align2::LEFT_TOP,
                format!("{} · {}", sample.model, sample.sampler),
                fonts::regular(11.0),
                theme.muted_fg(),
            );
            let badge_rect = Rect::from_min_size(
                egui::pos2(footer_rect.right() - 66.0, footer_rect.top() + 20.0),
                Vec2::new(52.0, 20.0),
            );
            widgets::fill_rounded(&grid_painter, badge_rect, 6.0, theme.muted());
            grid_painter.text(
                badge_rect.center(),
                Align2::CENTER_CENTER,
                "2.41MB",
                fonts::mono(10.5),
                theme.fg().gamma_multiply(0.7),
            );

            // favorite heart indicator on the card corner
            if index % 4 == 0 || hover_t > 0.3 {
                let heart_rect = Rect::from_min_size(
                    egui::pos2(image_rect.left() + 12.0, image_rect.top() + 12.0),
                    Vec2::splat(26.0),
                );
                widgets::fill_rounded(
                    &grid_painter,
                    heart_rect,
                    13.0,
                    Color32::from_black_alpha(
                        (110.0 * (if index % 4 == 0 { 1.0 } else { hover_t })) as u8,
                    ),
                );
                let heart_color = if index % 4 == 0 {
                    Color32::from_rgb(248, 113, 113)
                } else {
                    Color32::from_white_alpha((255.0 * hover_t) as u8)
                };
                self.paint_icon(
                    ctx,
                    &grid_painter,
                    "Heart",
                    Rect::from_center_size(heart_rect.center(), Vec2::splat(14.0)),
                    heart_color,
                );
            }

            // stack indicator
            if index % 5 == 1 {
                let badge = Rect::from_min_size(
                    egui::pos2(image_rect.right() - 58.0, image_rect.bottom() - 36.0),
                    Vec2::new(46.0, 24.0),
                );
                widgets::fill_rounded(&grid_painter, badge, 12.0, Color32::from_black_alpha(160));
                self.paint_icon(
                    ctx,
                    &grid_painter,
                    "Layers",
                    Rect::from_center_size(
                        egui::pos2(badge.left() + 14.0, badge.center().y),
                        Vec2::splat(12.0),
                    ),
                    Color32::WHITE,
                );
                grid_painter.text(
                    egui::pos2(badge.left() + 24.0, badge.center().y),
                    Align2::LEFT_CENTER,
                    format!("{}", 2 + index % 3),
                    fonts::bold(11.0),
                    Color32::WHITE,
                );
            }

            // hover actions (right column of round buttons)
            if hover_t > 0.02 {
                let alpha = (hover_t * 255.0) as u8;
                let actions = ["Heart", "Tags", "FileImage", "Trash2"];
                for (action_index, icon) in actions.iter().enumerate() {
                    let button_center = egui::pos2(
                        image_rect.right() - 30.0,
                        image_rect.top() + 30.0 + action_index as f32 * 44.0,
                    );
                    let button_rect = Rect::from_center_size(button_center, Vec2::splat(36.0));
                    widgets::fill_rounded(
                        &grid_painter,
                        button_rect,
                        18.0,
                        Color32::from_rgba_unmultiplied(0, 0, 0, (160.0 * hover_t) as u8),
                    );
                    let color = if *icon == "Heart" {
                        Color32::from_rgba_unmultiplied(255, 255, 255, alpha)
                    } else if *icon == "Trash2" {
                        Color32::from_rgba_unmultiplied(255, 220, 220, alpha)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, alpha)
                    };
                    self.paint_icon(
                        ctx,
                        &grid_painter,
                        icon,
                        Rect::from_center_size(button_center, Vec2::splat(16.0)),
                        color,
                    );
                }
            }

            // glare following the mouse
            if hover_t > 0.02 {
                if let Some(pointer) = pointer {
                    let local = pointer - card_rect.min;
                    let glare = egui::pos2(
                        (card_rect.left() + local.x).clamp(card_rect.left(), card_rect.right()),
                        (card_rect.top() + local.y).clamp(card_rect.top(), card_rect.bottom()),
                    );
                    widgets::radial_glow(
                        &grid_painter,
                        glare,
                        110.0,
                        Color32::from_rgb(255, 255, 255),
                        0.16 * hover_t,
                    );
                }
            }
        }

        // floating pagination (bottom-right)
        let pagination_rect = Rect::from_min_size(
            egui::pos2(
                grid_rect.right() - pad - 188.0,
                grid_rect.bottom() - 24.0 - 38.0,
            ),
            Vec2::new(188.0, 38.0),
        );
        widgets::soft_shadow(&grid_painter, pagination_rect, 19.0, 0.35);
        widgets::fill_rounded(&grid_painter, pagination_rect, 19.0, theme.popover());
        widgets::stroke_rounded(&grid_painter, pagination_rect, 19.0, theme.border(), 1.0);
        self.paint_icon(
            ctx,
            &grid_painter,
            "ChevronLeft",
            Rect::from_center_size(
                egui::pos2(pagination_rect.left() + 20.0, pagination_rect.center().y),
                Vec2::splat(14.0),
            ),
            theme.muted_fg(),
        );
        grid_painter.text(
            egui::pos2(pagination_rect.left() + 36.0, pagination_rect.center().y),
            Align2::LEFT_CENTER,
            "第 1 / 4 页",
            fonts::regular(12.0),
            theme.fg(),
        );
        self.paint_icon(
            ctx,
            &grid_painter,
            "ChevronRight",
            Rect::from_center_size(
                egui::pos2(pagination_rect.left() + 108.0, pagination_rect.center().y),
                Vec2::splat(14.0),
            ),
            theme.fg(),
        );
        grid_painter.line_segment(
            [
                egui::pos2(pagination_rect.left() + 122.0, pagination_rect.top() + 8.0),
                egui::pos2(
                    pagination_rect.left() + 122.0,
                    pagination_rect.bottom() - 8.0,
                ),
            ],
            Stroke::new(1.0, theme.border()),
        );
        grid_painter.text(
            egui::pos2(pagination_rect.left() + 132.0, pagination_rect.center().y),
            Align2::LEFT_CENTER,
            "50 张/页",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
    }
}
