use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::statistics::StatisticsSummary;
use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::proto_common::cover_uv;
use crate::{GateScreen, PrototypeApp};

fn paint_card(painter: &egui::Painter, rect: Rect, fill: Color32, border: Color32, radius: f32) {
    widgets::fill_rounded(painter, rect, radius, fill);
    widgets::stroke_rounded(painter, rect, radius, border, 1.0);
}

impl PrototypeApp {
    fn stats_segmented(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        options: &[(&str, &str)],
        current: &str,
        id: &str,
    ) -> Option<String> {
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        widgets::fill_rounded(&painter, rect, 16.0, theme.secondary());
        widgets::stroke_rounded(&painter, rect, 16.0, theme.tokens.input.to_color32(), 1.0);
        let pad = 4.0;
        let item_w = (rect.width() - pad * 2.0) / options.len() as f32;
        let mut picked = None;
        for (index, (value, label)) in options.iter().enumerate() {
            let item_rect = Rect::from_min_size(
                egui::pos2(rect.left() + pad + index as f32 * item_w, rect.top() + pad),
                Vec2::new(item_w, rect.height() - pad * 2.0),
            );
            let response = ui.interact(
                item_rect,
                Id::unique(("stats-seg", id, *value)),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let active = *value == current;
            if active {
                widgets::fill_rounded(&painter, item_rect, 12.0, theme.primary());
            } else if response.hovered() {
                widgets::fill_rounded(&painter, item_rect, 12.0, theme.accent());
            }
            painter.text(
                item_rect.center(),
                Align2::CENTER_CENTER,
                *label,
                if active {
                    fonts::bold(12.0)
                } else {
                    fonts::regular(12.0)
                },
                if active {
                    theme.primary_fg()
                } else {
                    theme.muted_fg()
                },
            );
            if response.clicked() {
                picked = Some((*value).to_owned());
            }
        }
        picked
    }

    #[allow(clippy::too_many_arguments)]
    fn stats_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        icon: &str,
        primary: bool,
        id: &str,
    ) -> bool {
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        let response = ui.interact(rect, Id::unique(("stats-btn", id)), Sense::click());
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let (fill, fg, border) = if primary {
            (
                if response.hovered() {
                    theme.primary().gamma_multiply(0.92)
                } else {
                    theme.primary()
                },
                theme.primary_fg(),
                None,
            )
        } else {
            (
                if response.hovered() {
                    theme.accent()
                } else {
                    theme.secondary()
                },
                theme.fg(),
                Some(theme.tokens.input.to_color32()),
            )
        };
        widgets::fill_rounded(&painter, rect, 16.0, fill);
        if let Some(border) = border {
            widgets::stroke_rounded(&painter, rect, 16.0, border, 1.0);
        }
        let text_galley = widgets::single_line(&painter, label, fonts::bold(12.0), fg, 200.0);
        let icon_size = 14.0;
        let gap = 6.0;
        let total = icon_size + gap + text_galley.size().x;
        let start_x = rect.center().x - total / 2.0;
        self.paint_icon(
            ctx,
            &painter,
            icon,
            Rect::from_center_size(
                egui::pos2(start_x + icon_size / 2.0, rect.center().y),
                Vec2::splat(icon_size),
            ),
            fg,
        );
        painter.galley(
            egui::pos2(
                start_x + icon_size + gap,
                rect.center().y - text_galley.size().y / 2.0,
            ),
            text_galley,
            fg,
        );
        response.clicked()
    }

