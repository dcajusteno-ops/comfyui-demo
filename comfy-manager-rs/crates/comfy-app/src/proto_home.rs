use egui::{Align2, Color32, Context, Id, Rect, Sense, Ui, Vec2};

use comfy_core::gallery::{sort_images, GalleryImage};
use comfy_core::statistics::StatisticsSummary;
use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::proto_common::cover_uv;
use crate::{format_size, mod_time_display, GateScreen, PrototypeApp};

const GREETINGS: [&str; 8] = [
    "欢迎回来，你的创作空间已经准备好了。",
    "今天也适合开工，灵感和作品都在等你。",
    "新的画面，新的惊喜，先挑一张开始吧。",
    "愿你今天出图顺利，每一张都更接近想要的感觉。",
    "工作台已经就绪，去看看最近的新作品吧。",
    "灵感补给完毕，现在就开始新的创作。",
    "先看几眼成果，再继续把灵感变成图像。",
    "今天的创作舞台已经亮灯，随时可以开始。",
];

pub(crate) fn pick_home_greeting() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    GREETINGS[(nanos % GREETINGS.len() as u128) as usize].to_owned()
}

fn format_storage_size(bytes: i64) -> String {
    if bytes <= 0 {
        return "0 B".to_owned();
    }
    let gb = bytes as f64 / 1_073_741_824.0;
    if gb >= 1.0 {
        format!("{gb:.2} GB")
    } else {
        format!("{:.2} MB", bytes as f64 / 1_048_576.0)
    }
}

fn paint_glass_card(
    painter: &egui::Painter,
    rect: Rect,
    fill: Color32,
    border: Color32,
    radius: f32,
) {
    widgets::fill_glass_rounded(painter, rect, radius, fill);
    widgets::stroke_rounded(painter, rect, radius, border, 1.0);
}

impl PrototypeApp {
    pub(crate) fn refresh_home(&mut self) {
        if !self.home_dirty && self.home_stats.is_some() {
            return;
        }
        let summary = comfy_core::statistics::compute_statistics(
            &self.all_items,
            &self.tags,
            &self.image_tags,
            "day",
        );
        self.home_stats = Some(summary);
        let mut list = self.all_items.clone();
        sort_images(&mut list, "time", "desc");
        list.truncate(15);
        self.home_recent = list;
        self.home_dirty = false;
    }

