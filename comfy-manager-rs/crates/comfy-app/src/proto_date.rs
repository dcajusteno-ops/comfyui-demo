use std::collections::BTreeMap;

use chrono::Local;
use egui::{Align2, Context, Id, Rect, Sense, Ui, Vec2};

use comfy_core::gallery::{image_date_key, matches_date_preset, normalize_asset_key, GalleryImage};
use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::{GateScreen, PrototypeApp};

const PRESETS: [(&str, &str); 5] = [
    ("all", "全部"),
    ("today", "今天"),
    ("yesterday", "昨天"),
    ("last7", "最近7天"),
    ("month", "本月"),
];

#[derive(Clone)]
pub(crate) struct DateSummary {
    today: usize,
    yesterday: usize,
    last7: usize,
    month: usize,
    dated_total: usize,
    recent_dates: Vec<(String, usize)>,
    filtered_count: usize,
}

struct ChipLayout {
    x: f32,
    y: f32,
    w: f32,
    date: String,
    count: usize,
}

fn matches_model_lora(image: &GalleryImage, model: &str, lora: &str) -> bool {
    if !model.is_empty() && normalize_asset_key(&image.model) != normalize_asset_key(model) {
        return false;
    }
    if !lora.is_empty() {
        let target = normalize_asset_key(lora);
        if !image
            .loras
            .iter()
            .any(|item| normalize_asset_key(item) == target)
        {
            return false;
        }
    }
    true
}

fn date_preset_label(preset: &str, start: &str, end: &str) -> String {
    match preset.trim().to_lowercase().as_str() {
        "today" => "今天".to_owned(),
        "yesterday" => "昨天".to_owned(),
        "last7" => "最近7天".to_owned(),
        "month" => "本月".to_owned(),
        "custom" => {
            let start = start.trim();
            let end = end.trim();
            if !start.is_empty() && !end.is_empty() {
                if start == end {
                    start.to_owned()
                } else {
                    format!("{start} 至 {end}")
                }
            } else if !start.is_empty() {
                format!("{start} 起")
            } else if !end.is_empty() {
                format!("截至 {end}")
            } else {
                "指定范围".to_owned()
            }
        }
        _ => "全部日期".to_owned(),
    }
}

fn date_input(
    ui: &mut Ui,
    rect: Rect,
    value: &mut String,
    placeholder: &str,
    id: &str,
    theme: &comfy_ui::theme::Theme,
) -> bool {
    let frame = egui::Frame::NONE
        .fill(theme.background())
        .stroke(egui::Stroke::new(1.0, theme.tokens.input.to_color32()))
        .corner_radius(12.0)
        .inner_margin(egui::Margin::symmetric(12, 10));
    let response = widgets::put_fitted(
        ui,
        rect,
        egui::TextEdit::singleline(value)
            .id(Id::unique(("date-input", id)))
            .frame(frame)
            .desired_width(f32::INFINITY)
            .font(fonts::regular(12.5))
            .text_color(theme.fg())
            .hint_text(egui::RichText::new(placeholder).color(theme.muted_fg())),
    );
    response.changed()
}

impl PrototypeApp {
    fn workbench_summary(&mut self) -> DateSummary {
        let today_key = Local::now().date_naive().format("%Y-%m-%d").to_string();
        if let Some(cached) = &self.date_summary_cache {
            if self.date_summary_day == today_key {
                return cached.clone();
            }
        }
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut today = 0usize;
        let mut yesterday = 0usize;
        let mut last7 = 0usize;
        let mut month = 0usize;
        let mut dated_total = 0usize;
        let mut filtered_count = 0usize;
        for image in &self.all_items {
            let date_key = image_date_key(image);
            if !date_key.is_empty() {
                dated_total += 1;
                *counts.entry(date_key.clone()).or_insert(0) += 1;
            }
            if !matches_model_lora(image, &self.model_filter, &self.lora_filter) {
                continue;
            }
            if matches_date_preset(
                &date_key,
                &self.date_preset,
                &self.date_start,
                &self.date_end,
            ) {
                filtered_count += 1;
            }
            if date_key.is_empty() {
                continue;
            }
            if matches_date_preset(&date_key, "today", "", "") {
                today += 1;
            }
            if matches_date_preset(&date_key, "yesterday", "", "") {
                yesterday += 1;
            }
            if matches_date_preset(&date_key, "last7", "", "") {
                last7 += 1;
            }
            if matches_date_preset(&date_key, "month", "", "") {
                month += 1;
            }
        }
        let recent_dates = counts.into_iter().rev().take(12).collect();
        let summary = DateSummary {
            today,
            yesterday,
            last7,
            month,
            dated_total,
            recent_dates,
            filtered_count,
        };
        self.date_summary_cache = Some(summary.clone());
        self.date_summary_day = today_key;
        summary
    }