    #[allow(clippy::too_many_arguments)]
    fn stat_card(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        title: &str,
        value: &str,
        caption: &str,
        icon: &str,
        big: bool,
    ) {
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        paint_card(
            &painter,
            rect,
            theme.card(),
            theme.border().gamma_multiply(0.8),
            tokens::RADIUS_XL,
        );
        painter.text(
            egui::pos2(
                rect.left() + 16.0,
                rect.top() + if big { 22.0 } else { 17.0 },
            ),
            Align2::LEFT_CENTER,
            title,
            fonts::regular(if big { 12.0 } else { 11.5 }),
            theme.muted_fg(),
        );
        painter.text(
            egui::pos2(
                rect.left() + 16.0,
                rect.top() + if big { 49.0 } else { 38.0 },
            ),
            Align2::LEFT_CENTER,
            value,
            fonts::bold(if big { 23.0 } else { 17.0 }),
            theme.fg(),
        );
        let cap_galley = widgets::single_line(
            &painter,
            caption,
            fonts::regular(10.0),
            theme.muted_fg(),
            rect.width() - 30.0,
        );
        painter.galley(
            egui::pos2(
                rect.left() + 16.0,
                rect.bottom() - if big { 22.0 } else { 15.0 },
            ),
            cap_galley,
            theme.muted_fg(),
        );
        self.paint_icon(
            ctx,
            &painter,
            icon,
            Rect::from_center_size(
                egui::pos2(rect.right() - 26.0, rect.top() + 26.0),
                Vec2::splat(18.0),
            ),
            theme.muted_fg(),
        );
    }

