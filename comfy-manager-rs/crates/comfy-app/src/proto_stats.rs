use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate};
use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::gallery::GalleryImage;
use comfy_core::statistics::StatisticsSummary;
use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::proto_common::cover_uv;
use crate::{GateScreen, PrototypeApp};

fn paint_card(painter: &egui::Painter, rect: Rect, fill: Color32, border: Color32, radius: f32) {
    widgets::fill_glass_rounded(painter, rect, radius, fill);
    widgets::stroke_rounded(painter, rect, radius, border, 1.0);
}

enum StatsAction {
    OpenLightbox(Vec<GalleryImage>, usize),
    Locate(String),
    Delete(String),
}

#[derive(Clone)]
struct StatsTimelineImage {
    rel_path: String,
    name: String,
    mod_time: String,
    size: i64,
}

#[derive(Clone)]
pub(crate) struct StatsTimelineEntry {
    key: String,
    label: String,
    short_label: String,
    caption: String,
    count: usize,
    active_days: usize,
    total_size: i64,
    earliest: String,
    latest: String,
    images: Vec<StatsTimelineImage>,
}

#[derive(Clone, Default)]
pub(crate) struct StatsViewCache {
    ready: bool,
    day_key: String,
    timeline_mode: String,
    max_activity: usize,
    heatmap_weeks: Arc<Vec<HeatmapWeek>>,
    timeline: Arc<Vec<StatsTimelineEntry>>,
}

fn stats_parse_time(value: &str) -> Option<DateTime<Local>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|parsed| parsed.with_timezone(&Local))
}

fn stats_day_label(key: &str) -> String {
    NaiveDate::parse_from_str(key, "%Y-%m-%d")
        .map(|date| format!("{}年{}月{}日", date.year(), date.month(), date.day()))
        .unwrap_or_else(|_| key.to_owned())
}

fn stats_short_day_label(key: &str) -> String {
    NaiveDate::parse_from_str(key, "%Y-%m-%d")
        .map(|date| format!("{:02}-{:02}", date.month(), date.day()))
        .unwrap_or_else(|_| key.to_owned())
}

fn stats_month_label(key: &str) -> String {
    NaiveDate::parse_from_str(&format!("{key}-01"), "%Y-%m-%d")
        .map(|date| format!("{}年{}月", date.year(), date.month()))
        .unwrap_or_else(|_| key.to_owned())
}

type HeatmapDay = (String, usize, bool);
type HeatmapWeek = (String, Vec<HeatmapDay>);

fn build_heatmap_weeks(activity: &BTreeMap<String, usize>) -> Vec<HeatmapWeek> {
    let today = Local::now().date_naive();
    let weekday = today.weekday().num_days_from_monday() as i64;
    let first_start = today - Duration::days(weekday + 23 * 7);
    let mut weeks = Vec::with_capacity(24);
    let mut previous_month = 0u32;
    for week in 0..24 {
        let week_start = first_start + Duration::days(week * 7);
        let month_label = if week_start.month() != previous_month {
            previous_month = week_start.month();
            format!("{}月", week_start.month())
        } else {
            String::new()
        };
        let mut days = Vec::with_capacity(7);
        for day in 0..7 {
            let date = week_start + Duration::days(day);
            let key = date.format("%Y-%m-%d").to_string();
            let count = activity.get(&key).copied().unwrap_or(0);
            days.push((key, count, date > today));
        }
        weeks.push((month_label, days));
    }
    weeks
}

fn heatmap_colors(
    count: usize,
    future: bool,
    max_count: usize,
    theme: &comfy_ui::theme::Theme,
) -> (Color32, Color32) {
    if future {
        return (Color32::TRANSPARENT, theme.border().gamma_multiply(0.5));
    }
    if count == 0 {
        return (
            theme.muted().gamma_multiply(0.25),
            theme.border().gamma_multiply(0.6),
        );
    }
    let ratio = count as f32 / max_count.max(1) as f32;
    if ratio >= 0.85 {
        (theme.fg(), theme.fg().gamma_multiply(0.6))
    } else if ratio >= 0.55 {
        (
            theme.fg().gamma_multiply(0.7),
            theme.fg().gamma_multiply(0.4),
        )
    } else if ratio >= 0.25 {
        (
            theme.fg().gamma_multiply(0.45),
            theme.fg().gamma_multiply(0.25),
        )
    } else {
        (
            theme.fg().gamma_multiply(0.2),
            theme.fg().gamma_multiply(0.15),
        )
    }
}