    fn date_pill(
        &self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        active: bool,
        id: &str,
    ) -> bool {
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        let response = ui.interact(rect, Id::unique(("date-pill", id)), Sense::click());
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if active {
            widgets::fill_rounded(&painter, rect, rect.height() / 2.0, theme.primary());
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                fonts::regular(12.0),
                theme.primary_fg(),
            );
        } else {
            widgets::fill_rounded(&painter, rect, rect.height() / 2.0, theme.background());
            widgets::stroke_rounded(
                &painter,
                rect,
                rect.height() / 2.0,
                if response.hovered() {
                    theme.control_border()
                } else {
                    theme.tokens.input.to_color32()
                },
                1.0,
            );
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                fonts::regular(12.0),
                if response.hovered() {
                    theme.fg()
                } else {
                    theme.muted_fg()
                },
            );
        }
        response.clicked()
    }

    fn date_button(
        &self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        primary: bool,
        id: &str,
    ) -> bool {
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        let response = ui.interact(rect, Id::unique(("date-btn", id)), Sense::click());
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
                    theme.background()
                },
                theme.fg(),
                Some(theme.tokens.input.to_color32()),
            )
        };
        widgets::fill_rounded(&painter, rect, 12.0, fill);
        if let Some(border) = border {
            widgets::stroke_rounded(&painter, rect, 12.0, border, 1.0);
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            fonts::bold(12.0),
            fg,
        );
        response.clicked()
    }

    pub fn draw_date_workbench(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let theme = self.theme.clone();
        let bg = ui.painter().with_clip_rect(area);
        if !theme.has_wallpaper {
            bg.rect_filled(area, 0.0, theme.background());
        }

        let sidebar_rect =
            Rect::from_min_size(area.min, Vec2::new(self.sidebar_width(), area.height()));
        let main_rect = Rect::from_min_max(egui::pos2(sidebar_rect.right(), area.top()), area.max);
        self.draw_sidebar(ctx, ui, sidebar_rect, "日期产出");

        let summary = self.workbench_summary();
        let active_label = date_preset_label(&self.date_preset, &self.date_start, &self.date_end);
        let has_active = !self.date_preset.is_empty() && self.date_preset != "all"
            || !self.date_start.is_empty()
            || !self.date_end.is_empty()
            || !self.model_filter.is_empty()
            || !self.lora_filter.is_empty();

        let painter = ui.painter().with_clip_rect(main_rect);
        let content_w = (main_rect.width() - 48.0).clamp(320.0, 1152.0);
        let left = main_rect.center().x - content_w / 2.0;
        let right = left + content_w;
        let view_h = main_rect.height();

        let compact_header = content_w < 900.0;
        let header_h = if compact_header { 176.0 } else { 132.0 };
        let summary_top = header_h + 24.0;
        let summary_h = 112.0;
        let section_top = summary_top + summary_h + 24.0;
        let gap = 24.0;
        let left_w = ((content_w - gap) * 1.3 / 2.2).max(260.0);
        let right_w = (content_w - gap - left_w).max(220.0);
        let left_h: f32 = 368.0;

        let range_text = format!("当前范围：{active_label}");
        let hit_text = format!("当前命中：{} 张", summary.filtered_count);
        let range_w = painter
            .layout_no_wrap(range_text.clone(), fonts::regular(12.0), theme.muted_fg())
            .size()
            .x
            + 28.0;
        let hit_w = painter
            .layout_no_wrap(hit_text.clone(), fonts::regular(12.0), theme.muted_fg())
            .size()
            .x
            + 28.0;
        let button_w = 112.0;

        let mut chips: Vec<ChipLayout> = Vec::new();
        let mut chip_x = 24.0f32;
        let mut chip_y = 96.0f32;
        for (date, count) in &summary.recent_dates {
            let date_w = painter
                .layout_no_wrap(date.clone(), fonts::regular(12.0), theme.fg())
                .size()
                .x;
            let count_w = painter
                .layout_no_wrap(count.to_string(), fonts::regular(12.0), theme.muted_fg())
                .size()
                .x;
            let w = date_w + count_w + 34.0;
            if chip_x + w > right_w - 24.0 && chip_x > 24.0 {
                chip_x = 24.0;
                chip_y += 34.0 + 8.0;
            }
            chips.push(ChipLayout {
                x: chip_x,
                y: chip_y,
                w,
                date: date.clone(),
                count: *count,
            });
            chip_x += w + 8.0;
        }
        let right_h = if chips.is_empty() {
            96.0 + 64.0 + 24.0
        } else {
            chip_y + 34.0 + 24.0
        };
        let section_h = left_h.max(right_h);
        let total_h = section_top + section_h + 24.0;
        let max_scroll = (total_h - view_h).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if main_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.date_scroll = (self.date_scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        self.date_scroll = self.date_scroll.clamp(0.0, max_scroll);
        let content_top = main_rect.top() + 24.0 - self.date_scroll;
        let border = theme.border().gamma_multiply(0.7);
        let primary = theme.primary();
        let muted = theme.muted_fg();

        // Header card
        let header_rect = Rect::from_min_size(
            egui::pos2(left, content_top),
            Vec2::new(content_w, header_h),
        );
        widgets::fill_glass_rounded(&painter, header_rect, tokens::RADIUS_XL, theme.card());
        widgets::stroke_rounded(&painter, header_rect, tokens::RADIUS_XL, border, 1.0);
        painter.text(
            egui::pos2(left + 24.0, header_rect.top() + 24.0),
            Align2::LEFT_CENTER,
            "日期工作台",
            fonts::regular(10.5),
            muted,
        );
        painter.text(
            egui::pos2(left + 24.0, header_rect.top() + 52.0),
            Align2::LEFT_CENTER,
            "日期产出工作台",
            fonts::bold(24.0),
            theme.fg(),
        );
        let controls_y = if compact_header {
            header_rect.top() + 116.0
        } else {
            header_rect.top() + 72.0
        };
        let button_rect = Rect::from_min_size(
            egui::pos2(right - 24.0 - button_w, controls_y),
            Vec2::new(button_w, 36.0),
        );
        let hit_rect = Rect::from_min_size(
            egui::pos2(button_rect.left() - 12.0 - hit_w, controls_y),
            Vec2::new(hit_w, 36.0),
        );
        let range_rect = Rect::from_min_size(
            egui::pos2(hit_rect.left() - 12.0 - range_w, controls_y),
            Vec2::new(range_w, 36.0),
        );
        let desc_w = if compact_header {
            content_w - 48.0
        } else {
            (range_rect.left() - 16.0 - (left + 24.0)).max(180.0)
        };
        let desc = widgets::wrapped(
            &painter,
            "围绕 ComfyUI 的日期目录看图，再叠加模型和 LoRA 筛选，尽量不改变你现在的 output 使用习惯。",
            fonts::regular(12.0),
            muted,
            desc_w,
            3,
        );
        painter.galley(
            egui::pos2(left + 24.0, header_rect.top() + 78.0),
            desc,
            muted,
        );
        for (rect, text) in [(&range_rect, &range_text), (&hit_rect, &hit_text)] {
            widgets::fill_rounded(&painter, *rect, 12.0, theme.background());
            widgets::stroke_rounded(&painter, *rect, 12.0, border, 1.0);
            let prefix = if *rect == range_rect {
                "当前范围："
            } else {
                "当前命中："
            };
            let value = text.strip_prefix(prefix).unwrap_or(text);
            let prefix_galley =
                painter.layout_no_wrap(prefix.to_owned(), fonts::regular(12.0), muted);
            let value_galley =
                painter.layout_no_wrap(value.to_owned(), fonts::bold(12.0), theme.fg());
            let prefix_w = prefix_galley.size().x;
            let total = prefix_w + value_galley.size().x;
            let start_x = rect.center().x - total / 2.0;
            painter.galley(
                egui::pos2(start_x, rect.center().y - prefix_galley.size().y / 2.0),
                prefix_galley,
                muted,
            );
            painter.galley(
                egui::pos2(
                    start_x + prefix_w,
                    rect.center().y - value_galley.size().y / 2.0,
                ),
                value_galley,
                theme.fg(),
            );
        }
        let mut go_gallery = false;
        if self.date_button(ctx, ui, button_rect, "在图库中查看", true, "open-gallery") {
            go_gallery = true;
        }

        // Summary cards
        let card_gap = 16.0;
        let card_w = (content_w - card_gap * 3.0) / 4.0;
        let cards = [
            ("today", "今日出图", summary.today, "Sparkles"),
            ("yesterday", "昨日出图", summary.yesterday, "CalendarDays"),
            ("last7", "最近7天", summary.last7, "Layers3"),
            ("month", "本月累计", summary.month, "Wand2"),
        ];
        let mut picked_preset: Option<String> = None;
        for (index, (preset, label, value, icon)) in cards.iter().enumerate() {
            let rect = Rect::from_min_size(
                egui::pos2(
                    left + index as f32 * (card_w + card_gap),
                    content_top + summary_top,
                ),
                Vec2::new(card_w, summary_h),
            );
            let response = ui.interact(rect, Id::unique(("date-summary", *preset)), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            widgets::fill_glass_rounded(&painter, rect, tokens::RADIUS_XL, theme.card());
            widgets::stroke_rounded(
                &painter,
                rect,
                tokens::RADIUS_XL,
                if response.hovered() {
                    primary.gamma_multiply(0.6)
                } else {
                    border
                },
                1.0,
            );
            painter.text(
                egui::pos2(rect.left() + 20.0, rect.top() + 24.0),
                Align2::LEFT_CENTER,
                *label,
                fonts::regular(12.0),
                muted,
            );
            self.paint_icon(
                ctx,
                &painter,
                icon,
                Rect::from_center_size(
                    egui::pos2(rect.right() - 22.0, rect.top() + 24.0),
                    Vec2::splat(16.0),
                ),
                muted,
            );
            painter.text(
                egui::pos2(rect.left() + 20.0, rect.top() + 68.0),
                Align2::LEFT_CENTER,
                format!("{value}"),
                fonts::bold(26.0),
                theme.fg(),
            );
            if response.clicked() {
                picked_preset = Some((*preset).to_owned());
            }
        }

        // Left: quick filters card
        let left_rect = Rect::from_min_size(
            egui::pos2(left, content_top + section_top),
            Vec2::new(left_w, left_h),
        );
        widgets::fill_glass_rounded(&painter, left_rect, tokens::RADIUS_XL, theme.card());
        widgets::stroke_rounded(&painter, left_rect, tokens::RADIUS_XL, border, 1.0);
        painter.text(
            egui::pos2(left_rect.left() + 24.0, left_rect.top() + 24.0),
            Align2::LEFT_CENTER,
            "快捷筛选",
            fonts::bold(18.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left_rect.left() + 24.0, left_rect.top() + 48.0),
            Align2::LEFT_CENTER,
            "先定时间，再补模型和 LoRA 条件，最后一键回到图库继续看图。",
            fonts::regular(12.0),
            muted,
        );
        let mut clear_filters = false;
        if has_active {
            let clear_rect = Rect::from_min_size(
                egui::pos2(left_rect.right() - 24.0 - 88.0, left_rect.top() + 18.0),
                Vec2::new(88.0, 32.0),
            );
            if self.date_button(ctx, ui, clear_rect, "清空条件", false, "clear") {
                clear_filters = true;
            }
        }
        painter.text(
            egui::pos2(left_rect.left() + 24.0, left_rect.top() + 96.0),
            Align2::LEFT_CENTER,
            "时间范围",
            fonts::bold(12.5),
            theme.fg(),
        );
        let mut pill_x = left_rect.left() + 24.0;
        let mut picked_pill: Option<String> = None;
        for (value, label) in PRESETS {
            let w = match value {
                "last7" => 84.0,
                _ => 64.0,
            };
            let rect = Rect::from_min_size(
                egui::pos2(pill_x, left_rect.top() + 116.0),
                Vec2::new(w, 34.0),
            );
            let active = if value == "all" {
                self.date_preset.is_empty() || self.date_preset == "all"
            } else {
                self.date_preset == value
            };
            if self.date_pill(ctx, ui, rect, label, active, value) {
                picked_pill = Some(value.to_owned());
            }
            pill_x += w + 8.0;
        }
        painter.text(
            egui::pos2(left_rect.left() + 24.0, left_rect.top() + 176.0),
            Align2::LEFT_CENTER,
            "指定日期范围",
            fonts::bold(12.5),
            theme.fg(),
        );
        let input_gap = 12.0;
        let input_w = (left_w - 48.0 - input_gap) / 2.0;
        let start_rect = Rect::from_min_size(
            egui::pos2(left_rect.left() + 24.0, left_rect.top() + 196.0),
            Vec2::new(input_w, 42.0),
        );
        let end_rect = Rect::from_min_size(
            egui::pos2(start_rect.right() + input_gap, left_rect.top() + 196.0),
            Vec2::new(input_w, 42.0),
        );
        let start_changed = date_input(
            ui,
            start_rect,
            &mut self.date_start,
            "开始日期 YYYY-MM-DD",
            "start",
            &theme,
        );
        let end_changed = date_input(
            ui,
            end_rect,
            &mut self.date_end,
            "结束日期 YYYY-MM-DD",
            "end",
            &theme,
        );
        if start_changed || end_changed {
            self.date_preset =
                if self.date_start.trim().is_empty() && self.date_end.trim().is_empty() {
                    "all".to_owned()
                } else {
                    "custom".to_owned()
                };
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        painter.text(
            egui::pos2(left_rect.left() + 24.0, left_rect.top() + 254.0),
            Align2::LEFT_CENTER,
            "支持开始日期到结束日期，留空一侧也可以按单边范围筛选。",
            fonts::regular(11.0),
            muted,
        );
        let select_gap = 16.0;
        let select_w = (left_w - 48.0 - select_gap) / 2.0;
        painter.text(
            egui::pos2(left_rect.left() + 24.0, left_rect.top() + 286.0),
            Align2::LEFT_CENTER,
            "模型",
            fonts::bold(12.5),
            theme.fg(),
        );
        painter.text(
            egui::pos2(
                left_rect.left() + 24.0 + select_w + select_gap,
                left_rect.top() + 286.0,
            ),
            Align2::LEFT_CENTER,
            "LoRA",
            fonts::bold(12.5),
            theme.fg(),
        );
        let model_rect = Rect::from_min_size(
            egui::pos2(left_rect.left() + 24.0, left_rect.top() + 306.0),
            Vec2::new(select_w, 42.0),
        );
        let lora_rect = Rect::from_min_size(
            egui::pos2(model_rect.right() + select_gap, left_rect.top() + 306.0),
            Vec2::new(select_w, 42.0),
        );
        let model_selected = self.model_filter.clone();
        let model_options = std::mem::take(&mut self.model_options);
        let picked_model = self.searchable_select(
            ctx,
            ui,
            model_rect,
            "date-model",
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
        let lora_selected = self.lora_filter.clone();
        let lora_options = std::mem::take(&mut self.lora_options);
        let picked_lora = self.searchable_select(
            ctx,
            ui,
            lora_rect,
            "date-lora",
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

        // Right: recent dates card
        let right_rect = Rect::from_min_size(
            egui::pos2(left_rect.right() + gap, content_top + section_top),
            Vec2::new(right_w, right_h),
        );
        widgets::fill_glass_rounded(&painter, right_rect, tokens::RADIUS_XL, theme.card());
        widgets::stroke_rounded(&painter, right_rect, tokens::RADIUS_XL, border, 1.0);
        painter.text(
            egui::pos2(right_rect.left() + 24.0, right_rect.top() + 24.0),
            Align2::LEFT_CENTER,
            "最近活跃日期",
            fonts::bold(18.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(right_rect.left() + 24.0, right_rect.top() + 48.0),
            Align2::LEFT_CENTER,
            "点一下就能切到那一天的产出。",
            fonts::regular(12.0),
            muted,
        );
        painter.text(
            egui::pos2(right_rect.right() - 24.0, right_rect.top() + 24.0),
            Align2::RIGHT_CENTER,
            format!("日期图片：{}", summary.dated_total),
            fonts::regular(12.0),
            muted,
        );
        let mut picked_date: Option<String> = None;
        if chips.is_empty() {
            let empty_rect = Rect::from_min_size(
                egui::pos2(right_rect.left() + 24.0, right_rect.top() + 96.0),
                Vec2::new(right_w - 48.0, 64.0),
            );
            widgets::fill_glass_rounded(&painter, empty_rect, 12.0, theme.secondary());
            widgets::stroke_rounded(
                &painter,
                empty_rect,
                12.0,
                theme.tokens.input.to_color32(),
                1.0,
            );
            painter.text(
                empty_rect.center(),
                Align2::CENTER_CENTER,
                "还没有识别到日期目录图片。",
                fonts::regular(12.0),
                muted,
            );
        } else {
            for chip in &chips {
                let rect = Rect::from_min_size(
                    egui::pos2(right_rect.left() + chip.x, right_rect.top() + chip.y),
                    Vec2::new(chip.w, 34.0),
                );
                let response = ui.interact(
                    rect,
                    Id::unique(("date-chip", chip.date.as_str())),
                    Sense::click(),
                );
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                widgets::fill_rounded(&painter, rect, 17.0, theme.background());
                widgets::stroke_rounded(
                    &painter,
                    rect,
                    17.0,
                    if response.hovered() {
                        primary.gamma_multiply(0.6)
                    } else {
                        theme.tokens.input.to_color32()
                    },
                    1.0,
                );
                let date_galley =
                    painter.layout_no_wrap(chip.date.clone(), fonts::regular(12.0), theme.fg());
                let count_galley =
                    painter.layout_no_wrap(chip.count.to_string(), fonts::regular(12.0), muted);
                let total = date_galley.size().x + 8.0 + count_galley.size().x;
                let start_x = rect.center().x - total / 2.0;
                painter.galley(
                    egui::pos2(start_x, rect.center().y - date_galley.size().y / 2.0),
                    date_galley,
                    theme.fg(),
                );
                painter.galley(
                    egui::pos2(
                        start_x + total - count_galley.size().x,
                        rect.center().y - count_galley.size().y / 2.0,
                    ),
                    count_galley,
                    muted,
                );
                if response.clicked() {
                    picked_date = Some(chip.date.clone());
                }
            }
        }

        if let Some(preset) = picked_preset {
            self.date_preset = preset;
            self.date_start.clear();
            self.date_end.clear();
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        if let Some(preset) = picked_pill {
            self.date_preset = preset;
            if self.date_preset != "custom" {
                self.date_start.clear();
                self.date_end.clear();
            }
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        if let Some(date) = picked_date {
            self.date_start = date.clone();
            self.date_end = date;
            self.date_preset = "custom".to_owned();
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        if clear_filters {
            self.date_preset.clear();
            self.date_start.clear();
            self.date_end.clear();
            self.model_filter.clear();
            self.lora_filter.clear();
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
        if go_gallery {
            self.gate = GateScreen::Gallery;
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
        }
    }
}