    pub fn draw_statistics(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let theme = self.theme.clone();
        let bg = ui.painter().with_clip_rect(area);
        if !theme.has_wallpaper {
            bg.rect_filled(area, 0.0, theme.background());
        }

        let sidebar_rect =
            Rect::from_min_size(area.min, Vec2::new(self.sidebar_width(), area.height()));
        let main_rect = Rect::from_min_max(egui::pos2(sidebar_rect.right(), area.top()), area.max);
        self.draw_sidebar(ctx, ui, sidebar_rect, "数据视界");

        if self.stats_dirty || self.stats.is_none() {
            let summary = comfy_core::statistics::compute_statistics(
                &self.all_items,
                &self.tags,
                &self.image_tags,
                &self.stats_period,
            );
            self.stats = Some(summary);
            self.stats_dirty = false;
        }
        let stats: StatisticsSummary = self.stats.clone().unwrap_or_default();

        let painter = ui.painter().with_clip_rect(main_rect);
        let pad = 24.0;
        let left = main_rect.left() + pad;
        let right = main_rect.right() - pad;
        let content_w = right - left;
        let top = main_rect.top() + 18.0;

        // header badge + title + description
        let badge_rect = Rect::from_min_size(egui::pos2(left, top), Vec2::new(96.0, 26.0));
        widgets::fill_rounded(&painter, badge_rect, 13.0, theme.secondary());
        widgets::stroke_rounded(
            &painter,
            badge_rect,
            13.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        self.paint_icon(
            ctx,
            &painter,
            "History",
            Rect::from_center_size(
                egui::pos2(badge_rect.left() + 18.0, badge_rect.center().y),
                Vec2::splat(13.0),
            ),
            theme.muted_fg(),
        );
        painter.text(
            egui::pos2(badge_rect.left() + 31.0, badge_rect.center().y),
            Align2::LEFT_CENTER,
            "数据视界",
            fonts::bold(11.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left, top + 48.0),
            Align2::LEFT_CENTER,
            "生成历史时间线",
            fonts::bold(22.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left, top + 74.0),
            Align2::LEFT_CENTER,
            "用更清晰的时间结构回看作品，观察创作频率、活跃时段和阶段变化。",
            fonts::regular(12.0),
            theme.muted_fg(),
        );

        // header controls: granularity + refresh
        let refresh_rect = Rect::from_min_size(
            egui::pos2(right - 116.0, top + 12.0),
            Vec2::new(116.0, 34.0),
        );
        let seg_rect = Rect::from_min_size(
            egui::pos2(refresh_rect.left() - 12.0 - 204.0, top + 12.0),
            Vec2::new(204.0, 34.0),
        );
        if self.stats_button(
            ctx,
            ui,
            refresh_rect,
            "刷新数据",
            "RefreshCw",
            false,
            "refresh",
        ) {
            self.stats_dirty = true;
            self.set_status("数据视界已刷新");
            ctx.request_repaint();
        }
        let current_period = self.stats_period.clone();
        if let Some(value) = self.stats_segmented(
            ctx,
            ui,
            seg_rect,
            &[("year", "按年"), ("month", "按月"), ("day", "按日")],
            &current_period,
            "granularity",
        ) {
            self.stats_period = value;
            self.stats_dirty = true;
            ctx.request_repaint();
        }

        // stat cards row
        let cards_top = top + 102.0;
        let gap = 12.0;
        let card_w = (content_w - gap * 3.0) / 4.0;
        let card_h = 104.0;
        let cards = [
            (
                "今日新增",
                format!("{}", stats.today_count),
                "今天进入图库的作品数量",
                "Sparkles",
            ),
            (
                "作品总量",
                format!("{}", stats.total_count),
                "当前已收录的全部图片",
                "ImageIcon",
            ),
            (
                "活跃天数",
                format!("{}", stats.active_days),
                "至少有作品产出的日期数",
                "CalendarDays",
            ),
            (
                "存储占用",
                format_size_with_units(stats.total_size),
                "作品文件占用空间",
                "HardDrive",
            ),
        ];
        for (index, (title, value, caption, icon)) in cards.iter().enumerate() {
            let rect = Rect::from_min_size(
                egui::pos2(left + index as f32 * (card_w + gap), cards_top),
                Vec2::new(card_w, card_h),
            );
            self.stat_card(ctx, ui, rect, title, value, caption, icon, true);
        }

        // latest creation + insights
        let row2_top = cards_top + card_h + 16.0;
        let row2_h = 154.0;
        let latest_w = (content_w * 0.44).floor();
        let latest_rect =
            Rect::from_min_size(egui::pos2(left, row2_top), Vec2::new(latest_w, row2_h));
        paint_card(
            &painter,
            latest_rect,
            theme.card(),
            theme.border().gamma_multiply(0.8),
            tokens::RADIUS_XL,
        );
        let latest = self
            .all_items
            .iter()
            .max_by(|a, b| {
                a.mod_time
                    .cmp(&b.mod_time)
                    .then(a.rel_path.cmp(&b.rel_path))
            })
            .cloned();
        if let Some(item) = &latest {
            self.request_thumb(ctx, &item.rel_path);
            let thumb_rect = Rect::from_min_size(
                egui::pos2(latest_rect.left() + 14.0, latest_rect.top() + 14.0),
                Vec2::new(180.0, row2_h - 28.0),
            );
            widgets::fill_rounded(&painter, thumb_rect, tokens::RADIUS_LG, theme.muted());
            if let Some(handle) = self.thumbs.get(&item.rel_path) {
                let id = handle.id();
                let size = handle.resolution_vec2();
                let uv = cover_uv(size, thumb_rect.size());
                ui.scope_builder(egui::UiBuilder::new().max_rect(thumb_rect), |image_ui| {
                    image_ui.set_clip_rect(thumb_rect);
                    egui::Image::new((id, size))
                        .uv(uv)
                        .corner_radius(tokens::RADIUS_LG as u8)
                        .fit_to_exact_size(thumb_rect.size())
                        .paint_at(image_ui, thumb_rect);
                });
            }
            let text_left = thumb_rect.right() + 16.0;
            let text_w = latest_rect.right() - 16.0 - text_left;
            painter.text(
                egui::pos2(text_left, latest_rect.top() + 30.0),
                Align2::LEFT_CENTER,
                "最近作品",
                fonts::regular(12.0),
                theme.muted_fg(),
            );
            let name_galley =
                widgets::single_line(&painter, &item.name, fonts::bold(15.0), theme.fg(), text_w);
            painter.galley(
                egui::pos2(text_left, latest_rect.top() + 44.0),
                name_galley,
                theme.fg(),
            );
            painter.text(
                egui::pos2(text_left, latest_rect.top() + 74.0),
                Align2::LEFT_CENTER,
                crate::mod_time_display(&item.mod_time),
                fonts::regular(11.5),
                theme.muted_fg(),
            );
            let preview_rect = Rect::from_min_size(
                egui::pos2(text_left, latest_rect.bottom() - 44.0),
                Vec2::new(88.0, 30.0),
            );
            if self.stats_button(ctx, ui, preview_rect, "预览", "Eye", true, "latest-preview") {
                self.open_lightbox(ctx, &item.rel_path);
                return;
            }
            let all_rect = Rect::from_min_size(
                egui::pos2(preview_rect.right() + 8.0, latest_rect.bottom() - 44.0),
                Vec2::new(112.0, 30.0),
            );
            if self.stats_button(
                ctx,
                ui,
                all_rect,
                "在图库查看",
                "LayoutGrid",
                false,
                "latest-gallery",
            ) {
                self.gate = GateScreen::Gallery;
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
                return;
            }
        } else {
            painter.text(
                latest_rect.center(),
                Align2::CENTER_CENTER,
                "还没有可展示的最新作品",
                fonts::regular(12.0),
                theme.muted_fg(),
            );
        }

        // insight cards 2x2
        let insights_left = latest_rect.right() + 16.0;
        let insights_w = right - insights_left;
        let insight_gap = 12.0;
        let insight_w = (insights_w - insight_gap) / 2.0;
        let insight_h = (row2_h - insight_gap) / 2.0;
        let avg = if stats.active_days > 0 {
            stats.total_count as f64 / stats.active_days as f64
        } else {
            0.0
        };
        let range_value = if stats.last_date.is_empty() {
            "暂无".to_owned()
        } else {
            stats.last_date.clone()
        };
        let range_caption = if stats.first_date.is_empty() {
            "等待更多作品".to_owned()
        } else {
            format!(
                "{} 至 {} · {} 个活跃日",
                stats.first_date, stats.last_date, stats.active_days
            )
        };
        let insights = [
            (
                "最长连更",
                format!("{} 天", stats.longest_streak),
                "历史上最长连续创作天数".to_owned(),
                "Flame",
            ),
            (
                "当前节奏",
                format!("{} 天", stats.current_streak),
                "最近一段连续活跃时长".to_owned(),
                "TrendingUp",
            ),
            (
                "活跃日均产出",
                format!("{avg:.1} 张"),
                "只统计有作品产出的日期".to_owned(),
                "Zap",
            ),
            ("统计范围", range_value, range_caption, "Clock3"),
        ];
        for (index, (title, value, caption, icon)) in insights.iter().enumerate() {
            let col = index % 2;
            let row = index / 2;
            let rect = Rect::from_min_size(
                egui::pos2(
                    insights_left + col as f32 * (insight_w + insight_gap),
                    row2_top + row as f32 * (insight_h + insight_gap),
                ),
                Vec2::new(insight_w, insight_h),
            );
            self.stat_card(ctx, ui, rect, title, value, caption, icon, false);
        }

        // bottom row: trend chart + tag distribution
        let row3_top = row2_top + row2_h + 16.0;
        let row3_bottom = main_rect.bottom() - 20.0;
        let row3_h = (row3_bottom - row3_top).max(200.0);
        let chart_w = (content_w * 0.66).floor();
        let chart_rect =
            Rect::from_min_size(egui::pos2(left, row3_top), Vec2::new(chart_w, row3_h));
        paint_card(
            &painter,
            chart_rect,
            theme.card(),
            theme.border().gamma_multiply(0.8),
            tokens::RADIUS_XL,
        );
        self.paint_icon(
            ctx,
            &painter,
            "BarChart3",
            Rect::from_center_size(
                egui::pos2(chart_rect.left() + 26.0, chart_rect.top() + 28.0),
                Vec2::splat(16.0),
            ),
            theme.muted_fg(),
        );
        painter.text(
            egui::pos2(chart_rect.left() + 40.0, chart_rect.top() + 28.0),
            Align2::LEFT_CENTER,
            "产出趋势",
            fonts::bold(15.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(chart_rect.left() + 18.0, chart_rect.top() + 52.0),
            Align2::LEFT_CENTER,
            "按年、按月或按日查看作品数量变化。",
            fonts::regular(11.5),
            theme.muted_fg(),
        );

        let trend_points: Vec<(String, usize)> =
            stats.by_date.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let chart_left = chart_rect.left() + 52.0;
        let chart_right = chart_rect.right() - 22.0;
        let chart_top = chart_rect.top() + 78.0;
        let chart_bottom = chart_rect.bottom() - 36.0;
        let chart_h = (chart_bottom - chart_top).max(40.0);
        let chart_w_inner = (chart_right - chart_left).max(60.0);
        if trend_points.is_empty() {
            painter.text(
                egui::pos2(chart_rect.center().x, (chart_top + chart_bottom) / 2.0),
                Align2::CENTER_CENTER,
                "当前没有足够的数据来绘制图表。",
                fonts::regular(12.0),
                theme.muted_fg(),
            );
        } else {
            let max_count = trend_points
                .iter()
                .map(|(_, count)| *count)
                .max()
                .unwrap_or(1);
            let y_max = nice_y_max(max_count);
            for step in 0..=4 {
                let value = y_max * step / 4;
                let y = chart_bottom - (value as f32 / y_max as f32) * chart_h;
                painter.line_segment(
                    [egui::pos2(chart_left, y), egui::pos2(chart_right, y)],
                    Stroke::new(1.0, theme.border().gamma_multiply(0.55)),
                );
                painter.text(
                    egui::pos2(chart_left - 10.0, y),
                    Align2::RIGHT_CENTER,
                    format!("{value}"),
                    fonts::regular(10.0),
                    theme.muted_fg(),
                );
            }
            let n = trend_points.len();
            let x_at = |index: usize| -> f32 {
                if n <= 1 {
                    (chart_left + chart_right) / 2.0
                } else {
                    chart_left + index as f32 * chart_w_inner / (n - 1) as f32
                }
            };
            let y_at =
                |count: usize| -> f32 { chart_bottom - (count as f32 / y_max as f32) * chart_h };
            let mut line_points: Vec<egui::Pos2> = Vec::with_capacity(n);
            for (index, (_, count)) in trend_points.iter().enumerate() {
                let x = x_at(index);
                let y = y_at(*count);
                line_points.push(egui::pos2(x, y));
                let bar_w = (chart_w_inner / n as f32 * 0.45).clamp(2.0, 18.0);
                let bar_rect = Rect::from_min_max(
                    egui::pos2(x - bar_w / 2.0, y),
                    egui::pos2(x + bar_w / 2.0, chart_bottom),
                );
                painter.rect_filled(bar_rect, 2.0, theme.accent().gamma_multiply(0.32));
            }
            for pair in line_points.windows(2) {
                painter.line_segment(
                    [pair[0], pair[1]],
                    Stroke::new(2.2, theme.fg().gamma_multiply(0.85)),
                );
            }
            for point in &line_points {
                painter.circle_filled(*point, 3.2, theme.card());
                painter.circle_stroke(*point, 3.2, Stroke::new(1.8, theme.fg()));
            }
            let label_step = ((n as f32) / 7.0).ceil().max(1.0) as usize;
            for (index, (key, _)) in trend_points.iter().enumerate() {
                if index % label_step != 0 && index != n - 1 {
                    continue;
                }
                painter.text(
                    egui::pos2(x_at(index), chart_bottom + 16.0),
                    Align2::CENTER_CENTER,
                    key,
                    fonts::regular(9.5),
                    theme.muted_fg(),
                );
            }
        }

        let tags_left = chart_rect.right() + 16.0;
        let tags_rect = Rect::from_min_size(
            egui::pos2(tags_left, row3_top),
            Vec2::new(right - tags_left, row3_h),
        );
        paint_card(
            &painter,
            tags_rect,
            theme.card(),
            theme.border().gamma_multiply(0.8),
            tokens::RADIUS_XL,
        );
        self.paint_icon(
            ctx,
            &painter,
            "History",
            Rect::from_center_size(
                egui::pos2(tags_rect.left() + 26.0, tags_rect.top() + 28.0),
                Vec2::splat(16.0),
            ),
            theme.muted_fg(),
        );
        painter.text(
            egui::pos2(tags_rect.left() + 40.0, tags_rect.top() + 28.0),
            Align2::LEFT_CENTER,
            "标签分布",
            fonts::bold(15.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(tags_rect.left() + 18.0, tags_rect.top() + 52.0),
            Align2::LEFT_CENTER,
            "按图片已打标签统计作品数量。",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let mut tag_counts: Vec<(&String, &usize)> = stats.by_tag.iter().collect();
        tag_counts.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        if tag_counts.is_empty() {
            painter.text(
                egui::pos2(
                    tags_rect.center().x,
                    (tags_rect.top() + 70.0 + tags_rect.bottom()) / 2.0,
                ),
                Align2::CENTER_CENTER,
                "还没有标签统计数据",
                fonts::regular(12.0),
                theme.muted_fg(),
            );
        } else {
            let max_tag = *tag_counts
                .first()
                .map(|(_, count)| *count)
                .unwrap_or(&1)
                .max(&1);
            let list_top = tags_rect.top() + 76.0;
            let row_h = 36.0;
            let max_rows = ((tags_rect.bottom() - 14.0 - list_top) / row_h)
                .floor()
                .max(1.0) as usize;
            let inner_left = tags_rect.left() + 16.0;
            let inner_right = tags_rect.right() - 16.0;
            for (index, (name, count)) in tag_counts.iter().take(max_rows).enumerate() {
                let row_top = list_top + index as f32 * row_h;
                let galley = widgets::single_line(
                    &painter,
                    name,
                    fonts::regular(11.5),
                    theme.fg(),
                    inner_right - inner_left - 40.0,
                );
                painter.galley(egui::pos2(inner_left, row_top), galley, theme.fg());
                painter.text(
                    egui::pos2(inner_right, row_top + 7.0),
                    Align2::RIGHT_CENTER,
                    format!("{count}"),
                    fonts::bold(11.0),
                    theme.muted_fg(),
                );
                let bar_rect = Rect::from_min_size(
                    egui::pos2(inner_left, row_top + 19.0),
                    Vec2::new(inner_right - inner_left, 5.0),
                );
                widgets::fill_rounded(&painter, bar_rect, 3.0, theme.muted());
                let ratio = (**count as f32 / max_tag as f32).clamp(0.0, 1.0);
                let fill_rect = Rect::from_min_size(
                    bar_rect.min,
                    Vec2::new((bar_rect.width() * ratio).max(4.0), bar_rect.height()),
                );
                widgets::fill_rounded(&painter, fill_rect, 3.0, theme.fg().gamma_multiply(0.75));
            }
        }
    }
}

fn nice_y_max(max_count: usize) -> usize {
    if max_count <= 4 {
        return 4;
    }
    let magnitude = 10f64.powf((max_count as f64).log10().floor());
    for step in [1.0, 2.0, 5.0, 10.0] {
        let candidate = (step * magnitude).round() as usize;
        if candidate >= max_count {
            return candidate.max(4);
        }
    }
    max_count
}

fn format_size_with_units(bytes: i64) -> String {
    if bytes <= 0 {
        return "0 B".to_owned();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut index = 0usize;
    while size >= 1024.0 && index + 1 < units.len() {
        size /= 1024.0;
        index += 1;
    }
    if index == 0 {
        format!("{} {}", bytes, units[0])
    } else {
        format!("{:.2} {}", size, units[index])
    }
}