    #[allow(clippy::too_many_arguments)]
    fn home_button(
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
        let response = ui.interact(rect, Id::unique(("home-btn", id)), Sense::click());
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
        let radius = if primary { rect.height() / 2.0 } else { 14.0 };
        widgets::fill_rounded(&painter, rect, radius, fill);
        if let Some(border) = border {
            widgets::stroke_rounded(&painter, rect, radius, border, 1.0);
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

    pub(crate) fn open_home_lightbox(
        &mut self,
        ctx: &Context,
        recent: &[GalleryImage],
        rel_path: &str,
    ) {
        if recent.is_empty() {
            return;
        }
        let index = recent
            .iter()
            .position(|item| item.rel_path == rel_path)
            .unwrap_or(0);
        self.lightbox_items = recent.to_vec();
        self.lightbox_stack_index = 0;
        self.lightbox_index = index;
        self.lightbox_return = GateScreen::Home;
        self.preview = None;
        self.preview_request = None;
        self.gate = GateScreen::Lightbox;
        ctx.request_repaint();
    }

    fn navigate_home_gallery(&mut self, ctx: &Context) {
        self.favorites_only = false;
        self.active_tag_id.clear();
        self.model_filter.clear();
        self.lora_filter.clear();
        self.date_preset.clear();
        self.date_start.clear();
        self.date_end.clear();
        self.search_query.clear();
        self.last_search_applied.clear();
        self.page = 1;
        self.gallery_scroll = 0.0;
        self.gate = GateScreen::Gallery;
        self.refresh_page(ctx);
    }

    pub fn draw_home(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let theme = self.theme.clone();
        let bg = ui.painter().with_clip_rect(area);
        if !theme.has_wallpaper {
            bg.rect_filled(area, 0.0, theme.background());
        }

        let sidebar_rect =
            Rect::from_min_size(area.min, Vec2::new(self.sidebar_width(), area.height()));
        let main_rect = Rect::from_min_max(egui::pos2(sidebar_rect.right(), area.top()), area.max);
        self.draw_sidebar(ctx, ui, sidebar_rect, "工作台总览");

        self.refresh_home();
        let recent = self.home_recent.clone();
        let stats: StatisticsSummary = self.home_stats.clone().unwrap_or_default();
        if let Some(hero) = recent.first() {
            self.request_thumb(ctx, &hero.rel_path);
        }

        let painter = ui.painter().with_clip_rect(main_rect);
        let pad = 24.0;
        let left = main_rect.left() + pad;
        let right = main_rect.right() - pad;
        let content_w = right - left;
        let top = main_rect.top() + 18.0;

        painter.text(
            egui::pos2(left, top),
            Align2::LEFT_TOP,
            "工作台总览",
            fonts::bold(22.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left, top + 32.0),
            Align2::LEFT_TOP,
            &self.home_greeting,
            fonts::regular(12.0),
            theme.muted_fg(),
        );

        let btn_y = top + 4.0;
        let prompt_rect =
            Rect::from_min_size(egui::pos2(right - 112.0, btn_y), Vec2::new(112.0, 34.0));
        let stats_rect = Rect::from_min_size(
            egui::pos2(prompt_rect.left() - 8.0 - 104.0, btn_y),
            Vec2::new(104.0, 34.0),
        );
        let fav_rect = Rect::from_min_size(
            egui::pos2(stats_rect.left() - 8.0 - 96.0, btn_y),
            Vec2::new(96.0, 34.0),
        );
        let mut go_favorites = false;
        let mut go_statistics = false;
        if self.home_button(ctx, ui, fav_rect, "收藏夹", "Heart", false, "favorites") {
            go_favorites = true;
        }
        if self.home_button(
            ctx,
            ui,
            stats_rect,
            "数据视界",
            "BarChart3",
            false,
            "statistics",
        ) {
            go_statistics = true;
        }
        if self.home_button(
            ctx,
            ui,
            prompt_rect,
            "提示词助手",
            "MessageCircle",
            false,
            "prompt",
        ) {
            self.prompt_tools_open = !self.prompt_tools_open;
            self.prompt_tools_scroll = 0.0;
        }

        let strip_h = 203.0;
        let strip_top = main_rect.bottom() - 18.0 - strip_h;
        let middle_top = top + 64.0;
        let middle_bottom = strip_top - 16.0;
        let middle_h = (middle_bottom - middle_top).max(160.0);
        let gap = 24.0;
        let hero_w = ((content_w - gap) * 0.65).max(320.0);
        let hero_rect =
            Rect::from_min_size(egui::pos2(left, middle_top), Vec2::new(hero_w, middle_h));
        let rail_rect = Rect::from_min_max(
            egui::pos2(hero_rect.right() + gap, middle_top),
            egui::pos2(right, middle_bottom),
        );

        let mut open_rel: Option<String> = None;
        let mut go_archive = false;

        // Hero spotlight
        let hero_radius = tokens::RADIUS_XL;
        let hero_bg = theme.background();
        let hero_fill = Color32::from_rgba_unmultiplied(hero_bg.r(), hero_bg.g(), hero_bg.b(), 128);
        widgets::fill_rounded(&painter, hero_rect, hero_radius, hero_fill);
        if let Some(hero) = recent.first() {
            let hero_response = ui.interact(
                hero_rect,
                Id::unique(("home-hero", hero.rel_path.as_str())),
                Sense::click(),
            );
            if hero_response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let bg_alpha = if theme.is_dark() { 51 } else { 102 };
            let bg_tint = Color32::from_white_alpha(bg_alpha);
            if let Some(blur) = self.thumb_blurs.get(&hero.rel_path) {
                let uv = Rect::from_min_max(egui::pos2(0.05, 0.05), egui::pos2(0.95, 0.95));
                widgets::textured_rounded_quad(
                    &painter,
                    blur.id(),
                    hero_rect,
                    uv,
                    hero_radius,
                    bg_tint,
                );
            } else if let Some(handle) = self.thumbs.get(&hero.rel_path) {
                let id = handle.id();
                let size = handle.resolution_vec2();
                let uv = cover_uv(size, hero_rect.size());
                widgets::textured_rounded_quad(&painter, id, hero_rect, uv, hero_radius, bg_tint);
            }
            let fade_top = hero_rect.bottom() - hero_rect.height() * 0.55;
            let bg = theme.background();
            widgets::vertical_gradient_rounded_from(
                &painter,
                hero_rect,
                hero_radius,
                fade_top,
                Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), 0),
                Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), 238),
            );
            widgets::stroke_rounded(
                &painter,
                hero_rect,
                hero_radius,
                theme.border().gamma_multiply(0.8),
                1.0,
            );
            let image_area = Rect::from_min_max(
                egui::pos2(hero_rect.left() + 28.0, hero_rect.top() + 24.0),
                egui::pos2(hero_rect.right() - 28.0, hero_rect.bottom() - 112.0),
            );
            if let Some(handle) = self.thumbs.get(&hero.rel_path) {
                let id = handle.id();
                let tex = handle.resolution_vec2();
                let scale = (image_area.width() / tex.x.max(1.0))
                    .min(image_area.height() / tex.y.max(1.0))
                    .max(0.01);
                let size = tex * scale;
                let image_rect = Rect::from_center_size(image_area.center(), size);
                ui.scope_builder(egui::UiBuilder::new().max_rect(hero_rect), |image_ui| {
                    image_ui.set_clip_rect(hero_rect);
                    egui::Image::new((id, tex))
                        .fit_to_exact_size(size)
                        .corner_radius(8)
                        .paint_at(image_ui, image_rect);
                });
            } else {
                self.paint_icon(
                    ctx,
                    &painter,
                    "ImageIcon",
                    Rect::from_center_size(image_area.center(), Vec2::splat(44.0)),
                    theme.muted_fg(),
                );
            }

