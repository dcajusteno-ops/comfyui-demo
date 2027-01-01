use egui::{Align2, Color32, Context, Id, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2};

use comfy_ui::fonts;
use comfy_ui::theme::Theme;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::proto_common::cover_uv;
use crate::{format_size, GateScreen, Modal, PrototypeApp};

impl PrototypeApp {
    pub fn draw_gallery(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let overlay_was_open = self.modal.is_some()
            || self.prompt_template_dialog_open
            || self.select_open.is_some()
            || self.prompt_tools_open
            || self.utility_menu_open
            || self.batch_tag_menu.is_some()
            || self.filter_panel_open
            || self.sidebar_tags_popover_open;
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
        let subtitle = if self.scanning && self.all_items.is_empty() {
            "正在扫描图库…".to_owned()
        } else if self.scanning {
            format!("当前结果 {total} 张 · 正在刷新…")
        } else {
            format!("当前结果 {total} 张")
        };

        // header controls: title row, search + toolbar row, filter row
        let controls_y = header_top + 58.0;
        let toolbar_width = 476.0;
        let toolbar_left = right - toolbar_width;
        let pill_reserve = if self.selection_mode { 204.0 } else { 0.0 };
        let inline_search_w = toolbar_left - 12.0 - left - pill_reserve;
        let wrap_toolbar = inline_search_w < 200.0;
        let toolbar_y = if wrap_toolbar {
            controls_y + 48.0
        } else {
            controls_y + 2.0
        };
        let search_w = if wrap_toolbar {
            288.0_f32.min(right - left)
        } else {
            inline_search_w.min(288.0)
        };
        let search_rect =
            Rect::from_min_size(egui::pos2(left, controls_y), Vec2::new(search_w, 40.0));
        let sparkles_rect =
            Rect::from_min_size(egui::pos2(right - 36.0, toolbar_y), Vec2::splat(36.0));
        let prompt_tools_rect = Rect::from_min_size(
            egui::pos2(sparkles_rect.left() - 6.0 - 36.0, toolbar_y),
            Vec2::splat(36.0),
        );
        let sliders_rect = Rect::from_min_size(
            egui::pos2(prompt_tools_rect.left() - 6.0 - 36.0, toolbar_y),
            Vec2::splat(36.0),
        );
        let sep_x = sliders_rect.left() - 8.0;
        let thumb_slider_rect = Rect::from_min_size(
            egui::pos2(sep_x - 8.0 - 116.0, toolbar_y),
            Vec2::new(116.0, 36.0),
        );
        let grid_icon_rect = Rect::from_center_size(
            egui::pos2(thumb_slider_rect.left() - 14.0, toolbar_y + 18.0),
            Vec2::splat(16.0),
        );
        let sort_rect = Rect::from_min_size(
            egui::pos2(thumb_slider_rect.left() - 28.0 - 112.0, toolbar_y),
            Vec2::new(112.0, 36.0),
        );
        let stack_rect = Rect::from_min_size(
            egui::pos2(sort_rect.left() - 6.0 - 36.0, toolbar_y),
            Vec2::splat(36.0),
        );
        let fav_rect = Rect::from_min_size(
            egui::pos2(stack_rect.left() - 6.0 - 36.0, toolbar_y),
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
            "搜索文件名、Prompt、模型、LoRA…",
            "gallery-search",
        );
        if !self.search_query.is_empty() {
            let clear_rect = Rect::from_center_size(
                egui::pos2(search_rect.right() - 20.0, search_rect.center().y),
                Vec2::splat(24.0),
            );
            let clear_response = ui.interact(
                clear_rect,
                Id::unique("gallery-search-clear"),
                Sense::click(),
            );
            if clear_response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            self.paint_icon(
                ctx,
                &painter,
                "X",
                Rect::from_center_size(clear_rect.center(), Vec2::splat(13.0)),
                if clear_response.hovered() {
                    theme.fg()
                } else {
                    theme.muted_fg()
                },
            );
            if clear_response.clicked() {
                self.search_query.clear();
                self.last_search_applied.clear();
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
        }
        if self.search_query != self.last_search_applied {
            self.last_search_applied = self.search_query.clone();
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        if self.selection_mode {
            self.draw_selection_pill(
                ctx,
                ui,
                &painter,
                search_rect.right() + 12.0,
                controls_y + 7.0,
                &theme,
            );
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
        if let Some((sort_by, sort_order)) = self.sort_dropdown(ctx, ui, sort_rect, "gallery-sort")
        {
            self.sort_by = sort_by;
            self.sort_order = sort_order;
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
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

        painter.line_segment(
            [
                egui::pos2(sep_x, toolbar_y + 8.0),
                egui::pos2(sep_x, toolbar_y + 28.0),
            ],
            Stroke::new(1.0, theme.border()),
        );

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
        self.paint_icon(ctx, &painter, "Grid", grid_icon_rect, theme.muted_fg());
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

        // filter row: date chip, searchable model / LoRA selects, clear actions, performance badge
        let chips_y = controls_y + 50.0 + if wrap_toolbar { 48.0 } else { 0.0 };
        let chip_h = 34.0;
        let date_label = if !self.date_start.trim().is_empty() || !self.date_end.trim().is_empty() {
            let start = if self.date_start.trim().is_empty() {
                "…"
            } else {
                self.date_start.trim()
            };
            let end = if self.date_end.trim().is_empty() {
                "…"
            } else {
                self.date_end.trim()
            };
            format!("{start} ~ {end}")
        } else {
            match self.date_preset.as_str() {
                "today" => "今天".to_owned(),
                "last7" => "最近7天".to_owned(),
                "month" => "本月".to_owned(),
                _ => "全部时间".to_owned(),
            }
        };
        let date_text = format!("日期：{date_label}");
        let date_w = 28.0 + date_text.chars().count() as f32 * 12.0;
        let date_rect = Rect::from_min_size(egui::pos2(left, chips_y), Vec2::new(date_w, chip_h));
        let date_active = !self.date_preset.is_empty()
            || !self.date_start.trim().is_empty()
            || !self.date_end.trim().is_empty();
        if draw_chip(
            ctx,
            ui,
            &painter,
            date_rect,
            &date_text,
            date_active,
            &theme,
        ) {
            if !self.date_start.trim().is_empty() || !self.date_end.trim().is_empty() {
                self.date_start.clear();
                self.date_end.clear();
                self.date_preset.clear();
            } else {
                self.date_preset = match self.date_preset.as_str() {
                    "today" => "last7",
                    "last7" => "month",
                    "month" => "",
                    _ => "today",
                }
                .to_owned();
            }
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        let mut chip_x = date_rect.right() + 8.0;
        let model_rect = Rect::from_min_size(egui::pos2(chip_x, chips_y), Vec2::new(180.0, chip_h));
        let model_selected = self.model_filter.clone();
        let model_options = std::mem::take(&mut self.model_options);
        let picked_model = self.searchable_select(
            ctx,
            ui,
            model_rect,
            "gallery-model",
            &model_selected,
            "全部模型",
            &model_options,
            true,
            "搜索模型...",
        );
        self.model_options = model_options;
        if let Some(value) = picked_model {
            if value != self.model_filter {
                self.model_filter = value;
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
        }
        chip_x = model_rect.right() + 8.0;
        let lora_rect = Rect::from_min_size(egui::pos2(chip_x, chips_y), Vec2::new(180.0, chip_h));
        let lora_selected = self.lora_filter.clone();
        let lora_options = std::mem::take(&mut self.lora_options);
        let picked_lora = self.searchable_select(
            ctx,
            ui,
            lora_rect,
            "gallery-lora",
            &lora_selected,
            "全部 LoRA",
            &lora_options,
            true,
            "搜索 LoRA...",
        );
        self.lora_options = lora_options;
        if let Some(value) = picked_lora {
            if value != self.lora_filter {
                self.lora_filter = value;
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
        }
        chip_x = lora_rect.right() + 8.0;

        let active_tag_name = if self.active_tag_id.is_empty() {
            None
        } else {
            self.tags
                .iter()
                .find(|tag| tag.id == self.active_tag_id)
                .map(|tag| tag.name.clone())
        };
        if let Some(name) = active_tag_name {
            let label = format!("标签：{name}");
            let width = 28.0 + label.chars().count() as f32 * 12.0;
            let rect = Rect::from_min_size(egui::pos2(chip_x, chips_y), Vec2::new(width, chip_h));
            if draw_chip(ctx, ui, &painter, rect, &label, true, &theme) {
                self.active_tag_id.clear();
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
            chip_x += width + 8.0;
        }
        if advanced_active {
            let label = "高级筛选";
            let width = 28.0 + label.chars().count() as f32 * 12.0;
            let rect = Rect::from_min_size(egui::pos2(chip_x, chips_y), Vec2::new(width, chip_h));
            if draw_chip(ctx, ui, &painter, rect, label, true, &theme) {
                self.filter_date_start.clear();
                self.filter_date_end.clear();
                self.filter_size_min.clear();
                self.filter_size_max.clear();
                self.filter_min_w.clear();
                self.filter_min_h.clear();
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
            chip_x += width + 8.0;
        }
        let has_workbench_filters = !self.date_preset.is_empty()
            || !self.date_start.trim().is_empty()
            || !self.date_end.trim().is_empty()
            || !self.model_filter.is_empty()
            || !self.lora_filter.is_empty()
            || !self.active_tag_id.is_empty();
        let has_clearable_filters =
            has_workbench_filters || !self.search_query.is_empty() || advanced_active;
        if has_workbench_filters {
            let label = "清空工作台筛选";
            let width = 28.0 + label.chars().count() as f32 * 12.0;
            let rect = Rect::from_min_size(egui::pos2(chip_x, chips_y), Vec2::new(width, chip_h));
            if draw_chip(ctx, ui, &painter, rect, label, false, &theme) {
                self.date_preset.clear();
                self.date_start.clear();
                self.date_end.clear();
                self.model_filter.clear();
                self.lora_filter.clear();
                self.active_tag_id.clear();
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
            chip_x += width + 8.0;
        }
        if has_clearable_filters {
            let label = "清空全部筛选";
            let width = 28.0 + label.chars().count() as f32 * 12.0;
            let rect = Rect::from_min_size(egui::pos2(chip_x, chips_y), Vec2::new(width, chip_h));
            if draw_chip(ctx, ui, &painter, rect, label, false, &theme) {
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
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
            chip_x += width + 8.0;
        }
        let perf_mode = self.perf.mode == "performance"
            || (self.perf.mode == "auto" && self.all_items.len() >= 3000);
        if perf_mode {
            let badge_rect =
                Rect::from_min_size(egui::pos2(chip_x, chips_y), Vec2::new(88.0, chip_h));
            let primary = theme.primary();
            widgets::fill_rounded(
                &painter,
                badge_rect,
                17.0,
                Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 18),
            );
            widgets::stroke_rounded(
                &painter,
                badge_rect,
                17.0,
                Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 60),
                1.0,
            );
            painter.circle_filled(
                egui::pos2(badge_rect.left() + 14.0, badge_rect.center().y),
                3.0,
                primary,
            );
            painter.text(
                egui::pos2(badge_rect.left() + 24.0, badge_rect.center().y),
                Align2::LEFT_CENTER,
                "性能优先",
                fonts::regular(11.0),
                primary,
            );
        }
        // grid area
        let grid_rect = Rect::from_min_max(
            egui::pos2(main_rect.left(), chips_y + chip_h + 16.0),
            egui::pos2(main_rect.right(), main_rect.bottom()),
        );

        let gap = 24.0;
        let top_pad = 8.0;
        let min_card_w = self.thumb_size.clamp(120.0, 500.0);
        let avail_w = (main_rect.width() - pad * 2.0).max(min_card_w);
        let columns = (((avail_w + gap) / (min_card_w + gap)).floor() as usize).max(1);
        let card_w = (avail_w - gap * (columns as f32 - 1.0)) / columns as f32;
        let image_h = card_w * 4.0 / 3.0;
        let footer_h = 56.0;
        let card_h = image_h + footer_h;

        let items = self.page_result.items.clone();
        let rows = items.len().div_ceil(columns);
        let content_h = top_pad + rows as f32 * (card_h + gap);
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
        let content_top = grid_rect.top() + top_pad - self.gallery_scroll;

        let pointer = ctx.pointer_hover_pos();
        let overlay_open = overlay_was_open
            || self.modal.is_some()
            || self.prompt_template_dialog_open
            || self.select_open.is_some()
            || self.prompt_tools_open
            || self.utility_menu_open
            || self.batch_tag_menu.is_some()
            || self.filter_panel_open;
        let batch_bar_guard = self.selection_mode
            && ctx.input(|input| input.pointer.primary_clicked())
            && ctx
                .input(|input| input.pointer.interact_pos())
                .map(|pos| pos.y >= area.bottom() - 144.0 && pos.y <= area.bottom() - 32.0)
                .unwrap_or(false);
        let pagination_guard = ctx.input(|input| input.pointer.primary_clicked())
            && ctx
                .input(|input| input.pointer.interact_pos())
                .map(|pos| {
                    let rect = Rect::from_min_size(
                        egui::pos2(
                            grid_rect.right() - pad - 480.0,
                            grid_rect.bottom() - 24.0 - 40.0,
                        ),
                        Vec2::new(480.0, 40.0),
                    );
                    rect.contains(pos)
                })
                .unwrap_or(false);
        let click = ctx.input(|input| input.pointer.primary_clicked())
            && !prompt_popup_click_guard
            && !overlay_open
            && !batch_bar_guard
            && !pagination_guard;

        if items.is_empty() {
            let has_top_filters = !self.search_query.trim().is_empty()
                || !self.date_preset.is_empty()
                || !self.date_start.trim().is_empty()
                || !self.date_end.trim().is_empty()
                || !self.model_filter.is_empty()
                || !self.lora_filter.is_empty()
                || !self.active_tag_id.is_empty()
                || !self.filter_date_start.trim().is_empty()
                || !self.filter_date_end.trim().is_empty()
                || !self.filter_size_min.trim().is_empty()
                || !self.filter_size_max.trim().is_empty()
                || !self.filter_min_w.trim().is_empty()
                || !self.filter_min_h.trim().is_empty();
            let center = grid_rect.center();
            self.paint_icon(
                ctx,
                &grid_painter,
                "ImageIcon",
                Rect::from_center_size(egui::pos2(center.x, center.y - 52.0), Vec2::splat(40.0)),
                theme.muted_fg(),
            );
            let message = if self.scanning {
                "正在扫描图库…"
            } else if has_top_filters {
                "当前目录有图片，但被搜索或筛选条件过滤了"
            } else {
                "当前目录暂无图片"
            };
            grid_painter.text(
                egui::pos2(center.x, center.y - 8.0),
                Align2::CENTER_CENTER,
                message,
                fonts::bold(15.0),
                theme.fg(),
            );
            let hint = match &self.output_dir {
                Some(output) => format!("输出目录：{}", output.display()),
                None => "请先绑定 ComfyUI 的 output 目录".to_owned(),
            };
            grid_painter.text(
                egui::pos2(center.x, center.y + 18.0),
                Align2::CENTER_CENTER,
                hint,
                fonts::regular(11.5),
                theme.muted_fg(),
            );
            if has_top_filters && !self.scanning {
                let clear_rect = Rect::from_center_size(
                    egui::pos2(center.x, center.y + 58.0),
                    Vec2::new(148.0, 34.0),
                );
                let clear_response = ui.interact(
                    clear_rect,
                    Id::unique("gallery-empty-clear"),
                    Sense::click(),
                );
                if clear_response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                widgets::fill_rounded(
                    &grid_painter,
                    clear_rect,
                    17.0,
                    if clear_response.hovered() {
                        theme.accent()
                    } else {
                        theme.secondary()
                    },
                );
                widgets::stroke_rounded(&grid_painter, clear_rect, 17.0, theme.border(), 1.0);
                grid_painter.text(
                    clear_rect.center(),
                    Align2::CENTER_CENTER,
                    "清空搜索和筛选",
                    fonts::bold(12.0),
                    theme.fg(),
                );
                if clear_response.clicked() {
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
                    self.page = 1;
                    self.gallery_scroll = 0.0;
                    self.refresh_page(ctx);
                }
            }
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
            let card_hit = card_rect.intersect(grid_rect);
            if !card_hit.is_positive() {
                continue;
            }
            let id = Id::unique(("gallery-card", &item.rel_path));
            let response = ui.interact(card_hit, id, Sense::click());
            let pointer_in_card = pointer.map(|p| card_hit.contains(p)).unwrap_or(false);
            let hovered = response.hovered() || pointer_in_card;
            if hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let hover_t = ctx.animate_bool_with_time(id.with("hover"), hovered, 0.18);
            let draw_rect = card_rect;

            let selecting = self.selection_mode;
            let selected = selecting && self.selected_paths.contains(&item.rel_path);
            let favorite = self.is_favorite(&item.rel_path);
            let mut action_clicked = false;

            let (nx, ny) = if hover_t > 0.01 {
                pointer
                    .map(|p| {
                        let nx = ((p.x - card_rect.center().x)
                            / (card_rect.width() / 2.0).max(1.0))
                        .clamp(-1.0, 1.0);
                        let ny = ((p.y - card_rect.center().y)
                            / (card_rect.height() / 2.0).max(1.0))
                        .clamp(-1.0, 1.0);
                        (nx, ny)
                    })
                    .unwrap_or((0.0, 0.0))
            } else {
                (0.0, 0.0)
            };
            let rot_y = nx * 10.0_f32.to_radians() * hover_t;
            let rot_x = -ny * 10.0_f32.to_radians() * hover_t;
            let (sin_x, cos_x) = rot_x.sin_cos();
            let (sin_y, cos_y) = rot_y.sin_cos();
            let focal = 1000.0;
            let center = draw_rect.center();
            let project = |pos: egui::Pos2| -> egui::Pos2 {
                let dx = pos.x - center.x;
                let dy = pos.y - center.y;
                let x1 = dx * cos_y;
                let z1 = -dx * sin_y;
                let y2 = dy * cos_x - z1 * sin_x;
                let z2 = dy * sin_x + z1 * cos_x;
                let scale = focal / (focal + z2);
                egui::pos2(center.x + x1 * scale, center.y + y2 * scale)
            };

            // subtle resting shadow + stronger hover shadow (tilted with the card)
            widgets::card_shadow_projected(
                &grid_painter,
                draw_rect,
                tokens::RADIUS_XL,
                hover_t,
                project,
            );

            // card background
            let card_bg = if selected {
                theme.accent()
            } else {
                theme.card()
            };
            widgets::projected_rounded_rect(
                &grid_painter,
                draw_rect,
                tokens::RADIUS_XL,
                card_bg,
                project,
            );

            // image (rounded top corners)
            let image_rect = Rect::from_min_size(
                draw_rect.min,
                Vec2::new(draw_rect.width(), draw_rect.height() - footer_h),
            );
            let image_clip = grid_rect;
            let texture = self
                .thumbs
                .get(&item.rel_path)
                .map(|handle| (handle.id(), handle.resolution_vec2()));
            if let Some((thumb_id, thumb_size)) = texture {
                let zoom = 1.0 + 0.10 * hover_t;
                let uv = cover_uv(thumb_size, image_rect.size());
                let uv = Rect::from_center_size(uv.center(), uv.size() / zoom);
                ui.scope_builder(egui::UiBuilder::new().max_rect(image_clip), |image_ui| {
                    image_ui.set_clip_rect(image_clip);
                    widgets::textured_rounded_top_quad(
                        image_ui.painter(),
                        thumb_id,
                        image_rect,
                        uv,
                        tokens::RADIUS_XL,
                        project,
                        Color32::WHITE,
                    );
                });
            } else {
                widgets::projected_rounded_rect_corners(
                    &grid_painter,
                    image_rect,
                    tokens::RADIUS_XL,
                    [true, true, false, false],
                    theme.muted(),
                    theme.muted(),
                    project,
                );
                self.paint_icon_projected(
                    ctx,
                    &grid_painter,
                    "ImageIcon",
                    Rect::from_center_size(image_rect.center(), Vec2::splat(34.0)),
                    theme.muted_fg(),
                    project,
                );
            }

            if item.is_stack_primary && item.stack_count > 1 {
                let badge_h = 24.0;
                let stack_text = item.stack_count.to_string();
                let approx_badge_center =
                    egui::pos2(image_rect.right() - 34.0, image_rect.bottom() - 24.0);
                let badge_scale = projected_scale(project, approx_badge_center);
                let badge_galley = widgets::single_line(
                    &grid_painter,
                    &stack_text,
                    fonts::mono(11.0 * badge_scale),
                    Color32::WHITE,
                    100.0 * badge_scale,
                );
                let badge_w = (28.0 + badge_galley.size().x / badge_scale + 10.0).max(44.0);
                let badge_rect = Rect::from_min_size(
                    egui::pos2(
                        image_rect.right() - 12.0 - badge_w,
                        image_rect.bottom() - 12.0 - badge_h,
                    ),
                    Vec2::new(badge_w, badge_h),
                );
                widgets::projected_rounded_rect(
                    &grid_painter,
                    badge_rect,
                    12.0,
                    Color32::from_black_alpha(153),
                    project,
                );
                widgets::projected_rounded_rect_stroke(
                    &grid_painter,
                    badge_rect,
                    12.0,
                    Color32::from_white_alpha(102),
                    2.0,
                    project,
                );
                self.paint_icon_projected(
                    ctx,
                    &grid_painter,
                    "Layers",
                    Rect::from_center_size(
                        egui::pos2(badge_rect.left() + 16.0, badge_rect.center().y),
                        Vec2::splat(14.0),
                    ),
                    Color32::WHITE,
                    project,
                );
                let badge_text_anchor =
                    project(egui::pos2(badge_rect.left() + 28.0, badge_rect.center().y));
                let badge_angle = projected_angle(project, badge_rect.center());
                grid_painter.add(egui::Shape::Text(projected_text_shape(
                    badge_text_anchor,
                    badge_galley,
                    Color32::WHITE,
                    badge_angle,
                    Align2::LEFT_CENTER,
                )));
            }

            // footer background: from-card to-card/50 gradient with rounded bottom corners
            let footer_rect = Rect::from_min_max(
                egui::pos2(draw_rect.left(), draw_rect.bottom() - footer_h),
                draw_rect.max,
            );
            let footer_bottom =
                Color32::from_rgba_unmultiplied(card_bg.r(), card_bg.g(), card_bg.b(), 128);
            widgets::projected_rounded_rect_corners(
                &grid_painter,
                footer_rect,
                tokens::RADIUS_XL,
                [false, false, true, true],
                card_bg,
                footer_bottom,
                project,
            );

            // filename + note icon + size badge
            let footer_center = footer_rect.center();
            let footer_angle = projected_angle(project, footer_center);
            let footer_scale = projected_scale(project, footer_center);
            let footer_pad_x = 16.0;

            let size_text = format_size(item.size);
            let size_color = theme.fg().gamma_multiply(0.75);
            let badge_h = 22.0;
            let approx_size_center =
                egui::pos2(footer_rect.right() - footer_pad_x - 28.0, footer_center.y);
            let size_scale = projected_scale(project, approx_size_center);
            let size_galley = widgets::single_line(
                &grid_painter,
                &size_text,
                fonts::mono(11.0 * size_scale),
                size_color,
                160.0 * size_scale,
            );
            let badge_w = (size_galley.size().x / size_scale + 16.0).max(52.0);
            let badge_rect = Rect::from_min_size(
                egui::pos2(
                    footer_rect.right() - footer_pad_x - badge_w,
                    footer_center.y - badge_h * 0.5,
                ),
                Vec2::new(badge_w, badge_h),
            );
            widgets::projected_rounded_rect(&grid_painter, badge_rect, 6.0, theme.muted(), project);
            let size_anchor = project(badge_rect.center());
            let size_angle = projected_angle(project, badge_rect.center());
            grid_painter.add(egui::Shape::Text(projected_text_shape(
                size_anchor,
                size_galley,
                size_color,
                size_angle,
                Align2::CENTER_CENTER,
            )));

            let has_note = self
                .notes
                .get(&item.rel_path)
                .map(|note| !note.trim().is_empty())
                .unwrap_or(false);
            let name_right_limit = if has_note {
                let note_center_x = badge_rect.left() - 8.0 - 6.5;
                self.paint_icon_projected(
                    ctx,
                    &grid_painter,
                    "StickyNote",
                    Rect::from_center_size(
                        egui::pos2(note_center_x, footer_center.y),
                        Vec2::splat(13.0),
                    ),
                    Color32::from_rgb(217, 119, 6),
                    project,
                );
                note_center_x - 6.5 - 8.0
            } else {
                badge_rect.left() - 10.0
            };
            let name_color = theme.fg().gamma_multiply(0.92);
            let name_left = footer_rect.left() + footer_pad_x;
            let name_max_w = (name_right_limit - name_left).max(24.0);
            let name_anchor = project(egui::pos2(name_left, footer_center.y));
            let name_galley = widgets::single_line(
                &grid_painter,
                &item.name,
                fonts::bold(14.0 * footer_scale),
                name_color,
                name_max_w * footer_scale,
            );
            grid_painter.add(egui::Shape::Text(projected_text_shape(
                name_anchor,
                name_galley,
                name_color,
                footer_angle,
                Align2::LEFT_CENTER,
            )));
            widgets::projected_rounded_rect_stroke(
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
                project,
            );

            // hover actions (right column of round buttons)
            if !selecting && hover_t > 0.02 {
                let alpha = (hover_t * 255.0) as u8;
                let actions = ["Heart", "FileImage", "Tags", "Trash2"];
                for (action_index, icon) in actions.iter().enumerate() {
                    let slide = (1.0 - hover_t) * 8.0;
                    let button_center = egui::pos2(
                        image_rect.right() - 30.0 + slide,
                        image_rect.top() + 30.0 + action_index as f32 * 44.0,
                    );
                    let button_rect = Rect::from_center_size(button_center, Vec2::splat(36.0));
                    let button_hit = projected_bounds(project, button_rect).intersect(grid_rect);
                    if !button_hit.is_positive() {
                        continue;
                    }
                    let tip = match *icon {
                        "Heart" => "管理收藏",
                        "FileImage" => "打开文件位置",
                        "Tags" => "管理标签",
                        _ => "删除图片",
                    };
                    let button_response = ui
                        .interact(
                            button_hit,
                            Id::unique(("gallery-action", &item.rel_path, action_index)),
                            Sense::click(),
                        )
                        .on_hover_text(tip);
                    let button_hovered = button_response.hovered()
                        || pointer.map(|p| button_hit.contains(p)).unwrap_or(false);
                    if button_hovered {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let pressed = button_response.is_pointer_button_down_on();
                    let draw_size = if pressed {
                        32.0
                    } else if button_hovered {
                        38.0
                    } else {
                        36.0
                    };
                    let draw_rect = Rect::from_center_size(button_center, Vec2::splat(draw_size));
                    let (hover_bg, hover_fg) = match *icon {
                        "Heart" => (Color32::WHITE, Color32::from_rgb(239, 68, 68)),
                        "FileImage" => (Color32::WHITE, Color32::from_rgb(245, 158, 11)),
                        "Tags" => (Color32::WHITE, Color32::from_rgb(59, 130, 246)),
                        _ => (Color32::from_rgb(239, 68, 68), Color32::WHITE),
                    };
                    let bg = if button_hovered {
                        Color32::from_rgba_unmultiplied(
                            hover_bg.r(),
                            hover_bg.g(),
                            hover_bg.b(),
                            alpha,
                        )
                    } else {
                        Color32::from_rgba_unmultiplied(0, 0, 0, (160.0 * hover_t) as u8)
                    };
                    if button_hovered {
                        let projected_button = projected_bounds(project, draw_rect);
                        widgets::soft_shadow(
                            &grid_painter,
                            projected_button,
                            draw_size / 2.0,
                            0.35,
                        );
                    } else if let (Some(blur_handle), Some(thumb_handle)) = (
                        self.thumb_blurs.get(&item.rel_path),
                        self.thumbs.get(&item.rel_path),
                    ) {
                        let zoom = 1.0 + 0.10 * hover_t;
                        let uv = cover_uv(thumb_handle.resolution_vec2(), image_rect.size());
                        let uv = Rect::from_center_size(uv.center(), uv.size() / zoom);
                        let half = draw_size / 2.0;
                        let u0 = (button_center.x - half - image_rect.left()) / image_rect.width();
                        let v0 = (button_center.y - half - image_rect.top()) / image_rect.height();
                        let u1 = (button_center.x + half - image_rect.left()) / image_rect.width();
                        let v1 = (button_center.y + half - image_rect.top()) / image_rect.height();
                        let blur_uv = Rect::from_min_max(
                            egui::pos2(uv.left() + u0 * uv.width(), uv.top() + v0 * uv.height()),
                            egui::pos2(uv.left() + u1 * uv.width(), uv.top() + v1 * uv.height()),
                        );
                        widgets::textured_circle_projected(
                            &grid_painter,
                            blur_handle.id(),
                            draw_rect,
                            blur_uv,
                            Color32::from_white_alpha(alpha),
                            project,
                        );
                    }
                    widgets::projected_rounded_rect(
                        &grid_painter,
                        draw_rect,
                        draw_size / 2.0,
                        bg,
                        project,
                    );
                    let color = if button_hovered {
                        Color32::from_rgba_unmultiplied(
                            hover_fg.r(),
                            hover_fg.g(),
                            hover_fg.b(),
                            alpha,
                        )
                    } else if *icon == "Heart" && favorite {
                        Color32::from_rgba_unmultiplied(248, 113, 113, alpha)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, alpha)
                    };
                    self.paint_icon_projected(
                        ctx,
                        &grid_painter,
                        icon,
                        Rect::from_center_size(button_center, Vec2::splat(16.0)),
                        color,
                        project,
                    );
                    if !overlay_open
                        && !batch_bar_guard
                        && !pagination_guard
                        && (button_response.clicked() || (button_hovered && click))
                        && !prompt_popup_click_guard
                    {
                        action_clicked = true;
                        match *icon {
                            "Heart" => {
                                self.toggle_favorite(&item.rel_path);
                                ctx.request_repaint();
                            }
                            "FileImage" => {
                                self.open_image_location(&item.rel_path);
                            }
                            "Tags" => {
                                self.open_lightbox(ctx, &item.rel_path);
                                self.lightbox_tags_open = true;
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
                        128.0,
                        Color32::from_rgb(255, 255, 255),
                        0.08 * hover_t,
                    );
                }
            }

            if selecting {
                let center = egui::pos2(image_rect.left() + 24.0, image_rect.top() + 24.0);
                let radius = if selected { 13.0 } else { 12.0 };
                let circle_rect = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
                if selected {
                    widgets::projected_rounded_rect(
                        &grid_painter,
                        circle_rect,
                        radius,
                        theme.primary(),
                        project,
                    );
                    widgets::projected_rounded_rect_stroke(
                        &grid_painter,
                        circle_rect,
                        radius,
                        theme.primary(),
                        2.0,
                        project,
                    );
                    self.paint_icon_projected(
                        ctx,
                        &grid_painter,
                        "Check",
                        Rect::from_center_size(center, Vec2::splat(14.0)),
                        theme.primary_fg(),
                        project,
                    );
                } else {
                    widgets::projected_rounded_rect(
                        &grid_painter,
                        circle_rect,
                        radius,
                        Color32::from_black_alpha(102),
                        project,
                    );
                    widgets::projected_rounded_rect_stroke(
                        &grid_painter,
                        circle_rect,
                        radius,
                        Color32::from_white_alpha(204),
                        2.0,
                        project,
                    );
                }
            }

            if selected {
                widgets::projected_rounded_rect_stroke(
                    &grid_painter,
                    draw_rect.expand(1.0),
                    tokens::RADIUS_XL + 1.0,
                    theme.primary(),
                    2.0,
                    project,
                );
            }

            if !overlay_open
                && !batch_bar_guard
                && !pagination_guard
                && (response.clicked() || (hovered && click))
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

        // floating compact pagination (bottom-right); hidden while the batch bar is shown
        if self.selection_mode {
            self.draw_drag_overlay(ctx, ui, main_rect);
            self.draw_batch_bar(ctx, ui, area);
            self.draw_prompt_tools_popup(ctx, ui, prompt_tools_rect, &theme);
            return;
        }
        let total_pages = self.page_result.total_pages.max(1);
        let pagination_rect = Rect::from_min_size(
            egui::pos2(
                grid_rect.right() - pad - 480.0,
                grid_rect.bottom() - 24.0 - 40.0,
            ),
            Vec2::new(480.0, 40.0),
        );
        widgets::soft_shadow(&grid_painter, pagination_rect, 20.0, 0.35);
        let pagination_fill = if self.wallpaper.blur {
            theme.popover()
        } else {
            theme.popover_surface()
        };
        widgets::fill_glass_rounded(&grid_painter, pagination_rect, 20.0, pagination_fill);
        widgets::stroke_rounded(&grid_painter, pagination_rect, 20.0, theme.border(), 1.0);
        let page_size = self.page_size();
        let start_index = if total == 0 {
            0
        } else {
            (self.page.saturating_sub(1)) * page_size + 1
        };
        let end_index = (self.page * page_size).min(total as u32);
        grid_painter.text(
            egui::pos2(pagination_rect.left() + 14.0, pagination_rect.center().y),
            Align2::LEFT_CENTER,
            format!("{start_index}-{end_index} / {total}"),
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let can_prev = self.page > 1;
        let can_next = self.page < self.page_result.total_pages;
        let button_y = pagination_rect.center().y - 14.0;
        let first_rect = Rect::from_min_size(
            egui::pos2(pagination_rect.left() + 112.0, button_y),
            Vec2::splat(28.0),
        );
        let prev_rect = Rect::from_min_size(
            egui::pos2(first_rect.right() + 4.0, button_y),
            Vec2::splat(28.0),
        );
        let page_input_rect = Rect::from_min_size(
            egui::pos2(prev_rect.right() + 6.0, button_y),
            Vec2::new(44.0, 28.0),
        );
        let next_rect = Rect::from_min_size(
            egui::pos2(page_input_rect.right() + 38.0, button_y),
            Vec2::splat(28.0),
        );
        let last_rect = Rect::from_min_size(
            egui::pos2(next_rect.right() + 4.0, button_y),
            Vec2::splat(28.0),
        );
        let sep_x = last_rect.right() + 10.0;
        let page_size_rect = Rect::from_min_size(
            egui::pos2(sep_x + 8.0, pagination_rect.center().y - 15.0),
            Vec2::new(96.0, 30.0),
        );
        let first_response =
            ui.interact(first_rect, Id::unique("gallery-page-first"), Sense::click());
        let prev_response = ui.interact(prev_rect, Id::unique("gallery-page-prev"), Sense::click());
        let next_response = ui.interact(next_rect, Id::unique("gallery-page-next"), Sense::click());
        let last_response = ui.interact(last_rect, Id::unique("gallery-page-last"), Sense::click());
        for (response, enabled) in [
            (&first_response, can_prev),
            (&prev_response, can_prev),
            (&next_response, can_next),
            (&last_response, can_next),
        ] {
            if enabled && response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
        for (rect, icon, enabled) in [
            (first_rect, "ChevronsLeft", can_prev),
            (prev_rect, "ChevronLeft", can_prev),
            (next_rect, "ChevronRight", can_next),
            (last_rect, "ChevronsRight", can_next),
        ] {
            self.paint_icon(
                ctx,
                &grid_painter,
                icon,
                Rect::from_center_size(rect.center(), Vec2::splat(14.0)),
                if enabled {
                    theme.fg()
                } else {
                    theme.muted_fg().gamma_multiply(0.45)
                },
            );
        }
        if self.gallery_page_input_page != self.page {
            self.gallery_page_input = self.page.to_string();
            self.gallery_page_input_page = self.page;
        }
        let page_input_id = Id::unique("gallery-page-input");
        let page_frame = egui::Frame::NONE
            .fill(theme.background())
            .stroke(Stroke::new(1.0, theme.tokens.input.to_color32()))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::symmetric(4, 3));
        let page_response = widgets::put_fitted(
            ui,
            page_input_rect,
            egui::TextEdit::singleline(&mut self.gallery_page_input)
                .id(page_input_id)
                .frame(page_frame)
                .desired_width(44.0)
                .align(Align2::CENTER_CENTER)
                .font(fonts::mono(11.5))
                .text_color(theme.fg()),
        );
        let enter_pressed =
            page_response.has_focus() && ctx.input(|input| input.key_pressed(egui::Key::Enter));
        if page_response.lost_focus() || enter_pressed {
            if let Ok(parsed) = self.gallery_page_input.trim().parse::<u32>() {
                let next_page = parsed.clamp(1, total_pages);
                if next_page != self.page {
                    self.page = next_page;
                    self.gallery_scroll = 0.0;
                    self.refresh_page(ctx);
                }
            }
            self.gallery_page_input = self.page.to_string();
            self.gallery_page_input_page = self.page;
            if enter_pressed {
                ui.memory_mut(|memory| memory.surrender_focus(page_input_id));
            }
        }
        grid_painter.text(
            egui::pos2(page_input_rect.right() + 8.0, pagination_rect.center().y),
            Align2::LEFT_CENTER,
            "/",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        grid_painter.text(
            egui::pos2(page_input_rect.right() + 18.0, pagination_rect.center().y),
            Align2::LEFT_CENTER,
            total_pages.to_string(),
            fonts::mono(11.5),
            theme.muted_fg(),
        );
        grid_painter.line_segment(
            [
                egui::pos2(sep_x, pagination_rect.top() + 9.0),
                egui::pos2(sep_x, pagination_rect.bottom() - 9.0),
            ],
            Stroke::new(1.0, theme.border()),
        );
        let page_size_label = format!("每页 {page_size}");
        let page_size_options = vec![
            "每页 25".to_owned(),
            "每页 50".to_owned(),
            "每页 100".to_owned(),
            "每页 200".to_owned(),
        ];
        if let Some(value) = self.searchable_select(
            ctx,
            ui,
            page_size_rect,
            "gallery-page-size",
            &page_size_label,
            "",
            &page_size_options,
            false,
            "",
        ) {
            if let Ok(next_size) = value.split_whitespace().next().unwrap_or("").parse::<u32>() {
                let next_size = comfy_core::ui_state::normalize_items_per_page(next_size);
                if next_size != self.gallery_page_size {
                    self.gallery_page_size = next_size;
                    let _ = comfy_core::ui_state::save_items_per_page(&self.data_dir, next_size);
                    self.page = 1;
                    self.gallery_scroll = 0.0;
                    self.refresh_page(ctx);
                }
            }
        }
        if !overlay_open && first_response.clicked() && can_prev && !prompt_popup_click_guard {
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        if !overlay_open && prev_response.clicked() && can_prev && !prompt_popup_click_guard {
            self.page -= 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        if !overlay_open && next_response.clicked() && can_next && !prompt_popup_click_guard {
            self.page += 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        if !overlay_open && last_response.clicked() && can_next && !prompt_popup_click_guard {
            self.page = total_pages;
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
            .order(egui::Order::Middle)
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

fn draw_chip(
    ctx: &Context,
    ui: &mut Ui,
    painter: &egui::Painter,
    rect: Rect,
    label: &str,
    active: bool,
    theme: &Theme,
) -> bool {
    let response = ui.interact(rect, Id::unique(("gallery-chip", label)), Sense::click());
    if response.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if active {
        widgets::fill_rounded(painter, rect, 17.0, theme.primary());
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            fonts::regular(11.5),
            theme.primary_fg(),
        );
    } else {
        widgets::fill_rounded(painter, rect, 17.0, theme.secondary());
        widgets::stroke_rounded(
            painter,
            rect,
            17.0,
            if response.hovered() {
                theme.control_border()
            } else {
                theme.tokens.border.to_color32()
            },
            1.0,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            fonts::regular(11.5),
            theme.muted_fg(),
        );
    }
    response.clicked()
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

/// Aligns `galley` so its `align` point lands at `anchor_pos` and rotates around that point.
fn projected_text_shape(
    anchor_pos: egui::Pos2,
    galley: std::sync::Arc<egui::Galley>,
    color: Color32,
    angle: f32,
    align: Align2,
) -> egui::epaint::TextShape {
    let pos = anchor_pos - align.pos_in_rect(&galley.rect).to_vec2();
    egui::epaint::TextShape::new(pos, galley, color).with_angle_and_anchor(angle, align)
}

fn projected_angle(project: impl Fn(egui::Pos2) -> egui::Pos2, center: egui::Pos2) -> f32 {
    let p0 = project(center);
    let p1 = project(center + egui::vec2(1.0, 0.0));
    (p1.y - p0.y).atan2(p1.x - p0.x)
}

fn projected_scale(project: impl Fn(egui::Pos2) -> egui::Pos2, center: egui::Pos2) -> f32 {
    let p0 = project(center);
    let px = project(center + egui::vec2(1.0, 0.0));
    let py = project(center + egui::vec2(0.0, 1.0));
    let sx = (px - p0).length();
    let sy = (py - p0).length();
    ((sx + sy) * 0.5).clamp(0.5, 1.5)
}

fn projected_bounds(project: impl Fn(egui::Pos2) -> egui::Pos2, rect: Rect) -> Rect {
    let points = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ]
    .map(project);
    let min_x = points.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
    let min_y = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let max_x = points.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
    let max_y = points.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
    Rect::from_min_max(egui::pos2(min_x, min_y), egui::pos2(max_x, max_y))
}