fn build_stats_view(
    images: &[GalleryImage],
    mode: &str,
) -> (BTreeMap<String, usize>, Vec<StatsTimelineEntry>) {
    let mut activity: BTreeMap<String, usize> = BTreeMap::new();
    let mut groups: BTreeMap<String, Vec<(DateTime<Local>, StatsTimelineImage)>> = BTreeMap::new();
    for image in images {
        let Some(time) = stats_parse_time(&image.mod_time) else {
            continue;
        };
        let day_key = time.format("%Y-%m-%d").to_string();
        *activity.entry(day_key.clone()).or_insert(0) += 1;
        let key = if mode == "month" {
            time.format("%Y-%m").to_string()
        } else {
            day_key
        };
        groups.entry(key).or_default().push((
            time,
            StatsTimelineImage {
                rel_path: image.rel_path.clone(),
                name: image.name.clone(),
                mod_time: image.mod_time.clone(),
                size: image.size,
            },
        ));
    }
    let mut entries: Vec<StatsTimelineEntry> = groups
        .into_iter()
        .map(|(key, mut list)| {
            list.sort_by(|left, right| {
                right
                    .0
                    .cmp(&left.0)
                    .then(left.1.rel_path.cmp(&right.1.rel_path))
            });
            let latest = list
                .first()
                .map(|(time, _)| *time)
                .unwrap_or_else(Local::now);
            let earliest = list
                .last()
                .map(|(time, _)| *time)
                .unwrap_or_else(Local::now);
            let mut days: BTreeSet<String> = BTreeSet::new();
            let mut total_size = 0i64;
            let mut ordered = Vec::with_capacity(list.len());
            for (time, image) in list {
                days.insert(time.format("%Y-%m-%d").to_string());
                total_size += image.size.max(0);
                ordered.push(image);
            }
            let label = if mode == "month" {
                stats_month_label(&key)
            } else {
                stats_day_label(&key)
            };
            let short_label = if mode == "month" {
                key.clone()
            } else {
                stats_short_day_label(&key)
            };
            let caption = if mode == "month" {
                format!("{} 天有产出", days.len())
            } else {
                format!("{} - {}", earliest.format("%H:%M"), latest.format("%H:%M"))
            };
            StatsTimelineEntry {
                key,
                label,
                short_label,
                caption,
                count: ordered.len(),
                active_days: days.len(),
                total_size,
                earliest: earliest.format("%Y-%m-%d %H:%M").to_string(),
                latest: latest.format("%Y-%m-%d %H:%M").to_string(),
                images: ordered,
            }
        })
        .collect();
    entries.sort_by(|left, right| right.latest.cmp(&left.latest));
    (activity, entries)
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
        let painter = ui.painter().clone();
        self.stats_button_painter(ctx, ui, &painter, rect, label, icon, primary, id)
    }

    #[allow(clippy::too_many_arguments)]
    fn stats_button_painter(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        label: &str,
        icon: &str,
        primary: bool,
        id: &str,
    ) -> bool {
        let theme = self.theme.clone();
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
        widgets::fill_rounded(painter, rect, 16.0, fill);
        if let Some(border) = border {
            widgets::stroke_rounded(painter, rect, 16.0, border, 1.0);
        }
        let text_galley = widgets::single_line(painter, label, fonts::bold(12.0), fg, 200.0);
        let icon_size = 14.0;
        let gap = 6.0;
        let total = icon_size + gap + text_galley.size().x;
        let start_x = rect.center().x - total / 2.0;
        self.paint_icon(
            ctx,
            painter,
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
            self.stats_view_cache = StatsViewCache::default();
        }
        let today_key = Local::now().date_naive().format("%Y-%m-%d").to_string();
        if !self.stats_view_cache.ready
            || self.stats_view_cache.day_key != today_key
            || self.stats_view_cache.timeline_mode != self.stats_timeline_mode
        {
            let (activity, timeline) = build_stats_view(&self.all_items, &self.stats_timeline_mode);
            let max_activity = activity.values().copied().max().unwrap_or(0);
            let heatmap_weeks = build_heatmap_weeks(&activity);
            self.stats_view_cache = StatsViewCache {
                ready: true,
                day_key: today_key,
                timeline_mode: self.stats_timeline_mode.clone(),
                max_activity,
                heatmap_weeks: Arc::new(heatmap_weeks),
                timeline: Arc::new(timeline),
            };
        }
        let stats: StatisticsSummary = self.stats.clone().unwrap_or_default();

        if let Some(pointer) = ctx.pointer_hover_pos() {
            let over_card = (self.stats_timeline_scrollable
                && self.stats_timeline_body.contains(pointer))
                || (self.stats_detail_scrollable && self.stats_detail_body.contains(pointer));
            if main_rect.contains(pointer) && !over_card {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.stats_scroll =
                        (self.stats_scroll - delta).clamp(0.0, self.stats_max_scroll);
                }
            }
        }
        self.stats_scroll = self.stats_scroll.clamp(0.0, self.stats_max_scroll);
        let scroll = self.stats_scroll;
        self.stats_timeline_body = Rect::NOTHING;
        self.stats_detail_body = Rect::NOTHING;
        self.stats_timeline_scrollable = false;
        self.stats_detail_scrollable = false;

        let painter = ui.painter().with_clip_rect(main_rect);
        let page_w = (main_rect.width() - 48.0).clamp(360.0, 1460.0);
        let page_left = main_rect.left() + (main_rect.width() - page_w) / 2.0;
        let page_right = page_left + page_w;
        let mut y = main_rect.top() + 18.0 - scroll;
        let mut pending: Option<StatsAction> = None;

        // Header card
        let header_h = 250.0;
        let header_rect =
            Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(page_w, header_h));
        paint_card(
            &painter,
            header_rect,
            theme.card(),
            theme.border().gamma_multiply(0.8),
            tokens::RADIUS_XL,
        );
        let badge_rect = Rect::from_min_size(
            egui::pos2(page_left + 24.0, y + 24.0),
            Vec2::new(96.0, 26.0),
        );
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
            egui::pos2(page_left + 24.0, y + 70.0),
            Align2::LEFT_CENTER,
            "生成历史时间线",
            fonts::bold(22.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(page_left + 24.0, y + 96.0),
            Align2::LEFT_CENTER,
            "用更清晰的时间结构回看作品，观察创作频率、活跃时段和阶段变化。",
            fonts::regular(12.0),
            theme.muted_fg(),
        );

        let refresh_rect = Rect::from_min_size(
            egui::pos2(page_right - 24.0 - 116.0, y + 24.0),
            Vec2::new(116.0, 36.0),
        );
        let seg_rect = Rect::from_min_size(
            egui::pos2(refresh_rect.left() - 12.0 - 204.0, y + 24.0),
            Vec2::new(204.0, 36.0),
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
        let timeline_mode = self.stats_timeline_mode.clone();
        if let Some(value) = self.stats_segmented(
            ctx,
            ui,
            seg_rect,
            &[("day", "按日"), ("month", "按月")],
            &timeline_mode,
            "timeline-mode",
        ) {
            self.stats_timeline_mode = value;
            self.stats_timeline_visible = 16;
            self.stats_timeline_images_visible = 8;
            self.stats_timeline_scroll = 0.0;
            self.stats_detail_scroll = 0.0;
            ctx.request_repaint();
        }

        let cards_top = y + 130.0;
        let gap = 12.0;
        let card_w = (page_w - 48.0 - gap * 3.0) / 4.0;
        let card_h = 100.0;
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
                egui::pos2(page_left + 24.0 + index as f32 * (card_w + gap), cards_top),
                Vec2::new(card_w, card_h),
            );
            self.stat_card(ctx, ui, rect, title, value, caption, icon, true);
        }
        y += header_h + 24.0;
        // Latest creation + insights
        let row2_h = 154.0;
        let latest_w = (page_w * 0.44).floor();
        let latest_rect =
            Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(latest_w, row2_h));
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
                pending = Some(StatsAction::OpenLightbox(vec![item.clone()], 0));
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

        let insights_left = latest_rect.right() + 16.0;
        let insights_w = page_right - insights_left;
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
                    y + row as f32 * (insight_h + insight_gap),
                ),
                Vec2::new(insight_w, insight_h),
            );
            self.stat_card(ctx, ui, rect, title, value, caption, icon, false);
        }
        y += row2_h + 24.0;

        // Trend card
        let trend_h = 430.0;
        let trend_rect = Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(page_w, trend_h));
        paint_card(
            &painter,
            trend_rect,
            theme.card(),
            theme.border().gamma_multiply(0.8),
            tokens::RADIUS_XL,
        );
        self.paint_icon(
            ctx,
            &painter,
            "BarChart3",
            Rect::from_center_size(
                egui::pos2(trend_rect.left() + 26.0, trend_rect.top() + 28.0),
                Vec2::splat(16.0),
            ),
            theme.muted_fg(),
        );
        painter.text(
            egui::pos2(trend_rect.left() + 40.0, trend_rect.top() + 28.0),
            Align2::LEFT_CENTER,
            "产出趋势",
            fonts::bold(15.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(trend_rect.left() + 24.0, trend_rect.top() + 54.0),
            Align2::LEFT_CENTER,
            "按年、按月或按日查看作品数量变化。",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let trend_seg_rect = Rect::from_min_size(
            egui::pos2(trend_rect.right() - 24.0 - 204.0, trend_rect.top() + 22.0),
            Vec2::new(204.0, 36.0),
        );
        let current_period = self.stats_period.clone();
        if let Some(value) = self.stats_segmented(
            ctx,
            ui,
            trend_seg_rect,
            &[("year", "按年"), ("month", "按月"), ("day", "按日")],
            &current_period,
            "granularity",
        ) {
            self.stats_period = value;
            self.stats_dirty = true;
            ctx.request_repaint();
        }

        let trend_points: Vec<(String, usize)> =
            stats.by_date.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let chart_left = trend_rect.left() + 56.0;
        let chart_right = trend_rect.right() - 24.0;
        let chart_top = trend_rect.top() + 96.0;
        let chart_bottom = trend_rect.top() + 300.0;
        let chart_h = (chart_bottom - chart_top).max(40.0);
        let chart_w_inner = (chart_right - chart_left).max(60.0);
        let mut hovered_index: Option<usize> = None;
        if trend_points.is_empty() {
            painter.text(
                egui::pos2(trend_rect.center().x, (chart_top + chart_bottom) / 2.0),
                Align2::CENTER_CENTER,
                "当前没有足够的数据来绘制图表。",
                fonts::regular(12.0),
                theme.muted_fg(),
            );
        } else {
            let n = trend_points.len();
            if let Some(pointer) = ctx.pointer_hover_pos() {
                if pointer.x >= chart_left
                    && pointer.x <= chart_right
                    && pointer.y >= chart_top
                    && pointer.y <= chart_bottom
                {
                    let index = if n <= 1 {
                        0
                    } else {
                        (((pointer.x - chart_left) / chart_w_inner) * (n - 1) as f32).round()
                            as usize
                    };
                    hovered_index = Some(index.min(n - 1));
                }
            }
            let max_count = trend_points
                .iter()
                .map(|(_, count)| *count)
                .max()
                .unwrap_or(1);
            let y_max = nice_y_max(max_count);
            for step in 0..=4 {
                let value = y_max * step / 4;
                let gy = chart_bottom - (value as f32 / y_max as f32) * chart_h;
                painter.line_segment(
                    [egui::pos2(chart_left, gy), egui::pos2(chart_right, gy)],
                    Stroke::new(1.0, theme.border().gamma_multiply(0.55)),
                );
                painter.text(
                    egui::pos2(chart_left - 10.0, gy),
                    Align2::RIGHT_CENTER,
                    format!("{value}"),
                    fonts::regular(10.0),
                    theme.muted_fg(),
                );
            }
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
                let py = y_at(*count);
                line_points.push(egui::pos2(x, py));
                let bar_w = (chart_w_inner / n as f32 * 0.45).clamp(2.0, 18.0);
                let bar_rect = Rect::from_min_max(
                    egui::pos2(x - bar_w / 2.0, py),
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
            for (index, point) in line_points.iter().enumerate() {
                let active = hovered_index == Some(index);
                painter.circle_filled(*point, if active { 5.0 } else { 3.2 }, theme.card());
                painter.circle_stroke(
                    *point,
                    if active { 5.0 } else { 3.2 },
                    Stroke::new(1.8, theme.fg()),
                );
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
            if let Some(index) = hovered_index {
                let (key, count) = &trend_points[index];
                let px = x_at(index);
                let py = y_at(*count);
                painter.line_segment(
                    [egui::pos2(px, chart_top), egui::pos2(px, chart_bottom)],
                    Stroke::new(1.0, theme.border()),
                );
                let tip_w = 156.0;
                let tip_h = 62.0;
                let tip_x = (px + 12.0)
                    .min(trend_rect.right() - 24.0 - tip_w)
                    .max(trend_rect.left() + 24.0);
                let tip_y = (py - tip_h - 12.0).max(trend_rect.top() + 80.0);
                let tip_rect =
                    Rect::from_min_size(egui::pos2(tip_x, tip_y), Vec2::new(tip_w, tip_h));
                widgets::soft_shadow(&painter, tip_rect, 12.0, 0.35);
                widgets::fill_glass_rounded(&painter, tip_rect, tokens::RADIUS_LG, theme.popover());
                widgets::stroke_rounded(&painter, tip_rect, tokens::RADIUS_LG, theme.border(), 1.0);
                painter.text(
                    egui::pos2(tip_rect.left() + 12.0, tip_rect.top() + 18.0),
                    Align2::LEFT_CENTER,
                    key,
                    fonts::regular(10.5),
                    theme.muted_fg(),
                );
                painter.text(
                    egui::pos2(tip_rect.left() + 12.0, tip_rect.top() + 42.0),
                    Align2::LEFT_CENTER,
                    format!("{count} 张作品"),
                    fonts::bold(15.0),
                    theme.fg(),
                );
            }
        }
        let info_top = trend_rect.top() + 320.0;
        let info_h = 86.0;
        let info_gap = 12.0;
        let info_w = (page_w - 48.0 - info_gap * 2.0) / 3.0;
        let active_point = hovered_index
            .and_then(|index| trend_points.get(index))
            .or_else(|| trend_points.last());
        let focus_value = active_point
            .map(|(_, count)| count.to_string())
            .unwrap_or_else(|| "0".to_owned());
        let focus_caption = active_point
            .map(|(key, _)| key.clone())
            .unwrap_or_else(|| "暂无数据".to_owned());
        let range_text = if stats.first_date.is_empty() || stats.last_date.is_empty() {
            "暂无记录".to_owned()
        } else {
            format!("{} 至 {}", stats.first_date, stats.last_date)
        };
        let period_text = match self.stats_period.as_str() {
            "year" => "按年统计",
            "day" => "按日统计",
            _ => "按月统计",
        };
        let info_cards = [
            ("当前焦点", focus_value, focus_caption, "TrendingUp"),
            (
                "统计范围",
                range_text,
                "按作品日期统计".to_owned(),
                "Clock3",
            ),
            (
                "当前粒度",
                period_text.to_owned(),
                "趋势图聚合粒度".to_owned(),
                "BarChart3",
            ),
        ];
        for (index, (title, value, caption, icon)) in info_cards.iter().enumerate() {
            let rect = Rect::from_min_size(
                egui::pos2(
                    page_left + 24.0 + index as f32 * (info_w + info_gap),
                    info_top,
                ),
                Vec2::new(info_w, info_h),
            );
            self.stat_card(ctx, ui, rect, title, value, caption, icon, false);
        }
        y += trend_h + 24.0;

        // Heatmap card
        let heat_h = 380.0;
        let heat_rect = Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(page_w, heat_h));
        paint_card(
            &painter,
            heat_rect,
            theme.card(),
            theme.border().gamma_multiply(0.8),
            tokens::RADIUS_XL,
        );
        self.paint_icon(
            ctx,
            &painter,
            "CalendarDays",
            Rect::from_center_size(
                egui::pos2(heat_rect.left() + 26.0, heat_rect.top() + 28.0),
                Vec2::splat(16.0),
            ),
            theme.muted_fg(),
        );
        painter.text(
            egui::pos2(heat_rect.left() + 40.0, heat_rect.top() + 28.0),
            Align2::LEFT_CENTER,
            "活跃热图",
            fonts::bold(15.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(heat_rect.left() + 24.0, heat_rect.top() + 54.0),
            Align2::LEFT_CENTER,
            "点击任意有记录的日期，直接跳到当天时间线。",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let max_activity = self.stats_view_cache.max_activity;
        let weeks = Arc::clone(&self.stats_view_cache.heatmap_weeks);
        let grid_left = heat_rect.left() + 24.0;
        let grid_top = heat_rect.top() + 92.0;
        let cell = 18.0;
        let cell_gap = 8.0;
        let mut heat_click: Option<String> = None;
        for (week_index, (month_label, days)) in weeks.iter().enumerate() {
            let x = grid_left + week_index as f32 * (cell + cell_gap);
            if !month_label.is_empty() {
                painter.text(
                    egui::pos2(x, grid_top),
                    Align2::LEFT_CENTER,
                    month_label,
                    fonts::regular(10.0),
                    theme.muted_fg(),
                );
            }
            for (day_index, (key, count, future)) in days.iter().enumerate() {
                let rect = Rect::from_min_size(
                    egui::pos2(x, grid_top + 24.0 + day_index as f32 * (cell + cell_gap)),
                    Vec2::splat(cell),
                );
                let (fill, border) = heatmap_colors(*count, *future, max_activity, &theme);
                widgets::fill_rounded(&painter, rect, 4.0, fill);
                widgets::stroke_rounded(&painter, rect, 4.0, border, 1.0);
                if *count > 0 && !*future {
                    let response =
                        ui.interact(rect, Id::unique(("stats-heat", key)), Sense::click());
                    if response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if response.clicked() {
                        heat_click = Some(key.clone());
                    }
                }
            }
        }
        let legend_top = heat_rect.top() + 310.0;
        let legend_gap = 12.0;
        let legend_w = (page_w - 48.0 - legend_gap * 2.0) / 3.0;
        for (index, text) in [
            "颜色越深表示当天越活跃。",
            "点击有记录的格子，可直接跳到当天时间线。",
            "适合快速找出高产日和断档期。",
        ]
        .iter()
        .enumerate()
        {
            let rect = Rect::from_min_size(
                egui::pos2(
                    page_left + 24.0 + index as f32 * (legend_w + legend_gap),
                    legend_top,
                ),
                Vec2::new(legend_w, 46.0),
            );
            paint_card(
                &painter,
                rect,
                theme.background(),
                theme.border().gamma_multiply(0.7),
                tokens::RADIUS_LG,
            );
            painter.text(
                egui::pos2(rect.left() + 14.0, rect.center().y),
                Align2::LEFT_CENTER,
                *text,
                fonts::regular(11.0),
                theme.muted_fg(),
            );
        }
        if let Some(key) = heat_click {
            self.stats_timeline_mode = "day".to_owned();
            self.stats_timeline_active = key;
            self.stats_timeline_visible = self.stats_timeline_visible.max(16);
            self.stats_detail_scroll = 0.0;
            if self.stats_timeline_top > 0.0 {
                self.stats_scroll = self.stats_timeline_top;
            }
            ctx.request_repaint();
        }
        y += heat_h + 24.0;

        // Timeline + detail
        self.stats_timeline_top = y + scroll;
        let entries = Arc::clone(&self.stats_view_cache.timeline);
        if entries.is_empty() {
            let empty_h = 220.0;
            let empty_rect =
                Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(page_w, empty_h));
            paint_card(
                &painter,
                empty_rect,
                theme.card(),
                theme.border().gamma_multiply(0.8),
                tokens::RADIUS_XL,
            );
            painter.text(
                empty_rect.center(),
                Align2::CENTER_CENTER,
                "还没有可展示的生成历史。",
                fonts::regular(12.0),
                theme.muted_fg(),
            );
            y += empty_h + 24.0;
        } else {
            if !entries
                .iter()
                .any(|entry| entry.key == self.stats_timeline_active)
            {
                self.stats_timeline_active = entries[0].key.clone();
            }
            let active_key = self.stats_timeline_active.clone();
            let visible_count = self.stats_timeline_visible.min(entries.len());
            let visible_entries = &entries[..visible_count];
            let mut groups: Vec<(String, Vec<&StatsTimelineEntry>)> = Vec::new();
            for entry in visible_entries {
                let year = entry.key.get(0..4).unwrap_or("").to_owned();
                if let Some(last) = groups.last_mut() {
                    if last.0 == year {
                        last.1.push(entry);
                        continue;
                    }
                }
                groups.push((year, vec![entry]));
            }
            let two_col = page_w >= 1000.0;
            let timeline_w = if two_col {
                (page_w * 0.62).floor()
            } else {
                page_w
            };
            let detail_w = if two_col {
                page_w - timeline_w - 16.0
            } else {
                page_w
            };
            let entry_h = 118.0;
            let entry_gap = 12.0;
            let group_gap = 20.0;
            let mut timeline_content_h = 0.0;
            for (_, group) in &groups {
                timeline_content_h += group.len() as f32 * entry_h
                    + (group.len().saturating_sub(1)) as f32 * entry_gap
                    + group_gap;
            }
            let has_more_entries = visible_count < entries.len();
            let timeline_content_h = timeline_content_h + if has_more_entries { 56.0 } else { 0.0 };
            let section_h = (main_rect.height() - 192.0).clamp(520.0, 820.0);
            let timeline_h = section_h;
            let timeline_rect =
                Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(timeline_w, timeline_h));
            let timeline_body = Rect::from_min_max(
                egui::pos2(timeline_rect.left() + 1.0, timeline_rect.top() + 96.0),
                egui::pos2(timeline_rect.right() - 1.0, timeline_rect.bottom() - 1.0),
            );
            self.stats_timeline_body = timeline_body;
            let timeline_max_scroll = (timeline_content_h - timeline_body.height()).max(0.0);
            self.stats_timeline_scrollable = timeline_max_scroll > 0.0;
            if let Some(pointer) = ctx.pointer_hover_pos() {
                if timeline_body.contains(pointer) {
                    let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                    if delta.abs() > 0.0 {
                        self.stats_timeline_scroll =
                            (self.stats_timeline_scroll - delta).clamp(0.0, timeline_max_scroll);
                    }
                }
            }
            self.stats_timeline_scroll = self.stats_timeline_scroll.clamp(0.0, timeline_max_scroll);
            let timeline_scroll = self.stats_timeline_scroll;
            let timeline_painter = painter.with_clip_rect(timeline_body);
            paint_card(
                &painter,
                timeline_rect,
                theme.card(),
                theme.border().gamma_multiply(0.8),
                tokens::RADIUS_XL,
            );
            self.paint_icon(
                ctx,
                &painter,
                "History",
                Rect::from_center_size(
                    egui::pos2(timeline_rect.left() + 26.0, timeline_rect.top() + 28.0),
                    Vec2::splat(16.0),
                ),
                theme.muted_fg(),
            );
            painter.text(
                egui::pos2(timeline_rect.left() + 40.0, timeline_rect.top() + 28.0),
                Align2::LEFT_CENTER,
                "历史回溯",
                fonts::bold(15.0),
                theme.fg(),
            );
            painter.text(
                egui::pos2(timeline_rect.left() + 24.0, timeline_rect.top() + 54.0),
                Align2::LEFT_CENTER,
                "按日或按月回看作品节点，点击节点查看详情与作品列表。",
                fonts::regular(11.5),
                theme.muted_fg(),
            );
            let tl_seg_rect = Rect::from_min_size(
                egui::pos2(
                    timeline_rect.right() - 24.0 - 204.0,
                    timeline_rect.top() + 22.0,
                ),
                Vec2::new(204.0, 36.0),
            );
            let timeline_mode = self.stats_timeline_mode.clone();
            if let Some(value) = self.stats_segmented(
                ctx,
                ui,
                tl_seg_rect,
                &[("day", "按日"), ("month", "按月")],
                &timeline_mode,
                "timeline-mode-bottom",
            ) {
                self.stats_timeline_mode = value;
                self.stats_timeline_visible = 16;
                self.stats_timeline_images_visible = 8;
                self.stats_timeline_scroll = 0.0;
                self.stats_detail_scroll = 0.0;
                ctx.request_repaint();
            }

            let mut cursor_y = timeline_body.top() - timeline_scroll;
            for (year, group) in &groups {
                timeline_painter.text(
                    egui::pos2(timeline_rect.left() + 24.0, cursor_y + 10.0),
                    Align2::LEFT_CENTER,
                    year,
                    fonts::bold(12.0),
                    theme.muted_fg(),
                );
                let line_x = timeline_rect.left() + 24.0 + 72.0 + 12.0;
                let card_left = line_x + 16.0;
                let card_right = timeline_rect.right() - 24.0;
                let group_top = cursor_y;
                let group_bottom = cursor_y
                    + group.len() as f32 * entry_h
                    + (group.len().saturating_sub(1)) as f32 * entry_gap;
                timeline_painter.line_segment(
                    [
                        egui::pos2(line_x, group_top),
                        egui::pos2(line_x, group_bottom),
                    ],
                    Stroke::new(1.0, theme.border()),
                );
                for entry in group {
                    let card = Rect::from_min_size(
                        egui::pos2(card_left, cursor_y),
                        Vec2::new(card_right - card_left, entry_h),
                    );
                    if !card.intersect(timeline_body).is_positive() {
                        cursor_y += entry_h + entry_gap;
                        continue;
                    }
                    let active = entry.key == active_key;
                    let fill = if active {
                        theme.accent()
                    } else {
                        theme.background()
                    };
                    let border = if active {
                        theme.fg().gamma_multiply(0.25)
                    } else {
                        theme.border()
                    };
                    paint_card(&timeline_painter, card, fill, border, tokens::RADIUS_LG);
                    timeline_painter.circle_filled(
                        egui::pos2(line_x, cursor_y + 24.0),
                        8.0,
                        theme.background(),
                    );
                    timeline_painter.circle_filled(
                        egui::pos2(line_x, cursor_y + 24.0),
                        5.0,
                        theme.fg(),
                    );
                    let mut badge_x = card.left() + 14.0;
                    for badge in [
                        entry.short_label.clone(),
                        format!("{} 张", entry.count),
                        format!("{} 天", entry.active_days),
                    ] {
                        let w = widgets::single_line(
                            &timeline_painter,
                            &badge,
                            fonts::regular(10.0),
                            theme.muted_fg(),
                            160.0,
                        )
                        .size()
                        .x + 16.0;
                        let badge_rect = Rect::from_min_size(
                            egui::pos2(badge_x, card.top() + 12.0),
                            Vec2::new(w, 20.0),
                        );
                        widgets::fill_rounded(
                            &timeline_painter,
                            badge_rect,
                            10.0,
                            theme.secondary(),
                        );
                        widgets::stroke_rounded(
                            &timeline_painter,
                            badge_rect,
                            10.0,
                            theme.border(),
                            1.0,
                        );
                        timeline_painter.text(
                            badge_rect.center(),
                            Align2::CENTER_CENTER,
                            badge,
                            fonts::regular(10.0),
                            theme.muted_fg(),
                        );
                        badge_x += w + 6.0;
                    }
                    let label_galley = widgets::single_line(
                        &timeline_painter,
                        &entry.label,
                        fonts::bold(14.0),
                        theme.fg(),
                        card.width() - 28.0,
                    );
                    timeline_painter.galley(
                        egui::pos2(card.left() + 14.0, card.top() + 40.0),
                        label_galley,
                        theme.fg(),
                    );
                    timeline_painter.text(
                        egui::pos2(card.left() + 14.0, card.top() + 64.0),
                        Align2::LEFT_CENTER,
                        &entry.caption,
                        fonts::regular(11.0),
                        theme.muted_fg(),
                    );
                    let mut cover_x = card.left() + 14.0;
                    for cover in entry.images.iter().take(4) {
                        self.request_thumb(ctx, &cover.rel_path);
                        let cover_rect = Rect::from_min_size(
                            egui::pos2(cover_x, card.bottom() - 48.0),
                            Vec2::splat(36.0),
                        );
                        widgets::fill_rounded(&timeline_painter, cover_rect, 8.0, theme.muted());
                        if let Some(handle) = self.thumbs.get(&cover.rel_path) {
                            let id = handle.id();
                            let size = handle.resolution_vec2();
                            let uv = cover_uv(size, cover_rect.size());
                            let clip = cover_rect.intersect(timeline_body);
                            if clip.is_positive() {
                                ui.scope_builder(
                                    egui::UiBuilder::new().max_rect(cover_rect),
                                    |image_ui| {
                                        image_ui.set_clip_rect(clip);
                                        egui::Image::new((id, size))
                                            .uv(uv)
                                            .corner_radius(8)
                                            .fit_to_exact_size(cover_rect.size())
                                            .paint_at(image_ui, cover_rect);
                                    },
                                );
                            }
                        }
                        cover_x += 40.0;
                    }
                    let size_text = format_size_with_units(entry.total_size);
                    timeline_painter.text(
                        egui::pos2(card.right() - 14.0, card.bottom() - 30.0),
                        Align2::RIGHT_CENTER,
                        size_text,
                        fonts::regular(10.5),
                        theme.muted_fg(),
                    );
                    let hit_rect = card.intersect(timeline_body);
                    if hit_rect.is_positive() {
                        let response = ui.interact(
                            hit_rect,
                            Id::unique(("stats-timeline-entry", &entry.key)),
                            Sense::click(),
                        );
                        if response.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if response.clicked() {
                            self.stats_timeline_active = entry.key.clone();
                            self.stats_timeline_images_visible = 8;
                            self.stats_detail_scroll = 0.0;
                            ctx.request_repaint();
                        }
                    }
                    cursor_y += entry_h + entry_gap;
                }
                cursor_y += group_gap - entry_gap;
            }
            if has_more_entries {
                let load_rect = Rect::from_min_size(
                    egui::pos2(timeline_rect.center().x - 90.0, cursor_y + 4.0),
                    Vec2::new(180.0, 36.0),
                );
                if timeline_body.contains(load_rect.center())
                    && self.stats_button_painter(
                        ctx,
                        ui,
                        &timeline_painter,
                        load_rect,
                        "加载更多节点",
                        "ChevronDown",
                        false,
                        "timeline-more",
                    )
                {
                    self.stats_timeline_visible += 12;
                }
            }

            if timeline_max_scroll > 0.0 {
                let track = Rect::from_min_size(
                    egui::pos2(timeline_rect.right() - 10.0, timeline_body.top() + 8.0),
                    Vec2::new(4.0, (timeline_body.height() - 16.0).max(8.0)),
                );
                widgets::fill_rounded(&painter, track, 2.0, theme.muted().gamma_multiply(0.4));
                let thumb_h = widgets::scrollbar_thumb_height(
                    track.height(),
                    timeline_body.height(),
                    timeline_content_h,
                    24.0,
                );
                let thumb_y = track.top()
                    + (track.height() - thumb_h)
                        * (timeline_scroll / timeline_max_scroll).clamp(0.0, 1.0);
                widgets::fill_rounded(
                    &painter,
                    Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(4.0, thumb_h)),
                    2.0,
                    theme.muted_fg().gamma_multiply(0.6),
                );
            }

            let active_entry = entries.iter().find(|entry| entry.key == active_key);
            let visible_images = active_entry
                .map(|entry| entry.images.len().min(self.stats_timeline_images_visible))
                .unwrap_or(0);
            let detail_inner_w = detail_w - 48.0;
            let image_card_h = if detail_inner_w > 0.0 {
                (detail_inner_w * 9.0 / 16.0) + 118.0
            } else {
                0.0
            };
            let has_more_images = active_entry
                .map(|entry| entry.images.len() > visible_images)
                .unwrap_or(false);
            let detail_h = section_h;
            let detail_x = if two_col {
                page_left + timeline_w + 16.0
            } else {
                page_left
            };
            let detail_y = if two_col { y } else { y + timeline_h + 16.0 };
            let detail_rect = Rect::from_min_size(
                egui::pos2(detail_x, detail_y),
                Vec2::new(detail_w, detail_h),
            );
            let detail_body = Rect::from_min_max(
                egui::pos2(detail_rect.left() + 1.0, detail_rect.top() + 198.0),
                egui::pos2(detail_rect.right() - 1.0, detail_rect.bottom() - 1.0),
            );
            self.stats_detail_body = detail_body;
            let detail_content_h = if active_entry.is_none() {
                0.0
            } else if visible_images == 0 {
                100.0
            } else {
                visible_images as f32 * image_card_h
                    + (visible_images.saturating_sub(1)) as f32 * 12.0
                    + if has_more_images { 52.0 } else { 0.0 }
            };
            let detail_max_scroll = (detail_content_h - detail_body.height()).max(0.0);
            self.stats_detail_scrollable = detail_max_scroll > 0.0;
            if let Some(pointer) = ctx.pointer_hover_pos() {
                if detail_body.contains(pointer) {
                    let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                    if delta.abs() > 0.0 {
                        self.stats_detail_scroll =
                            (self.stats_detail_scroll - delta).clamp(0.0, detail_max_scroll);
                    }
                }
            }
            self.stats_detail_scroll = self.stats_detail_scroll.clamp(0.0, detail_max_scroll);
            let detail_scroll = self.stats_detail_scroll;
            let detail_painter = painter.with_clip_rect(detail_body);
            paint_card(
                &painter,
                detail_rect,
                theme.card(),
                theme.border().gamma_multiply(0.8),
                tokens::RADIUS_XL,
            );
            self.paint_icon(
                ctx,
                &painter,
                "ArrowUpRight",
                Rect::from_center_size(
                    egui::pos2(detail_rect.left() + 26.0, detail_rect.top() + 28.0),
                    Vec2::splat(16.0),
                ),
                theme.muted_fg(),
            );
            painter.text(
                egui::pos2(detail_rect.left() + 40.0, detail_rect.top() + 28.0),
                Align2::LEFT_CENTER,
                "节点详情",
                fonts::bold(15.0),
                theme.fg(),
            );
            if let Some(entry) = active_entry {
                painter.text(
                    egui::pos2(detail_rect.left() + 24.0, detail_rect.top() + 58.0),
                    Align2::LEFT_CENTER,
                    &entry.label,
                    fonts::bold(17.0),
                    theme.fg(),
                );
                painter.text(
                    egui::pos2(detail_rect.left() + 24.0, detail_rect.top() + 82.0),
                    Align2::LEFT_CENTER,
                    format!("{} - {}", entry.earliest, entry.latest),
                    fonts::regular(11.0),
                    theme.muted_fg(),
                );
                let stat_gap = 12.0;
                let stat_w = (detail_w - 48.0 - stat_gap) / 2.0;
                let stat_top = detail_rect.top() + 110.0;
                let stat_h = 72.0;
                for (index, (title, value, icon)) in [
                    ("作品规模", format!("{}", entry.count), "ImageIcon"),
                    (
                        "空间占用",
                        format_size_with_units(entry.total_size),
                        "HardDrive",
                    ),
                ]
                .iter()
                .enumerate()
                {
                    let rect = Rect::from_min_size(
                        egui::pos2(
                            detail_rect.left() + 24.0 + index as f32 * (stat_w + stat_gap),
                            stat_top,
                        ),
                        Vec2::new(stat_w, stat_h),
                    );
                    paint_card(
                        &painter,
                        rect,
                        theme.background(),
                        theme.border().gamma_multiply(0.7),
                        tokens::RADIUS_LG,
                    );
                    self.paint_icon(
                        ctx,
                        &painter,
                        icon,
                        Rect::from_center_size(
                            egui::pos2(rect.left() + 18.0, rect.top() + 20.0),
                            Vec2::splat(14.0),
                        ),
                        theme.muted_fg(),
                    );
                    painter.text(
                        egui::pos2(rect.left() + 30.0, rect.top() + 20.0),
                        Align2::LEFT_CENTER,
                        *title,
                        fonts::regular(11.0),
                        theme.muted_fg(),
                    );
                    painter.text(
                        egui::pos2(rect.left() + 14.0, rect.top() + 48.0),
                        Align2::LEFT_CENTER,
                        value,
                        fonts::bold(18.0),
                        theme.fg(),
                    );
                }
                let mut image_y = detail_body.top() - detail_scroll;
                if visible_images == 0 {
                    let empty_rect = Rect::from_min_size(
                        egui::pos2(detail_rect.left() + 24.0, image_y),
                        Vec2::new(detail_w - 48.0, 100.0),
                    );
                    paint_card(
                        &detail_painter,
                        empty_rect,
                        theme.background(),
                        theme.border().gamma_multiply(0.7),
                        tokens::RADIUS_LG,
                    );
                    detail_painter.text(
                        empty_rect.center(),
                        Align2::CENTER_CENTER,
                        "该节点下没有作品。",
                        fonts::regular(11.5),
                        theme.muted_fg(),
                    );
                } else {
                    for (index, image) in entry.images.iter().take(visible_images).enumerate() {
                        let card = Rect::from_min_size(
                            egui::pos2(detail_rect.left() + 24.0, image_y),
                            Vec2::new(detail_w - 48.0, image_card_h),
                        );
                        if !card.intersect(detail_body).is_positive() {
                            image_y += image_card_h + 12.0;
                            continue;
                        }
                        self.request_thumb(ctx, &image.rel_path);
                        paint_card(
                            &detail_painter,
                            card,
                            theme.background(),
                            theme.border().gamma_multiply(0.7),
                            tokens::RADIUS_LG,
                        );
                        let thumb_h = image_card_h - 118.0;
                        let thumb_rect = Rect::from_min_size(
                            egui::pos2(card.left() + 1.0, card.top() + 1.0),
                            Vec2::new(card.width() - 2.0, thumb_h),
                        );
                        widgets::fill_rounded(&detail_painter, thumb_rect, 12.0, theme.muted());
                        if let Some(handle) = self.thumbs.get(&image.rel_path) {
                            let id = handle.id();
                            let size = handle.resolution_vec2();
                            let uv = cover_uv(size, thumb_rect.size());
                            let clip = thumb_rect.intersect(detail_body);
                            if clip.is_positive() {
                                ui.scope_builder(
                                    egui::UiBuilder::new().max_rect(thumb_rect),
                                    |image_ui| {
                                        image_ui.set_clip_rect(clip);
                                        egui::Image::new((id, size))
                                            .uv(uv)
                                            .corner_radius(12)
                                            .fit_to_exact_size(thumb_rect.size())
                                            .paint_at(image_ui, thumb_rect);
                                    },
                                );
                            }
                        }
                        let name_galley = widgets::single_line(
                            &detail_painter,
                            &image.name,
                            fonts::bold(12.5),
                            theme.fg(),
                            card.width() - 28.0,
                        );
                        detail_painter.galley(
                            egui::pos2(card.left() + 14.0, card.top() + thumb_h + 12.0),
                            name_galley,
                            theme.fg(),
                        );
                        detail_painter.text(
                            egui::pos2(card.left() + 14.0, card.top() + thumb_h + 34.0),
                            Align2::LEFT_CENTER,
                            crate::mod_time_display(&image.mod_time),
                            fonts::regular(10.5),
                            theme.muted_fg(),
                        );
                        let button_y = card.bottom() - 42.0;
                        let preview_rect = Rect::from_min_size(
                            egui::pos2(card.left() + 14.0, button_y),
                            Vec2::new(64.0, 28.0),
                        );
                        if detail_body.contains(preview_rect.center())
                            && self.stats_button_painter(
                                ctx,
                                ui,
                                &detail_painter,
                                preview_rect,
                                "预览",
                                "Eye",
                                false,
                                &format!("timeline-preview-{index}"),
                            )
                        {
                            let mut items: Vec<GalleryImage> =
                                Vec::with_capacity(entry.images.len());
                            let mut resolved_index = index;
                            for (image_index, entry_image) in entry.images.iter().enumerate() {
                                if let Some(full) = self
                                    .all_items
                                    .iter()
                                    .find(|item| item.rel_path == entry_image.rel_path)
                                {
                                    if image_index == index {
                                        resolved_index = items.len();
                                    }
                                    items.push(full.clone());
                                }
                            }
                            pending = Some(StatsAction::OpenLightbox(items, resolved_index));
                        }
                        let locate_rect = Rect::from_min_size(
                            egui::pos2(preview_rect.right() + 8.0, button_y),
                            Vec2::new(64.0, 28.0),
                        );
                        if detail_body.contains(locate_rect.center())
                            && self.stats_button_painter(
                                ctx,
                                ui,
                                &detail_painter,
                                locate_rect,
                                "定位",
                                "FolderOpen",
                                false,
                                &format!("timeline-locate-{index}"),
                            )
                        {
                            pending = Some(StatsAction::Locate(image.rel_path.clone()));
                        }
                        let delete_rect = Rect::from_min_size(
                            egui::pos2(locate_rect.right() + 8.0, button_y),
                            Vec2::new(64.0, 28.0),
                        );
                        if detail_body.contains(delete_rect.center())
                            && self.stats_button_painter(
                                ctx,
                                ui,
                                &detail_painter,
                                delete_rect,
                                "删除",
                                "Trash2",
                                false,
                                &format!("timeline-delete-{index}"),
                            )
                        {
                            pending = Some(StatsAction::Delete(image.rel_path.clone()));
                        }
                        image_y += image_card_h + 12.0;
                    }
                    if has_more_images {
                        let more_rect = Rect::from_min_size(
                            egui::pos2(detail_rect.center().x - 90.0, image_y + 4.0),
                            Vec2::new(180.0, 36.0),
                        );
                        if detail_body.contains(more_rect.center())
                            && self.stats_button_painter(
                                ctx,
                                ui,
                                &detail_painter,
                                more_rect,
                                "加载更多作品",
                                "ChevronDown",
                                false,
                                "timeline-images-more",
                            )
                        {
                            self.stats_timeline_images_visible += 8;
                        }
                    }
                    if detail_max_scroll > 0.0 {
                        let track = Rect::from_min_size(
                            egui::pos2(detail_rect.right() - 10.0, detail_body.top() + 8.0),
                            Vec2::new(4.0, (detail_body.height() - 16.0).max(8.0)),
                        );
                        widgets::fill_rounded(
                            &painter,
                            track,
                            2.0,
                            theme.muted().gamma_multiply(0.4),
                        );
                        let thumb_h = widgets::scrollbar_thumb_height(
                            track.height(),
                            detail_body.height(),
                            detail_content_h,
                            24.0,
                        );
                        let thumb_y = track.top()
                            + (track.height() - thumb_h)
                                * (detail_scroll / detail_max_scroll).clamp(0.0, 1.0);
                        widgets::fill_rounded(
                            &painter,
                            Rect::from_min_size(
                                egui::pos2(track.left(), thumb_y),
                                Vec2::new(4.0, thumb_h),
                            ),
                            2.0,
                            theme.muted_fg().gamma_multiply(0.6),
                        );
                    }
                }
            } else {
                painter.text(
                    detail_rect.center(),
                    Align2::CENTER_CENTER,
                    "选择一个时间节点",
                    fonts::regular(12.0),
                    theme.muted_fg(),
                );
            }
            let section_bottom = if two_col {
                y + section_h
            } else {
                y + timeline_h + 16.0 + detail_h
            };
            y = section_bottom + 24.0;
        }

        let content_bottom = (y + scroll).max(main_rect.top() + 24.0);
        let max_scroll = (content_bottom - (main_rect.bottom() - 24.0)).max(0.0);
        self.stats_max_scroll = max_scroll;
        self.stats_scroll = self.stats_scroll.clamp(0.0, max_scroll);
        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(main_rect.right() - 8.0, main_rect.top() + 8.0),
                Vec2::new(4.0, main_rect.height() - 16.0),
            );
            widgets::fill_rounded(&painter, track, 2.0, theme.muted().gamma_multiply(0.4));
            let thumb_h = widgets::scrollbar_thumb_height(
                track.height(),
                main_rect.height(),
                content_bottom - main_rect.top(),
                24.0,
            );
            let thumb_y = track.top()
                + (track.height() - thumb_h) * (self.stats_scroll / max_scroll).clamp(0.0, 1.0);
            widgets::fill_rounded(
                &painter,
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(4.0, thumb_h)),
                2.0,
                theme.muted_fg().gamma_multiply(0.6),
            );
        }

        match pending {
            Some(StatsAction::OpenLightbox(items, index)) => {
                self.open_lightbox_list(ctx, items, index, GateScreen::Statistics);
            }
            Some(StatsAction::Locate(rel_path)) => {
                self.open_image_location(&rel_path);
            }
            Some(StatsAction::Delete(rel_path)) => {
                let name = self
                    .all_items
                    .iter()
                    .find(|item| item.rel_path == rel_path)
                    .map(|item| item.name.clone())
                    .unwrap_or_else(|| rel_path.clone());
                self.modal = Some(crate::Modal::ConfirmDelete { rel_path, name });
            }
            None => {}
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
            return candidate.div_ceil(4).max(1) * 4;
        }
    }
    max_count.div_ceil(4).max(1) * 4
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
