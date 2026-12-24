use egui::{
    Align2, Color32, Context, CornerRadius, Id, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2,
};

use comfy_ui::fonts;
use comfy_ui::theme::Theme;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::proto_common::cover_uv;
use crate::{cycle_filter, format_size, mod_time_display, GateScreen, Modal, PrototypeApp};

impl PrototypeApp {
    pub fn draw_gallery(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let theme = self.theme.clone();
        let painter = ui.painter().with_clip_rect(area);
        if !theme.has_wallpaper {
            painter.rect_filled(area, 0.0, theme.background());
        }

        let sidebar_rect =
            Rect::from_min_size(area.min, Vec2::new(self.sidebar_width(), area.height()));
        let main_rect = Rect::from_min_max(egui::pos2(sidebar_rect.right(), area.top()), area.max);
        let active_label = if self.favorites_only {
            "收藏夹"
        } else if self.gallery_root_label == "默认目录" || self.gallery_root_label.is_empty() {
            "默认目录"
        } else {
            ""
        };
        self.draw_sidebar(ctx, ui, sidebar_rect, active_label);

        let painter = ui.painter().with_clip_rect(main_rect);
        let pad = 24.0;
        let left = main_rect.left() + pad;
        let right = main_rect.right() - pad;
        let header_top = main_rect.top() + 22.0;

        let total = self.page_result.total;
        let latest = self
            .all_items
            .iter()
            .map(|item| item.mod_time.as_str())
            .max()
            .unwrap_or("");
        let latest_text = mod_time_display(latest);
        let subtitle = if self.scanning && self.all_items.is_empty() {
            "正在扫描图库…".to_owned()
        } else if self.scanning {
            format!("共 {} 张作品 · 正在刷新…", self.all_items.len())
        } else {
            format!(
                "共 {} 张作品 · 模型 {} 个 · LoRA {} 个 · 最近更新 {}",
                total,
                self.model_options.len(),
                self.lora_options.len(),
                if latest_text.is_empty() {
                    "—".to_owned()
                } else {
                    latest_text
                }
            )
        };

        // header controls: title row above, search + toolbar row below
        let controls_y = header_top + 58.0;
        let search_rect = Rect::from_min_size(egui::pos2(left, controls_y), Vec2::new(240.0, 36.0));
        let model_rect = Rect::from_min_size(
            egui::pos2(search_rect.right() + 8.0, controls_y),
            Vec2::new(124.0, 36.0),
        );
        let lora_rect = Rect::from_min_size(
            egui::pos2(model_rect.right() + 8.0, controls_y),
            Vec2::new(108.0, 36.0),
        );
        let sort_rect = Rect::from_min_size(
            egui::pos2(lora_rect.right() + 8.0, controls_y),
            Vec2::new(108.0, 36.0),
        );
        let fav_rect = Rect::from_min_size(
            egui::pos2(sort_rect.right() + 8.0, controls_y),
            Vec2::splat(36.0),
        );
        let stack_rect = Rect::from_min_size(
            egui::pos2(fav_rect.right() + 6.0, controls_y),
            Vec2::splat(36.0),
        );
        let thumb_slider_rect = Rect::from_min_size(
            egui::pos2(stack_rect.right() + 6.0, controls_y),
            Vec2::new(116.0, 36.0),
        );
        let sliders_rect = Rect::from_min_size(
            egui::pos2(thumb_slider_rect.right() + 6.0, controls_y),
            Vec2::splat(36.0),
        );
        let prompt_tools_rect = Rect::from_min_size(
            egui::pos2(sliders_rect.right() + 6.0, controls_y),
            Vec2::splat(36.0),
        );
        let sparkles_rect = Rect::from_min_size(
            egui::pos2(prompt_tools_rect.right() + 6.0, controls_y),
            Vec2::splat(36.0),
        );
        let refresh_rect = Rect::from_min_size(
            egui::pos2(sparkles_rect.right() + 6.0, controls_y),
            Vec2::splat(36.0),
        );
        let prompt_popup_click_guard = self.prompt_tools_open
            && ctx.input(|input| input.pointer.primary_clicked())
            && ctx
                .input(|input| input.pointer.interact_pos())
                .map(|pos| {
                    let inside_popup = self
                        .prompt_tools_rect
                        .map(|rect| rect.contains(pos))
                        .unwrap_or(false);
                    !inside_popup && !prompt_tools_rect.contains(pos)
                })
                .unwrap_or(false);
        if prompt_popup_click_guard {
            self.prompt_tools_open = false;
        }

        let title_max_w = (right - left).max(80.0);
        let title_galley = widgets::single_line(
            &painter,
            &self.gallery_title(),
            fonts::bold(22.0),
            theme.fg(),
            title_max_w,
        );
        painter.galley(egui::pos2(left, header_top), title_galley, theme.fg());
        let subtitle_galley = widgets::single_line(
            &painter,
            &subtitle,
            fonts::regular(12.0),
            theme.muted_fg(),
            title_max_w,
        );
        painter.galley(
            egui::pos2(left, header_top + 32.0),
            subtitle_galley,
            theme.muted_fg(),
        );

        self.search_box(
            ctx,
            ui,
            search_rect,
            "搜索文件名、Prompt、模型…",
            "gallery-search",
        );
        if self.search_query != self.last_search_applied {
            self.last_search_applied = self.search_query.clone();
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }

        let model_label = if self.model_filter.is_empty() {
            "全部模型".to_owned()
        } else {
            self.model_filter.clone()
        };
        if self.select_pill(ctx, ui, model_rect, &model_label, "model")
            && !self.model_options.is_empty()
        {
            self.model_filter = cycle_filter(&self.model_options, &self.model_filter);
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        let lora_label = if self.lora_filter.is_empty() {
            "全部 LoRA".to_owned()
        } else {
            self.lora_filter.clone()
        };
        if self.select_pill(ctx, ui, lora_rect, &lora_label, "lora")
            && !self.lora_options.is_empty()
        {
            self.lora_filter = cycle_filter(&self.lora_options, &self.lora_filter);
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        let sort_label = crate::SORT_MODES[self.sort_index.min(crate::SORT_MODES.len() - 1)].2;
        if self.select_pill(ctx, ui, sort_rect, sort_label, "sort") {
            self.sort_index = (self.sort_index + 1) % crate::SORT_MODES.len();
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        let stack_response = ui.interact(
            stack_rect,
            Id::unique("gallery-stack-toggle"),
            Sense::click(),
        );
        if stack_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if stack_response.hovered() {
            widgets::fill_rounded(&painter, stack_rect, 10.0, theme.accent());
        } else if self.stacking_enabled {
            let primary = theme.primary();
            widgets::fill_rounded(
                &painter,
                stack_rect,
                10.0,
                Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 26),
            );
        }
        self.paint_icon(
            ctx,
            &painter,
            "Layers",
            Rect::from_center_size(stack_rect.center(), Vec2::splat(16.0)),
            if self.stacking_enabled {
                theme.primary()
            } else {
                theme.muted_fg()
            },
        );
        if stack_response.clicked() {
            self.stacking_enabled = !self.stacking_enabled;
            let enabled = self.stacking_enabled;
            if let Err(error) =
                comfy_core::ui_state::save_stacking_preference(&self.data_dir, enabled)
            {
                self.set_status(format!("保存连拍叠图设置失败：{error}"));
            } else {
                self.set_status(if enabled {
                    "已开启连拍叠图"
                } else {
                    "已关闭连拍叠图"
                });
            }
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        let fav_response = ui.interact(fav_rect, Id::unique("gallery-fav-toggle"), Sense::click());
        if fav_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if fav_response.hovered() {
            widgets::fill_rounded(&painter, fav_rect, 10.0, theme.accent());
        } else if self.favorites_only {
            let primary = theme.primary();
            widgets::fill_rounded(
                &painter,
                fav_rect,
                10.0,
                Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 26),
            );
        }
        self.paint_icon(
            ctx,
            &painter,
            "Heart",
            Rect::from_center_size(fav_rect.center(), Vec2::splat(16.0)),
            if self.favorites_only {
                Color32::from_rgb(248, 113, 113)
            } else {
                theme.muted_fg()
            },
        );
        if fav_response.clicked() {
            self.active_tag_id.clear();
            if self.favorites_only {
                self.select_default_root(ctx);
            } else {
                self.select_favorites_root(ctx);
            }
        }

        // thumbnail size slider
        let slider_track = Rect::from_min_max(
            egui::pos2(
                thumb_slider_rect.left() + 34.0,
                thumb_slider_rect.center().y - 2.0,
            ),
            egui::pos2(
                thumb_slider_rect.right() - 8.0,
                thumb_slider_rect.center().y + 2.0,
            ),
        );
        self.paint_icon(
            ctx,
            &painter,
            "Grid",
            Rect::from_center_size(
                egui::pos2(
                    thumb_slider_rect.left() + 16.0,
                    thumb_slider_rect.center().y,
                ),
                Vec2::splat(14.0),
            ),
            theme.muted_fg(),
        );
        let slider_response = ui.interact(
            thumb_slider_rect,
            Id::unique("gallery-thumb-slider"),
            Sense::click_and_drag(),
        );
        if slider_response.hovered() || slider_response.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        widgets::fill_rounded(&painter, slider_track, 2.0, theme.tokens.input.to_color32());
        let ratio = ((self.thumb_size.clamp(120.0, 500.0) - 120.0) / 380.0).clamp(0.0, 1.0);
        let knob_x = slider_track.left() + slider_track.width() * ratio;
        widgets::fill_rounded(
            &painter,
            Rect::from_min_max(slider_track.min, egui::pos2(knob_x, slider_track.bottom())),
            2.0,
            theme.primary(),
        );
        painter.circle_filled(
            egui::pos2(knob_x, slider_track.center().y),
            6.0,
            theme.primary(),
        );
        painter.circle_stroke(
            egui::pos2(knob_x, slider_track.center().y),
            6.0,
            Stroke::new(2.0, theme.background()),
        );
        if slider_response.dragged() || slider_response.clicked() {
            if let Some(pointer) = slider_response.interact_pointer_pos() {
                let t = ((pointer.x - slider_track.left()) / slider_track.width()).clamp(0.0, 1.0);
                self.thumb_size = ((120.0 + t * 380.0) / 10.0).round() * 10.0;
                ctx.request_repaint();
            }
        }

        let advanced_active = !self.filter_date_start.trim().is_empty()
            || !self.filter_date_end.trim().is_empty()
            || !self.filter_size_min.trim().is_empty()
            || !self.filter_size_max.trim().is_empty()
            || !self.filter_min_w.trim().is_empty()
            || !self.filter_min_h.trim().is_empty();
        let sliders_response =
            ui.interact(sliders_rect, Id::unique("icon-btn-filters"), Sense::click());
        if sliders_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if sliders_response.hovered() {
            widgets::fill_rounded(&painter, sliders_rect, 10.0, theme.accent());
        } else if self.filter_panel_open || advanced_active {
            let primary = theme.primary();
            widgets::fill_rounded(
                &painter,
                sliders_rect,
                10.0,
                Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 26),
            );
        }
        self.paint_icon(
            ctx,
            &painter,
            "SlidersHorizontal",
            Rect::from_center_size(sliders_rect.center(), Vec2::splat(16.0)),
            if self.filter_panel_open || advanced_active {
                theme.primary()
            } else {
                theme.muted_fg()
            },
        );
        if advanced_active {
            painter.circle_filled(
                egui::pos2(sliders_rect.right() - 8.0, sliders_rect.top() + 8.0),
                3.0,
                theme.primary(),
            );
        }
        if sliders_response.clicked() {
            self.filter_panel_open = !self.filter_panel_open;
        }
        if self.icon_button(ctx, ui, refresh_rect, "RefreshCw", "refresh") {
            self.start_scan();
            ctx.request_repaint();
        }
        if self.icon_button(
            ctx,
            ui,
            sparkles_rect,
            "Sparkles",
            "gallery-prompt-assistant",
        ) {
            self.prompt_tools_open = false;
            self.filter_panel_open = false;
            self.gate = GateScreen::Prompt;
        }
        if self.icon_button(ctx, ui, prompt_tools_rect, "Link", "gallery-prompt-tools") {
            self.prompt_tools_open = !self.prompt_tools_open;
            self.prompt_tools_scroll = 0.0;
            self.filter_panel_open = false;
        }
        if self.filter_panel_open {
            self.draw_filter_panel(ctx, sliders_rect);
        }

        // active filter chips
        let chips_y = controls_y + 44.0;
        let active_tag_name = if self.active_tag_id.is_empty() {
            None
        } else {
            self.tags
                .iter()
                .find(|tag| tag.id == self.active_tag_id)
                .map(|tag| tag.name.clone())
        };
        let mut chips: Vec<(String, bool, u8)> = vec![
            ("最近 7 天".to_owned(), self.date_preset == "last7", 0),
            ("今天".to_owned(), self.date_preset == "today", 1),
            ("仅收藏".to_owned(), self.favorites_only, 2),
        ];
        if let Some(name) = active_tag_name {
            chips.push((format!("标签：{name}"), true, 3));
        }
        if advanced_active {
            chips.push(("高级筛选".to_owned(), true, 4));
        }
        let has_clearable_filters = !self.date_preset.is_empty()
            || !self.date_start.is_empty()
            || !self.date_end.is_empty()
            || !self.model_filter.is_empty()
            || !self.lora_filter.is_empty()
            || !self.active_tag_id.is_empty()
            || !self.search_query.is_empty()
            || advanced_active;
        if has_clearable_filters {
            chips.push(("清空全部筛选".to_owned(), false, 5));
        }
        let mut chip_x = left;
        for (label, active, kind) in &chips {
            let label = label.as_str();
            let active = *active;
            let kind = *kind;
            let width = 30.0 + label.chars().count() as f32 * 12.0;
            let chip_rect =
                Rect::from_min_size(egui::pos2(chip_x, chips_y), Vec2::new(width, 26.0));
            let response = ui.interact(
                chip_rect,
                Id::unique(("gallery-chip", kind)),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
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
                    if response.hovered() {
                        theme.control_border()
                    } else {
                        theme.tokens.border.to_color32()
                    },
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
            if response.clicked() {
                match kind {
                    0 => {
                        self.date_preset = if self.date_preset == "last7" {
                            String::new()
                        } else {
                            "last7".to_owned()
                        };
                        self.date_start.clear();
                        self.date_end.clear();
                    }
                    1 => {
                        self.date_preset = if self.date_preset == "today" {
                            String::new()
                        } else {
                            "today".to_owned()
                        };
                        self.date_start.clear();
                        self.date_end.clear();
                    }
                    2 => self.favorites_only = !self.favorites_only,
                    4 => {
                        self.filter_date_start.clear();
                        self.filter_date_end.clear();
                        self.filter_size_min.clear();
                        self.filter_size_max.clear();
                        self.filter_min_w.clear();
                        self.filter_min_h.clear();
                    }
                    5 => {
                        self.date_preset.clear();
                        self.date_start.clear();
                        self.date_end.clear();
                        self.model_filter.clear();
                        self.lora_filter.clear();
                        self.active_tag_id.clear();
                        self.search_query.clear();
                        self.last_search_applied.clear();
                        self.filter_date_start.clear();
                        self.filter_date_end.clear();
                        self.filter_size_min.clear();
                        self.filter_size_max.clear();
                        self.filter_min_w.clear();
                        self.filter_min_h.clear();
                    }
                    _ => self.active_tag_id.clear(),
                }
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
            chip_x += width + 8.0;
        }
        self.draw_selection_pill(ctx, ui, &painter, right - 64.0, chips_y, &theme);
        painter.text(
            egui::pos2(right, chips_y + 13.0),
            Align2::RIGHT_CENTER,
            format!("共 {total} 张"),
            fonts::regular(11.5),
            theme.muted_fg(),
        );

        // grid area
        let grid_rect = Rect::from_min_max(
            egui::pos2(main_rect.left(), chips_y + 42.0),
            egui::pos2(main_rect.right(), main_rect.bottom()),
        );

        let gap = 24.0;
        let min_card_w = self.thumb_size.clamp(120.0, 500.0);
        let avail_w = (main_rect.width() - pad * 2.0).max(min_card_w);
        let columns = (((avail_w + gap) / (min_card_w + gap)).floor() as usize).max(1);
        let card_w = (avail_w - gap * (columns as f32 - 1.0)) / columns as f32;
        let image_h = card_w * 4.0 / 3.0;
        let footer_h = 56.0;
        let card_h = image_h + footer_h;

        let items = self.page_result.items.clone();
        let rows = items.len().div_ceil(columns);
        let content_h = 4.0 + rows as f32 * (card_h + gap);
        let max_scroll = (content_h - grid_rect.height()).max(0.0);

        // mouse wheel scrolling
        if !self.filter_panel_open && !self.prompt_tools_open {
            if let Some(pointer) = ctx.pointer_hover_pos() {
                if grid_rect.contains(pointer) {
                    let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                    if delta.abs() > 0.0 {
                        self.gallery_scroll = (self.gallery_scroll - delta).clamp(0.0, max_scroll);
                    }
                }
            }
        }
        self.gallery_scroll = self.gallery_scroll.clamp(0.0, max_scroll);

        let grid_painter = ui.painter().with_clip_rect(grid_rect);
        let content_top = grid_rect.top() + 4.0 - self.gallery_scroll;

        let pointer = ctx.pointer_hover_pos();
        let click = ctx.input(|input| input.pointer.primary_clicked()) && !prompt_popup_click_guard;

        if items.is_empty() {
            let center = grid_rect.center();
            self.paint_icon(
                ctx,
                &grid_painter,
                "ImageOff",
                Rect::from_center_size(egui::pos2(center.x, center.y - 40.0), Vec2::splat(40.0)),
                theme.muted_fg(),
            );
            grid_painter.text(
                egui::pos2(center.x, center.y + 4.0),
                Align2::CENTER_CENTER,
                if self.scanning {
                    "正在扫描图库…"
                } else {
                    "没有找到符合条件的图片"
                },
                fonts::bold(15.0),
                theme.fg(),
            );
            let hint = match &self.output_dir {
                Some(output) => format!("输出目录：{}", output.display()),
                None => "请先绑定 ComfyUI 的 output 目录".to_owned(),
            };
            grid_painter.text(
                egui::pos2(center.x, center.y + 28.0),
                Align2::CENTER_CENTER,
                hint,
                fonts::regular(11.5),
                theme.muted_fg(),
            );
        }

        for (index, item) in items.iter().enumerate() {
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

            self.request_thumb(ctx, &item.rel_path);
            let id = Id::unique(("gallery-card", &item.rel_path));
            let response = ui.interact(card_rect, id, Sense::click());
            let hovered = response.hovered();
            if hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let hover_t = ctx.animate_bool_with_time(id.with("hover"), hovered, 0.18);
            let scale = 1.0 + 0.025 * hover_t;
            let draw_rect = Rect::from_center_size(card_rect.center(), card_rect.size() * scale);

            let selecting = self.selection_mode;
            let selected = selecting && self.selected_paths.contains(&item.rel_path);
            let favorite = self.is_favorite(&item.rel_path);
            let mut action_clicked = false;

            // shadow on hover
            if hover_t > 0.01 {
                widgets::soft_shadow(&grid_painter, draw_rect, 14.0, 0.5 * hover_t);
            }

            // card background
            let card_bg = if selected {
                theme.accent()
            } else {
                theme.card()
            };
            widgets::fill_rounded(&grid_painter, draw_rect, tokens::RADIUS_XL, card_bg);
            widgets::stroke_rounded(
                &grid_painter,
                draw_rect,
                tokens::RADIUS_XL,
                if selected {
                    theme.primary()
                } else if hover_t > 0.5 {
                    theme.control_border()
                } else {
                    theme.border()
                },
                if selected { 2.0 } else { 1.0 },
            );

            // image (rounded top corners)
            let image_rect = Rect::from_min_size(
                draw_rect.min,
                Vec2::new(draw_rect.width(), draw_rect.height() - footer_h),
            );
            let image_clip = image_rect.intersect(grid_rect);
            let texture = self
                .thumbs
                .get(&item.rel_path)
                .map(|handle| (handle.id(), handle.resolution_vec2()));
            if let Some((thumb_id, thumb_size)) = texture {
                let uv = cover_uv(thumb_size, image_rect.size());
                ui.scope_builder(egui::UiBuilder::new().max_rect(image_clip), |image_ui| {
                    image_ui.set_clip_rect(image_clip);
                    egui::Image::new((thumb_id, thumb_size))
                        .uv(uv)
                        .corner_radius(CornerRadius {
                            nw: tokens::RADIUS_XL as u8,
                            ne: tokens::RADIUS_XL as u8,
                            sw: 0,
                            se: 0,
                        })
                        .fit_to_exact_size(image_rect.size())
                        .paint_at(image_ui, image_rect);
                });
            } else {
                widgets::fill_rounded(&grid_painter, image_rect, tokens::RADIUS_XL, theme.muted());
                self.paint_icon(
                    ctx,
                    &grid_painter,
                    "Image",
                    Rect::from_center_size(image_rect.center(), Vec2::splat(34.0)),
                    theme.muted_fg(),
                );
            }

            if item.is_stack_primary && item.stack_count > 1 {
                let badge_w = 44.0;
                let badge_h = 24.0;
                let badge_rect = Rect::from_min_size(
                    egui::pos2(
                        image_rect.right() - 12.0 - badge_w,
                        image_rect.bottom() - 12.0 - badge_h,
                    ),
                    Vec2::new(badge_w, badge_h),
                );
                widgets::fill_rounded(
                    &grid_painter,
                    badge_rect,
                    12.0,
                    Color32::from_black_alpha(153),
                );
                widgets::stroke_rounded(
                    &grid_painter,
                    badge_rect,
                    12.0,
                    Color32::from_white_alpha(102),
                    2.0,
                );
                self.paint_icon(
                    ctx,
                    &grid_painter,
                    "Layers",
                    Rect::from_center_size(
                        egui::pos2(badge_rect.left() + 16.0, badge_rect.center().y),
                        Vec2::splat(14.0),
                    ),
                    Color32::WHITE,
                );
                grid_painter.text(
                    egui::pos2(badge_rect.left() + 28.0, badge_rect.center().y),
                    Align2::LEFT_CENTER,
                    item.stack_count.to_string(),
                    fonts::mono(11.0),
                    Color32::WHITE,
                );
            }

            // footer background
            let footer_rect = Rect::from_min_max(
                egui::pos2(draw_rect.left(), draw_rect.bottom() - footer_h),
                draw_rect.max,
            );
            widgets::fill_rounded(&grid_painter, footer_rect, tokens::RADIUS_XL, card_bg);

            // filename + meta
            let name_galley = widgets::single_line(
                &grid_painter,
                &item.name,
                fonts::bold(13.5),
                theme.fg().gamma_multiply(0.92),
                footer_rect.width() - 92.0,
            );
            grid_painter.galley(
                egui::pos2(footer_rect.left() + 16.0, footer_rect.top() + 12.0),
                name_galley,
                theme.fg().gamma_multiply(0.92),
            );
            let model_text = if item.model.trim().is_empty() {
                "未知模型".to_owned()
            } else {
                item.model.clone()
            };
            let sampler_text = if item.sampler.trim().is_empty() {
                "—".to_owned()
            } else {
                item.sampler.clone()
            };
            let meta_text = widgets::single_line(
                &grid_painter,
                &format!("{model_text} · {sampler_text}"),
                fonts::regular(11.0),
                theme.muted_fg(),
                footer_rect.width() - 90.0,
            );
            grid_painter.galley(
                egui::pos2(footer_rect.left() + 16.0, footer_rect.top() + 32.0),
                meta_text,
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
                format_size(item.size),
                fonts::mono(9.5),
                theme.fg().gamma_multiply(0.7),
            );

            // favorite heart indicator on the card corner (clickable)
            if !selecting && (favorite || hover_t > 0.3) {
                let heart_rect = Rect::from_min_size(
                    egui::pos2(image_rect.left() + 12.0, image_rect.top() + 12.0),
                    Vec2::splat(26.0),
                );
                let heart_response = ui.interact(
                    heart_rect,
                    Id::unique(("gallery-fav", &item.rel_path)),
                    Sense::click(),
                );
                if heart_response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                widgets::fill_rounded(
                    &grid_painter,
                    heart_rect,
                    13.0,
                    Color32::from_black_alpha((110.0 * if favorite { 1.0 } else { hover_t }) as u8),
                );
                let heart_color = if favorite {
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
                if heart_response.clicked() {
                    self.toggle_favorite(&item.rel_path);
                    action_clicked = true;
                    ctx.request_repaint();
                }
            }

            // hover actions (right column of round buttons)
            if !selecting && hover_t > 0.02 {
                let alpha = (hover_t * 255.0) as u8;
                let actions = ["Heart", "FileImage", "FolderOpen", "Copy", "Info", "Trash2"];
                for (action_index, icon) in actions.iter().enumerate() {
                    let button_center = egui::pos2(
                        image_rect.right() - 30.0,
                        image_rect.top() + 30.0 + action_index as f32 * 44.0,
                    );
                    let button_rect = Rect::from_center_size(button_center, Vec2::splat(36.0));
                    let button_response = ui.interact(
                        button_rect,
                        Id::unique(("gallery-action", &item.rel_path, action_index)),
                        Sense::click(),
                    );
                    if button_response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    widgets::fill_rounded(
                        &grid_painter,
                        button_rect,
                        18.0,
                        Color32::from_rgba_unmultiplied(0, 0, 0, (160.0 * hover_t) as u8),
                    );
                    let color = if *icon == "Heart" && favorite {
                        Color32::from_rgba_unmultiplied(248, 113, 113, alpha)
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
                    if button_response.clicked() && !prompt_popup_click_guard {
                        action_clicked = true;
                        match *icon {
                            "Heart" => {
                                self.toggle_favorite(&item.rel_path);
                                ctx.request_repaint();
                            }
                            "FileImage" => {
                                self.open_image_location(&item.rel_path);
                            }
                            "FolderOpen" => {
                                self.open_favorite_groups_modal(&item.rel_path, &item.name);
                            }
                            "Copy" => {
                                if !item.prompt.trim().is_empty() {
                                    ctx.copy_text(item.prompt.clone());
                                }
                            }
                            "Info" => {
                                self.open_lightbox(ctx, &item.rel_path);
                                return;
                            }
                            _ => {
                                self.modal = Some(Modal::ConfirmDelete {
                                    rel_path: item.rel_path.clone(),
                                    name: item.name.clone(),
                                });
                            }
                        }
                    }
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

            if selecting {
                let center = egui::pos2(image_rect.left() + 24.0, image_rect.top() + 24.0);
                let radius = if selected { 13.0 } else { 12.0 };
                if selected {
                    grid_painter.circle_filled(center, radius, theme.primary());
                    grid_painter.circle_stroke(center, radius, Stroke::new(2.0, theme.primary()));
                    self.paint_icon(
                        ctx,
                        &grid_painter,
                        "Check",
                        Rect::from_center_size(center, Vec2::splat(14.0)),
                        theme.primary_fg(),
                    );
                } else {
                    grid_painter.circle_filled(center, radius, Color32::from_black_alpha(102));
                    grid_painter.circle_stroke(
                        center,
                        radius,
                        Stroke::new(2.0, Color32::from_white_alpha(204)),
                    );
                }
            }

            if selected {
                widgets::stroke_rounded(
                    &grid_painter,
                    draw_rect.expand(1.0),
                    tokens::RADIUS_XL + 1.0,
                    theme.primary(),
                    2.0,
                );
            }

            if (response.clicked() || (hovered && click))
                && !action_clicked
                && !prompt_popup_click_guard
            {
                if selecting {
                    self.toggle_selected(&item.rel_path);
                    ctx.request_repaint();
                } else {
                    self.open_lightbox(ctx, &item.rel_path);
                    return;
                }
            }
        }

        // floating pagination (bottom-right)
        let total_pages = self.page_result.total_pages.max(1);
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
        let prev_rect = Rect::from_center_size(
            egui::pos2(pagination_rect.left() + 20.0, pagination_rect.center().y),
            Vec2::splat(28.0),
        );
        let next_rect = Rect::from_center_size(
            egui::pos2(pagination_rect.left() + 108.0, pagination_rect.center().y),
            Vec2::splat(28.0),
        );
        let prev_response = ui.interact(prev_rect, Id::unique("gallery-page-prev"), Sense::click());
        let next_response = ui.interact(next_rect, Id::unique("gallery-page-next"), Sense::click());
        if prev_response.hovered() || next_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let can_prev = self.page > 1;
        let can_next = self.page < self.page_result.total_pages;
        self.paint_icon(
            ctx,
            &grid_painter,
            "ChevronLeft",
            Rect::from_center_size(prev_rect.center(), Vec2::splat(14.0)),
            if can_prev {
                theme.fg()
            } else {
                theme.muted_fg().gamma_multiply(0.5)
            },
        );
        grid_painter.text(
            egui::pos2(pagination_rect.left() + 36.0, pagination_rect.center().y),
            Align2::LEFT_CENTER,
            format!("第 {} / {} 页", self.page, total_pages),
            fonts::regular(12.0),
            theme.fg(),
        );
        self.paint_icon(
            ctx,
            &grid_painter,
            "ChevronRight",
            Rect::from_center_size(next_rect.center(), Vec2::splat(14.0)),
            if can_next {
                theme.fg()
            } else {
                theme.muted_fg().gamma_multiply(0.5)
            },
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
            format!("{} 张/页", self.page_size()),
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        if prev_response.clicked() && can_prev && !prompt_popup_click_guard {
            self.page -= 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        if next_response.clicked() && can_next && !prompt_popup_click_guard {
            self.page += 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        self.draw_drag_overlay(ctx, ui, main_rect);
        self.draw_batch_bar(ctx, ui, area);
        self.draw_prompt_tools_popup(ctx, ui, prompt_tools_rect, &theme);
    }
    fn draw_filter_panel(&mut self, ctx: &Context, anchor: Rect) {
        let theme = self.theme.clone();
        let mut date_start = self.filter_date_start.clone();
        let mut date_end = self.filter_date_end.clone();
        let mut size_min = self.filter_size_min.clone();
        let mut size_max = self.filter_size_max.clone();
        let mut min_w = self.filter_min_w.clone();
        let mut min_h = self.filter_min_h.clone();
        let mut stacking = self.stacking_enabled;
        let mut changed = false;
        let mut reset = false;
        let mut stacking_changed = false;
        let panel_pos = egui::pos2(anchor.right() - 320.0, anchor.bottom() + 8.0);
        let full = ctx.content_rect();
        let mut backdrop_clicked = false;
        egui::Area::new(Id::unique("gallery-filter-backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(full.min)
            .fade_in(false)
            .show(ctx, |ui| {
                let (_, response) = ui.allocate_exact_size(full.size(), Sense::click());
                if response.clicked() {
                    backdrop_clicked = true;
                }
            });
        let response = egui::Area::new(Id::unique("gallery-filter-panel"))
            .order(egui::Order::Foreground)
            .fixed_pos(panel_pos)
            .fade_in(false)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(theme.popover())
                    .stroke(Stroke::new(1.0, theme.border()))
                    .corner_radius(14.0)
                    .inner_margin(16)
                    .show(ui, |ui| {
                        ui.set_width(288.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("筛选条件")
                                    .font(fonts::bold(14.0))
                                    .color(theme.fg()),
                            );
                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("重置")
                                                .font(fonts::regular(11.5))
                                                .color(theme.muted_fg()),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    reset = true;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("日期范围")
                                .font(fonts::regular(11.0))
                                .color(theme.muted_fg()),
                        );
                        ui.horizontal(|ui| {
                            changed |= filter_text_edit(
                                ui,
                                &mut date_start,
                                "开始日期",
                                "filter-date-start",
                                &theme,
                            );
                            ui.label(RichText::new("-").color(theme.muted_fg()));
                            changed |= filter_text_edit(
                                ui,
                                &mut date_end,
                                "结束日期",
                                "filter-date-end",
                                &theme,
                            );
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("文件大小 (MB)")
                                .font(fonts::regular(11.0))
                                .color(theme.muted_fg()),
                        );
                        ui.horizontal(|ui| {
                            changed |= filter_text_edit(
                                ui,
                                &mut size_min,
                                "最小",
                                "filter-size-min",
                                &theme,
                            );
                            ui.label(RichText::new("-").color(theme.muted_fg()));
                            changed |= filter_text_edit(
                                ui,
                                &mut size_max,
                                "最大",
                                "filter-size-max",
                                &theme,
                            );
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("最小尺寸 (px)")
                                .font(fonts::regular(11.0))
                                .color(theme.muted_fg()),
                        );
                        ui.horizontal(|ui| {
                            changed |=
                                filter_text_edit(ui, &mut min_w, "宽", "filter-min-w", &theme);
                            ui.label(RichText::new("x").color(theme.muted_fg()));
                            changed |=
                                filter_text_edit(ui, &mut min_h, "高", "filter-min-h", &theme);
                        });
                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(6.0);
                        if ui
                            .checkbox(
                                &mut stacking,
                                RichText::new("自动折叠相似图片")
                                    .font(fonts::regular(12.0))
                                    .color(theme.fg()),
                            )
                            .changed()
                        {
                            stacking_changed = true;
                        }
                    });
            });
        let panel_rect = response.response.rect;
        if backdrop_clicked {
            self.filter_panel_open = false;
        }
        if ctx.input(|input| input.pointer.primary_clicked()) {
            if let Some(pointer) = ctx.pointer_hover_pos() {
                if !panel_rect.contains(pointer) && !anchor.contains(pointer) {
                    self.filter_panel_open = false;
                }
            }
        }
        if reset {
            self.filter_date_start.clear();
            self.filter_date_end.clear();
            self.filter_size_min.clear();
            self.filter_size_max.clear();
            self.filter_min_w.clear();
            self.filter_min_h.clear();
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
            return;
        }
        if changed {
            self.filter_date_start = date_start;
            self.filter_date_end = date_end;
            self.filter_size_min = size_min;
            self.filter_size_max = size_max;
            self.filter_min_w = min_w;
            self.filter_min_h = min_h;
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        if stacking_changed {
            self.stacking_enabled = stacking;
            if let Err(error) =
                comfy_core::ui_state::save_stacking_preference(&self.data_dir, stacking)
            {
                self.set_status(format!("保存连拍叠图设置失败：{error}"));
            }
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
    }
}

fn filter_text_edit(
    ui: &mut Ui,
    value: &mut String,
    placeholder: &str,
    id: &str,
    theme: &Theme,
) -> bool {
    let frame = egui::Frame::NONE
        .fill(theme.background())
        .stroke(Stroke::new(1.0, theme.tokens.input.to_color32()))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(8, 6));
    let response = ui.add(
        egui::TextEdit::singleline(value)
            .id(Id::unique(("filter-input", id)))
            .frame(frame)
            .desired_width(118.0)
            .font(fonts::regular(11.5))
            .text_color(theme.fg())
            .hint_text(RichText::new(placeholder).color(theme.muted_fg())),
    );
    response.changed()
}