            let badge_rect = Rect::from_min_size(
                egui::pos2(hero_rect.left() + 28.0, hero_rect.bottom() - 108.0),
                Vec2::new(92.0, 24.0),
            );
            let primary = theme.primary();
            widgets::fill_rounded(
                &painter,
                badge_rect,
                12.0,
                Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 34),
            );
            self.paint_icon(
                ctx,
                &painter,
                "Sparkles",
                Rect::from_center_size(
                    egui::pos2(badge_rect.left() + 16.0, badge_rect.center().y),
                    Vec2::splat(12.0),
                ),
                primary,
            );
            painter.text(
                egui::pos2(badge_rect.left() + 26.0, badge_rect.center().y),
                Align2::LEFT_CENTER,
                "最新作品",
                fonts::bold(10.5),
                primary,
            );
            let detail_rect = Rect::from_min_size(
                egui::pos2(
                    hero_rect.right() - 28.0 - 116.0,
                    hero_rect.bottom() - 24.0 - 38.0,
                ),
                Vec2::new(116.0, 38.0),
            );
            let name_w = (detail_rect.left() - 14.0 - (hero_rect.left() + 28.0)).max(80.0);
            let name_galley =
                widgets::single_line(&painter, &hero.name, fonts::bold(20.0), theme.fg(), name_w);
            painter.galley(
                egui::pos2(hero_rect.left() + 28.0, hero_rect.bottom() - 78.0),
                name_galley,
                theme.fg(),
            );
            painter.text(
                egui::pos2(hero_rect.left() + 28.0, hero_rect.bottom() - 24.0),
                Align2::LEFT_CENTER,
                format!(
                    "{} / {}",
                    mod_time_display(&hero.mod_time),
                    format_size(hero.size)
                ),
                fonts::regular(11.5),
                theme.muted_fg(),
            );
            let detail_clicked = self.home_button(
                ctx,
                ui,
                detail_rect,
                "查看详情",
                "ArrowRight",
                true,
                "hero-detail",
            );
            if hero_response.clicked() || detail_clicked {
                open_rel = Some(hero.rel_path.clone());
            }
        } else {
            self.paint_icon(
                ctx,
                &painter,
                "ImageIcon",
                Rect::from_center_size(
                    hero_rect.center() - Vec2::new(0.0, 14.0),
                    Vec2::splat(48.0),
                ),
                theme.muted_fg(),
            );
            painter.text(
                egui::pos2(hero_rect.center().x, hero_rect.center().y + 26.0),
                Align2::CENTER_CENTER,
                "暂无图片，快去生成吧！",
                fonts::regular(13.0),
                theme.muted_fg(),
            );
        }

        // Right rail stats
        let rail_w = rail_rect.width();
        let card_gap = 12.0;
        let half_w = ((rail_w - card_gap) / 2.0).max(80.0);
        let card_h = 92.0;
        let today_rect = Rect::from_min_size(rail_rect.min, Vec2::new(half_w, card_h));
        let total_rect = Rect::from_min_size(
            egui::pos2(today_rect.right() + card_gap, rail_rect.top()),
            Vec2::new(half_w, card_h),
        );
        let storage_rect = Rect::from_min_size(
            egui::pos2(rail_rect.left(), today_rect.bottom() + card_gap),
            Vec2::new(rail_w, card_h),
        );
        let amber = if theme.is_dark() {
            Color32::from_rgb(251, 191, 36)
        } else {
            Color32::from_rgb(217, 119, 6)
        };
        paint_glass_card(
            &painter,
            today_rect,
            theme.card(),
            theme.border().gamma_multiply(0.8),
            tokens::RADIUS_XL,
        );
        painter.text(
            egui::pos2(today_rect.left() + 14.0, today_rect.top() + 22.0),
            Align2::LEFT_CENTER,
            "今日新增",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        self.paint_icon(
            ctx,
            &painter,
            "Sparkles",
            Rect::from_center_size(
                egui::pos2(today_rect.right() - 24.0, today_rect.top() + 22.0),
                Vec2::splat(15.0),
            ),
            amber,
        );
        painter.text(
            egui::pos2(today_rect.left() + 14.0, today_rect.top() + 54.0),
            Align2::LEFT_CENTER,
            format!("{}", stats.today_count),
            fonts::bold(22.0),
            amber,
        );

        paint_glass_card(
            &painter,
            total_rect,
            theme.card(),
            theme.border().gamma_multiply(0.8),
            tokens::RADIUS_XL,
        );
        painter.text(
            egui::pos2(total_rect.left() + 14.0, total_rect.top() + 22.0),
            Align2::LEFT_CENTER,
            "图片总数",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        painter.text(
            egui::pos2(total_rect.left() + 14.0, total_rect.top() + 54.0),
            Align2::LEFT_CENTER,
            format!("{}", stats.total_count),
            fonts::bold(22.0),
            theme.fg(),
        );

        paint_glass_card(
            &painter,
            storage_rect,
            theme.card(),
            theme.border().gamma_multiply(0.8),
            tokens::RADIUS_XL,
        );
        painter.text(
            egui::pos2(storage_rect.left() + 14.0, storage_rect.top() + 22.0),
            Align2::LEFT_CENTER,
            "存储占用",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        self.paint_icon(
            ctx,
            &painter,
            "HardDrive",
            Rect::from_center_size(
                egui::pos2(storage_rect.right() - 24.0, storage_rect.top() + 22.0),
                Vec2::splat(15.0),
            ),
            theme.muted_fg(),
        );
        painter.text(
            egui::pos2(storage_rect.left() + 14.0, storage_rect.top() + 54.0),
            Align2::LEFT_CENTER,
            format_storage_size(stats.total_size),
            fonts::bold(22.0),
            theme.fg(),
        );

        // Bottom recent strip
        painter.text(
            egui::pos2(left, strip_top + 12.0),
            Align2::LEFT_CENTER,
            "最近更新",
            fonts::bold(16.0),
            theme.fg(),
        );
        let all_rect =
            Rect::from_min_size(egui::pos2(right - 86.0, strip_top), Vec2::new(86.0, 26.0));
        let all_response = ui.interact(all_rect, Id::unique("home-view-all"), Sense::click());
        if all_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let all_color = if all_response.hovered() {
            theme.fg()
        } else {
            theme.muted_fg()
        };
        painter.text(
            egui::pos2(all_rect.left() + 4.0, all_rect.center().y),
            Align2::LEFT_CENTER,
            "查看全部",
            fonts::regular(11.5),
            all_color,
        );
        self.paint_icon(
            ctx,
            &painter,
            "ArrowRight",
            Rect::from_center_size(
                egui::pos2(all_rect.right() - 10.0, all_rect.center().y),
                Vec2::splat(12.0),
            ),
            all_color,
        );
        if all_response.clicked() {
            go_archive = true;
        }

        let strip_rect = Rect::from_min_max(
            egui::pos2(left, strip_top + 34.0),
            egui::pos2(right, strip_top + 34.0 + 165.0),
        );
        let card_w = 132.0;
        let card_h = 165.0;
        let card_gap = 12.0;
        let strip_items: Vec<GalleryImage> = recent.iter().skip(1).take(14).cloned().collect();
        let content_w_strip = (strip_items.len() as f32 + 1.0) * (card_w + card_gap) - card_gap;
        let max_scroll = (content_w_strip - strip_rect.width()).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if strip_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.home_scroll = (self.home_scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        self.home_scroll = self.home_scroll.clamp(0.0, max_scroll);
        let strip_painter = ui.painter().with_clip_rect(strip_rect);
        for (index, item) in strip_items.iter().enumerate() {
            let card_rect = Rect::from_min_size(
                egui::pos2(
                    strip_rect.left() + index as f32 * (card_w + card_gap) - self.home_scroll,
                    strip_rect.top(),
                ),
                Vec2::new(card_w, card_h),
            );
            if card_rect.right() < strip_rect.left() - 4.0
                || card_rect.left() > strip_rect.right() + 4.0
            {
                continue;
            }
            self.request_thumb(ctx, &item.rel_path);
            let response = ui.interact(
                card_rect,
                Id::unique(("home-recent", item.rel_path.as_str())),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            widgets::fill_rounded(&strip_painter, card_rect, 12.0, theme.muted());
            if let Some(handle) = self.thumbs.get(&item.rel_path) {
                let id = handle.id();
                let size = handle.resolution_vec2();
                let uv = cover_uv(size, card_rect.size());
                ui.scope_builder(egui::UiBuilder::new().max_rect(card_rect), |image_ui| {
                    image_ui.set_clip_rect(strip_rect);
                    egui::Image::new((id, size))
                        .uv(uv)
                        .corner_radius(12)
                        .fit_to_exact_size(card_rect.size())
                        .paint_at(image_ui, card_rect);
                });
            } else {
                self.paint_icon(
                    ctx,
                    &strip_painter,
                    "ImageIcon",
                    Rect::from_center_size(card_rect.center(), Vec2::splat(28.0)),
                    theme.muted_fg(),
                );
            }
            if response.hovered() {
                widgets::fill_rounded(
                    &strip_painter,
                    card_rect,
                    12.0,
                    Color32::from_black_alpha(70),
                );
                self.paint_icon(
                    ctx,
                    &strip_painter,
                    "Maximize2",
                    Rect::from_center_size(card_rect.center(), Vec2::splat(24.0)),
                    Color32::from_white_alpha(220),
                );
            }
            widgets::stroke_rounded(
                &strip_painter,
                card_rect,
                12.0,
                if response.hovered() {
                    theme.primary()
                } else {
                    theme.border().gamma_multiply(0.8)
                },
                1.0,
            );
            if response.clicked() {
                open_rel = Some(item.rel_path.clone());
            }
        }
        let more_rect = Rect::from_min_size(
            egui::pos2(
                strip_rect.left() + strip_items.len() as f32 * (card_w + card_gap)
                    - self.home_scroll,
                strip_rect.top(),
            ),
            Vec2::new(card_w, card_h),
        );
        if more_rect.right() >= strip_rect.left() - 4.0
            && more_rect.left() <= strip_rect.right() + 4.0
        {
            let response = ui.interact(more_rect, Id::unique("home-more"), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            widgets::fill_rounded(
                &strip_painter,
                more_rect,
                12.0,
                if response.hovered() {
                    theme.accent()
                } else {
                    theme.secondary()
                },
            );
            widgets::stroke_rounded(
                &strip_painter,
                more_rect,
                12.0,
                theme.tokens.input.to_color32(),
                1.0,
            );
            let circle = Rect::from_center_size(
                egui::pos2(more_rect.center().x, more_rect.center().y - 12.0),
                Vec2::splat(34.0),
            );
            widgets::fill_rounded(&strip_painter, circle, 17.0, theme.muted());
            self.paint_icon(
                ctx,
                &strip_painter,
                "ArrowRight",
                Rect::from_center_size(circle.center(), Vec2::splat(16.0)),
                theme.fg(),
            );
            strip_painter.text(
                egui::pos2(more_rect.center().x, more_rect.center().y + 28.0),
                Align2::CENTER_CENTER,
                "查看更多",
                fonts::regular(11.5),
                theme.muted_fg(),
            );
            if response.clicked() {
                go_archive = true;
            }
        }
        if max_scroll > 0.0 {
            let arrow_y = strip_rect.center().y;
            let left_arrow = Rect::from_center_size(
                egui::pos2(strip_rect.left() + 18.0, arrow_y),
                Vec2::splat(32.0),
            );
            let right_arrow = Rect::from_center_size(
                egui::pos2(strip_rect.right() - 18.0, arrow_y),
                Vec2::splat(32.0),
            );
            for (rect, icon, id, delta) in [
                (left_arrow, "ChevronLeft", "home-scroll-left", -1.0),
                (right_arrow, "ChevronRight", "home-scroll-right", 1.0),
            ] {
                let response = ui.interact(rect, Id::unique(id), Sense::click());
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                widgets::fill_rounded(&strip_painter, rect, 16.0, theme.card());
                widgets::stroke_rounded(
                    &strip_painter,
                    rect,
                    16.0,
                    theme.border().gamma_multiply(0.8),
                    1.0,
                );
                self.paint_icon(
                    ctx,
                    &strip_painter,
                    icon,
                    Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
                    theme.fg(),
                );
                if response.clicked() {
                    self.home_scroll = (self.home_scroll + delta * (card_w + card_gap) * 2.0)
                        .clamp(0.0, max_scroll);
                }
            }
        }

        if go_favorites {
            self.favorites_only = true;
            self.active_tag_id.clear();
            self.model_filter.clear();
            self.lora_filter.clear();
            self.date_preset.clear();
            self.date_start.clear();
            self.date_end.clear();
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.gate = GateScreen::Gallery;
            self.refresh_page(ctx);
        }
        if go_statistics {
            self.gate = GateScreen::Statistics;
            self.stats_dirty = true;
        }
        if go_archive {
            self.navigate_home_gallery(ctx);
        }
        if let Some(rel_path) = open_rel {
            self.open_home_lightbox(ctx, &recent, &rel_path);
        }
        if self.prompt_tools_open {
            self.draw_prompt_tools_popup(ctx, ui, prompt_rect, &theme);
        }
    }
}
