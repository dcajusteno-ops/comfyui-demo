use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::statistics::compute_statistics;
use comfy_ui::theme::Theme;
use comfy_ui::{fonts, widgets};

use crate::proto_appearance::{
    appearance_input, appearance_multiline, fit_label, profile_initials, start_page_label,
};
use crate::proto_common::cover_uv;
use crate::{GateScreen, PrototypeApp};

const START_PAGE_OPTIONS: [(&str, &str); 7] = [
    ("dashboard", "工作台总览"),
    ("date-workbench", "日期产出"),
    ("statistics", "数据视界"),
    ("profile", "个人中心"),
    ("favorites", "收藏夹"),
    ("documentation", "使用文档"),
    ("output", "默认目录"),
];

fn start_page_value(label: &str) -> &'static str {
    START_PAGE_OPTIONS
        .iter()
        .find(|(_, option_label)| *option_label == label)
        .map(|(value, _)| *value)
        .unwrap_or("dashboard")
}

fn profile_format_size(bytes: i64) -> String {
    if bytes <= 0 {
        return "0 B".to_owned();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut index = 0usize;
    while size >= 1024.0 && index < units.len() - 1 {
        size /= 1024.0;
        index += 1;
    }
    if index == 0 {
        format!("{size:.0} {}", units[index])
    } else {
        format!("{size:.1} {}", units[index])
    }
}

impl PrototypeApp {
    fn profile_card(&self, painter: &egui::Painter, rect: Rect, theme: &Theme) {
        widgets::fill_glass_rounded(painter, rect, 16.0, theme.card());
        widgets::stroke_rounded(painter, rect, 16.0, theme.border(), 1.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn profile_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        icon: &str,
        label: &str,
        primary: bool,
        enabled: bool,
        id: &str,
        theme: &Theme,
    ) -> bool {
        let response = ui.interact(
            rect,
            Id::unique(("profile-btn", id)),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let hovered = enabled && response.hovered();
        if hovered {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let (bg, fg, border) = if !enabled {
            (
                theme.secondary().gamma_multiply(0.55),
                theme.muted_fg().gamma_multiply(0.7),
                theme.tokens.input.to_color32().gamma_multiply(0.5),
            )
        } else if primary {
            (
                if hovered {
                    theme.primary().gamma_multiply(0.92)
                } else {
                    theme.primary()
                },
                theme.primary_fg(),
                theme.primary(),
            )
        } else {
            (
                if hovered {
                    theme.accent()
                } else {
                    theme.background()
                },
                theme.fg(),
                theme.tokens.input.to_color32(),
            )
        };
        widgets::fill_rounded(painter, rect, 12.0, bg);
        widgets::stroke_rounded(painter, rect, 12.0, border, 1.0);
        let text_galley = painter.layout_no_wrap(label.to_owned(), fonts::bold(12.5), fg);
        let content_w = 16.0 + 6.0 + text_galley.size().x;
        let start_x = rect.center().x - content_w / 2.0;
        self.paint_icon(
            ctx,
            painter,
            icon,
            Rect::from_center_size(
                egui::pos2(start_x + 8.0, rect.center().y),
                Vec2::splat(16.0),
            ),
            fg,
        );
        painter.galley(
            egui::pos2(
                start_x + 16.0 + 6.0,
                rect.center().y - text_galley.size().y / 2.0,
            ),
            text_galley,
            fg,
        );
        enabled && response.clicked()
    }

    #[allow(clippy::too_many_arguments)]
    fn profile_chip(
        &mut self,
        ctx: &Context,
        painter: &egui::Painter,
        x: f32,
        y: f32,
        icon: &str,
        text: &str,
        theme: &Theme,
    ) -> f32 {
        let galley =
            painter.layout_no_wrap(text.to_owned(), fonts::regular(12.0), theme.muted_fg());
        let width = 12.0 + 14.0 + 6.0 + galley.size().x + 12.0;
        let rect = Rect::from_min_size(egui::pos2(x, y), Vec2::new(width, 28.0));
        widgets::fill_rounded(painter, rect, 14.0, theme.background());
        widgets::stroke_rounded(painter, rect, 14.0, theme.border(), 1.0);
        self.paint_icon(
            ctx,
            painter,
            icon,
            Rect::from_center_size(
                egui::pos2(rect.left() + 12.0 + 7.0, rect.center().y),
                Vec2::splat(14.0),
            ),
            theme.muted_fg(),
        );
        painter.galley(
            egui::pos2(
                rect.left() + 12.0 + 14.0 + 6.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            theme.muted_fg(),
        );
        width
    }

    pub fn draw_profile_center(&mut self, ctx: &Context, ui: &mut Ui, content: Rect) {
        let theme = self.theme.clone();
        let sidebar_rect = Rect::from_min_size(
            content.min,
            Vec2::new(self.sidebar_width(), content.height()),
        );
        let main_rect =
            Rect::from_min_max(egui::pos2(sidebar_rect.right(), content.top()), content.max);
        self.draw_sidebar(ctx, ui, sidebar_rect, "个人中心");
        let painter = ui.painter().with_clip_rect(main_rect);
        if !theme.has_wallpaper {
            painter.rect_filled(main_rect, 0.0, theme.background());
        }

        if let Some(pointer) = ctx.pointer_hover_pos() {
            if main_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.profile_scroll =
                        (self.profile_scroll - delta).clamp(0.0, self.profile_max_scroll);
                }
            }
        }
        self.profile_scroll = self.profile_scroll.clamp(0.0, self.profile_max_scroll);
        let scroll = self.profile_scroll;

        let page_w = (main_rect.width() - 48.0).clamp(320.0, 1280.0);
        let page_left = main_rect.left() + (main_rect.width() - page_w) / 2.0;
        let page_right = page_left + page_w;
        let mut y = main_rect.top() + 32.0 - scroll;

        if self.profile_summary_cache.is_none() {
            let summary =
                compute_statistics(&self.all_items, &self.tags, &self.image_tags, "month");
            self.profile_summary_cache = Some(summary);
        }
        let month_key = chrono::Local::now().format("%Y-%m").to_string();
        let (month_count, today_count, total_count, total_size) = {
            let summary = self
                .profile_summary_cache
                .as_ref()
                .expect("profile summary cache");
            (
                summary.by_date.get(&month_key).copied().unwrap_or(0),
                summary.today_count,
                summary.total_count,
                summary.total_size,
            )
        };
        let favorite_count = self.favorites.len();
        let tag_count = self.tags.len();
        let shortcut_count = self
            .shortcut_settings
            .bindings
            .iter()
            .filter(|binding| !binding.accelerator.trim().is_empty())
            .count();
        let daily_goal = self.profile.daily_goal.max(1);
        let ratio = (today_count as f32 / daily_goal as f32).clamp(0.0, 1.0);
        let completion_label = if today_count >= daily_goal as usize {
            format!(
                "今天已完成目标，多出 {} 张",
                today_count - daily_goal as usize
            )
        } else {
            format!("距离今日目标还差 {} 张", daily_goal as usize - today_count)
        };
        let start_label = start_page_label(&self.profile.preferred_start_page);
        let dirty = self.profile != self.profile_saved;

        let two_col = page_w >= 1100.0;
        let right_w = 340.0;
        let left_w = if two_col {
            page_w - right_w - 24.0
        } else {
            page_w
        };
        let hero_h: f32 = 344.0;
        let image_card_h: f32 = 460.0;
        let top_h = if two_col {
            hero_h.max(image_card_h)
        } else {
            hero_h + 24.0 + image_card_h
        };

        let hero = Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(left_w, hero_h));
        self.profile_card(&painter, hero, &theme);
        let avatar_rect = Rect::from_min_size(
            egui::pos2(hero.left() + 32.0, hero.top() + 32.0),
            Vec2::splat(96.0),
        );
        widgets::fill_rounded(&painter, avatar_rect, 16.0, theme.muted());
        if let Some(handle) = self.profile_avatar_texture.clone() {
            let uv = cover_uv(handle.resolution_vec2(), avatar_rect.size());
            ui.painter().with_clip_rect(avatar_rect).image(
                handle.id(),
                avatar_rect,
                uv,
                Color32::WHITE,
            );
        } else {
            painter.text(
                avatar_rect.center(),
                Align2::CENTER_CENTER,
                profile_initials(&self.profile.display_name),
                fonts::bold(30.0),
                theme.fg(),
            );
        }
        widgets::stroke_rounded(&painter, avatar_rect, 16.0, theme.border(), 1.0);
        let text_x = avatar_rect.right() + 20.0;
        let badge_rect =
            Rect::from_min_size(egui::pos2(text_x, hero.top() + 32.0), Vec2::new(72.0, 24.0));
        widgets::fill_rounded(&painter, badge_rect, 12.0, theme.background());
        widgets::stroke_rounded(&painter, badge_rect, 12.0, theme.border(), 1.0);
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            "个人中心",
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        let name_galley = widgets::single_line(
            &painter,
            &self.profile.display_name,
            fonts::bold(30.0),
            theme.fg(),
            (hero.width() - 64.0 - 280.0 - 24.0 - 116.0).max(120.0),
        );
        painter.galley(
            egui::pos2(text_x, hero.top() + 64.0),
            name_galley,
            theme.fg(),
        );
        painter.text(
            egui::pos2(text_x, hero.top() + 106.0),
            Align2::LEFT_CENTER,
            &self.profile.headline,
            fonts::regular(14.0),
            theme.muted_fg(),
        );
        let bio_w = (hero.width() - 64.0 - 280.0 - 24.0).max(200.0);
        let bio = widgets::wrapped_lh(
            &painter,
            &self.profile.bio,
            fonts::regular(14.0),
            theme.muted_fg(),
            bio_w,
            3,
            28.0,
        );
        painter.galley(
            egui::pos2(hero.left() + 32.0, hero.top() + 148.0),
            bio,
            theme.muted_fg(),
        );
        let mut chip_x = hero.left() + 32.0;
        let chip_y = hero.top() + 240.0;
        let location_text = if self.profile.location.trim().is_empty() {
            "未设置所在地".to_owned()
        } else {
            self.profile.location.clone()
        };
        for (icon, text) in [
            ("MapPin", location_text),
            ("Target", format!("日目标 {daily_goal} 张")),
            ("LayoutDashboard", format!("默认进入 {start_label}")),
        ] {
            let width = self.profile_chip(ctx, &painter, chip_x, chip_y, icon, &text, &theme);
            chip_x += width + 8.0;
            if chip_x > hero.right() - 32.0 - 280.0 - 24.0 {
                break;
            }
        }

        let side_x = hero.right() - 32.0 - 280.0;
        let completion = Rect::from_min_size(
            egui::pos2(side_x, hero.top() + 32.0),
            Vec2::new(280.0, 132.0),
        );
        widgets::fill_rounded(&painter, completion, 16.0, theme.background());
        widgets::stroke_rounded(&painter, completion, 16.0, theme.border(), 1.0);
        painter.text(
            egui::pos2(completion.left() + 20.0, completion.top() + 22.0),
            Align2::LEFT_CENTER,
            "今日完成度",
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        painter.text(
            egui::pos2(completion.left() + 20.0, completion.top() + 54.0),
            Align2::LEFT_CENTER,
            format!("{:.0}%", ratio * 100.0),
            fonts::bold(36.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(completion.left() + 20.0, completion.top() + 84.0),
            Align2::LEFT_CENTER,
            format!("{today_count}/{daily_goal}"),
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        let bar = Rect::from_min_size(
            egui::pos2(completion.left() + 20.0, completion.top() + 96.0),
            Vec2::new(240.0, 8.0),
        );
        widgets::fill_rounded(&painter, bar, 4.0, theme.muted());
        if ratio > 0.0 {
            widgets::fill_rounded(
                &painter,
                Rect::from_min_size(bar.min, Vec2::new(bar.width() * ratio, bar.height())),
                4.0,
                theme.fg(),
            );
        }
        painter.text(
            egui::pos2(completion.left() + 20.0, completion.top() + 118.0),
            Align2::LEFT_CENTER,
            completion_label,
            fonts::regular(11.0),
            theme.muted_fg(),
        );

        let resources = Rect::from_min_size(
            egui::pos2(side_x, hero.top() + 180.0),
            Vec2::new(280.0, 132.0),
        );
        widgets::fill_rounded(&painter, resources, 16.0, theme.background());
        widgets::stroke_rounded(&painter, resources, 16.0, theme.border(), 1.0);
        painter.text(
            egui::pos2(resources.left() + 20.0, resources.top() + 22.0),
            Align2::LEFT_CENTER,
            "资源概览",
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        for (index, (label, value)) in [
            ("总作品", total_count.to_string()),
            ("占用空间", profile_format_size(total_size)),
            ("已启用快捷键", shortcut_count.to_string()),
        ]
        .into_iter()
        .enumerate()
        {
            let row_y = resources.top() + 50.0 + index as f32 * 28.0;
            painter.text(
                egui::pos2(resources.left() + 20.0, row_y),
                Align2::LEFT_CENTER,
                label,
                fonts::regular(13.0),
                theme.muted_fg(),
            );
            painter.text(
                egui::pos2(resources.right() - 20.0, row_y),
                Align2::RIGHT_CENTER,
                value,
                fonts::bold(17.0),
                theme.fg(),
            );
        }

        let image_card = if two_col {
            Rect::from_min_size(
                egui::pos2(page_right - right_w, y),
                Vec2::new(right_w, image_card_h),
            )
        } else {
            Rect::from_min_size(
                egui::pos2(page_left, y + hero_h + 24.0),
                Vec2::new(page_w, image_card_h),
            )
        };
        self.profile_card(&painter, image_card, &theme);
        painter.text(
            egui::pos2(image_card.left() + 24.0, image_card.top() + 30.0),
            Align2::LEFT_CENTER,
            "图片卡片",
            fonts::bold(18.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(image_card.left() + 24.0, image_card.top() + 54.0),
            Align2::LEFT_CENTER,
            "只保留 1 张，上传新图会自动覆盖旧图。",
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        let preview_w = image_card.width() - 48.0;
        let preview_h = preview_w * 0.75;
        let preview = Rect::from_min_size(
            egui::pos2(image_card.left() + 24.0, image_card.top() + 80.0),
            Vec2::new(preview_w, preview_h),
        );
        widgets::fill_rounded(&painter, preview, 16.0, theme.muted().gamma_multiply(0.5));
        if let Some(handle) = self.profile_avatar_texture.clone() {
            let uv = cover_uv(handle.resolution_vec2(), preview.size());
            ui.painter()
                .with_clip_rect(preview)
                .image(handle.id(), preview, uv, Color32::WHITE);
        } else {
            self.paint_icon(
                ctx,
                &painter,
                "ImageIcon",
                Rect::from_center_size(
                    egui::pos2(preview.center().x, preview.center().y - 16.0),
                    Vec2::splat(24.0),
                ),
                theme.muted_fg(),
            );
            painter.text(
                egui::pos2(preview.center().x, preview.center().y + 16.0),
                Align2::CENTER_CENTER,
                "还没有上传个人中心图片",
                fonts::regular(13.0),
                theme.muted_fg(),
            );
        }
        widgets::stroke_rounded(&painter, preview, 16.0, theme.border(), 1.0);
        let upload_rect = Rect::from_min_size(
            egui::pos2(image_card.left() + 24.0, preview.bottom() + 16.0),
            Vec2::new(preview_w, 44.0),
        );
        if self.profile_button(
            ctx,
            ui,
            &painter,
            upload_rect,
            "Camera",
            if self.profile.image_path.is_empty() {
                "上传图片"
            } else {
                "更换图片"
            },
            true,
            true,
            "profile-upload",
            &theme,
        ) {
            self.select_profile_image_now(ctx);
        }
        let clear_rect = Rect::from_min_size(
            egui::pos2(image_card.left() + 24.0, upload_rect.bottom() + 8.0),
            Vec2::new(preview_w, 44.0),
        );
        if self.profile_button(
            ctx,
            ui,
            &painter,
            clear_rect,
            "Trash2",
            "清除当前图片",
            false,
            !self.profile.image_path.is_empty(),
            "profile-clear",
            &theme,
        ) {
            self.clear_profile_image_now(ctx);
        }

        y += top_h + 24.0;

        let stat_cards = [
            ("今日出图", today_count.to_string(), "Zap"),
            ("本月产出", month_count.to_string(), "Target"),
            ("总作品数", total_count.to_string(), "BarChart3"),
            ("收藏分组", favorite_count.to_string(), "Heart"),
            ("标签数量", tag_count.to_string(), "Tag"),
            (
                "已启用快捷键",
                shortcut_count.to_string(),
                "LayoutDashboard",
            ),
        ];
        let stat_cols = if page_w >= 900.0 { 3 } else { 2 };
        let stat_gap = 16.0;
        let stat_w = (page_w - stat_gap * (stat_cols as f32 - 1.0)) / stat_cols as f32;
        let stat_h = 120.0;
        for (index, (title, value, icon)) in stat_cards.iter().enumerate() {
            let col = index % stat_cols;
            let row = index / stat_cols;
            let rect = Rect::from_min_size(
                egui::pos2(
                    page_left + col as f32 * (stat_w + stat_gap),
                    y + row as f32 * (stat_h + stat_gap),
                ),
                Vec2::new(stat_w, stat_h),
            );
            self.profile_card(&painter, rect, &theme);
            painter.text(
                egui::pos2(rect.left() + 20.0, rect.top() + 26.0),
                Align2::LEFT_CENTER,
                *title,
                fonts::regular(13.0),
                theme.muted_fg(),
            );
            painter.text(
                egui::pos2(rect.left() + 20.0, rect.top() + 62.0),
                Align2::LEFT_CENTER,
                value,
                fonts::bold(30.0),
                theme.fg(),
            );
            self.paint_icon(
                ctx,
                &painter,
                icon,
                Rect::from_center_size(
                    egui::pos2(rect.right() - 30.0, rect.top() + 30.0),
                    Vec2::splat(20.0),
                ),
                theme.muted_fg(),
            );
        }
        let stat_rows = stat_cards.len().div_ceil(stat_cols);
        y += stat_rows as f32 * stat_h + (stat_rows.saturating_sub(1)) as f32 * stat_gap + 24.0;

        let edit_w = if two_col {
            page_w - 320.0 - 24.0
        } else {
            page_w
        };
        let edit_h = 708.0;
        let edit_card = Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(edit_w, edit_h));
        self.profile_card(&painter, edit_card, &theme);
        painter.text(
            egui::pos2(edit_card.left() + 24.0, edit_card.top() + 32.0),
            Align2::LEFT_CENTER,
            "编辑资料",
            fonts::bold(18.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(edit_card.left() + 24.0, edit_card.top() + 56.0),
            Align2::LEFT_CENTER,
            "把常用资料集中放在一个地方，保持页面轻一点、操作顺一点。",
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        let inner_x = edit_card.left() + 24.0;
        let inner_w = edit_card.width() - 48.0;
        let mut fy = edit_card.top() + 88.0;
        let field_label = |painter: &egui::Painter, x: f32, y: f32, text: &str| {
            painter.text(
                egui::pos2(x, y),
                Align2::LEFT_CENTER,
                text,
                fonts::bold(12.0),
                theme.fg(),
            );
        };
        let col_w = (inner_w - 24.0) / 2.0;
        field_label(&painter, inner_x, fy + 8.0, "昵称");
        field_label(&painter, inner_x + col_w + 24.0, fy + 8.0, "所在地");
        let name_rect = Rect::from_min_size(egui::pos2(inner_x, fy + 20.0), Vec2::new(col_w, 44.0));
        let location_rect = Rect::from_min_size(
            egui::pos2(inner_x + col_w + 24.0, fy + 20.0),
            Vec2::new(col_w, 44.0),
        );
        if main_rect.intersects(name_rect) {
            appearance_input(
                ui,
                name_rect,
                &mut self.profile.display_name,
                "例如：秋玖 / Studio Q",
                "profile-name",
                &theme,
                Some(24),
            );
        }
        if main_rect.intersects(location_rect) {
            appearance_input(
                ui,
                location_rect,
                &mut self.profile.location,
                "例如：上海 / Remote",
                "profile-location",
                &theme,
                Some(24),
            );
        }
        fy += 94.0;

        field_label(&painter, inner_x, fy + 8.0, "一句话简介");
        let headline_rect =
            Rect::from_min_size(egui::pos2(inner_x, fy + 20.0), Vec2::new(inner_w, 44.0));
        if main_rect.intersects(headline_rect) {
            appearance_input(
                ui,
                headline_rect,
                &mut self.profile.headline,
                "写一句你希望首页看到的话",
                "profile-headline",
                &theme,
                Some(60),
            );
        }
        fy += 94.0;

        field_label(&painter, inner_x, fy + 8.0, "个人说明");
        let bio_rect =
            Rect::from_min_size(egui::pos2(inner_x, fy + 20.0), Vec2::new(inner_w, 132.0));
        if main_rect.intersects(bio_rect) {
            appearance_multiline(
                ui,
                bio_rect,
                &mut self.profile.bio,
                "写一点你的工作流偏好、创作方向，或者你希望这套图库怎么服务你。",
                "profile-bio",
                &theme,
                Some(180),
            );
        }
        fy += 176.0;

        let goal_w = 220.0;
        let website_col_w = inner_w - goal_w - 24.0;
        field_label(&painter, inner_x, fy + 8.0, "主页 / 链接");
        field_label(
            &painter,
            inner_x + website_col_w + 24.0,
            fy + 8.0,
            "每日目标",
        );
        let copy_w = 80.0;
        let website_rect = Rect::from_min_size(
            egui::pos2(inner_x, fy + 20.0),
            Vec2::new(website_col_w - 8.0 - copy_w, 44.0),
        );
        let copy_rect = Rect::from_min_size(
            egui::pos2(website_rect.right() + 8.0, fy + 20.0),
            Vec2::new(copy_w, 44.0),
        );
        let goal_rect = Rect::from_min_size(
            egui::pos2(inner_x + website_col_w + 24.0, fy + 20.0),
            Vec2::new(goal_w, 44.0),
        );
        if main_rect.intersects(website_rect) {
            appearance_input(
                ui,
                website_rect,
                &mut self.profile.website,
                "https://example.com 或社媒主页",
                "profile-website",
                &theme,
                Some(120),
            );
        }
        if self.profile_button(
            ctx,
            ui,
            &painter,
            copy_rect,
            "Copy",
            "复制",
            false,
            !self.profile.website.trim().is_empty(),
            "profile-copy-website",
            &theme,
        ) {
            self.copy_profile_website(ctx);
        }
        if main_rect.intersects(goal_rect) {
            let changed = appearance_input(
                ui,
                goal_rect,
                &mut self.profile_goal_draft,
                "1 - 999",
                "profile-goal",
                &theme,
                Some(3),
            );
            if changed {
                let parsed = self
                    .profile_goal_draft
                    .trim()
                    .parse::<i64>()
                    .unwrap_or(self.profile.daily_goal)
                    .clamp(1, 999);
                self.profile.daily_goal = parsed;
            }
        }
        fy += 94.0;

        field_label(&painter, inner_x, fy + 8.0, "默认进入页");
        let select_rect =
            Rect::from_min_size(egui::pos2(inner_x, fy + 20.0), Vec2::new(320.0, 44.0));
        let option_labels: Vec<String> = START_PAGE_OPTIONS
            .iter()
            .map(|(_, label)| (*label).to_owned())
            .collect();
        if let Some(selected) = self.searchable_select(
            ctx,
            ui,
            select_rect,
            "profile-start-page",
            start_label,
            "选择默认进入页",
            &option_labels,
            false,
            "",
        ) {
            self.profile.preferred_start_page = start_page_value(&selected).to_owned();
        }
        fy += 94.0;

        painter.line_segment(
            [egui::pos2(inner_x, fy), egui::pos2(inner_x + inner_w, fy)],
            Stroke::new(1.0, theme.border()),
        );
        let save_rect = Rect::from_min_size(egui::pos2(inner_x, fy + 12.0), Vec2::new(124.0, 44.0));
        let reset_rect = Rect::from_min_size(
            egui::pos2(save_rect.right() + 12.0, fy + 12.0),
            Vec2::new(140.0, 44.0),
        );
        if self.profile_button(
            ctx,
            ui,
            &painter,
            save_rect,
            "Save",
            "保存资料",
            true,
            dirty,
            "profile-save",
            &theme,
        ) {
            self.save_profile_now(ctx);
        }
        if self.profile_button(
            ctx,
            ui,
            &painter,
            reset_rect,
            "RotateCcw",
            "恢复上次保存",
            false,
            dirty,
            "profile-reset",
            &theme,
        ) {
            self.reset_profile_draft();
        }
        painter.text(
            egui::pos2(reset_rect.right() + 16.0, reset_rect.center().y),
            Align2::LEFT_CENTER,
            if dirty {
                "你有未保存的修改。"
            } else {
                "资料已与本地配置同步。"
            },
            fonts::regular(12.0),
            theme.muted_fg(),
        );

        let side_w = if two_col { 320.0 } else { page_w };
        let side_x = if two_col {
            page_right - side_w
        } else {
            page_left
        };
        let mut side_y = if two_col { y } else { y + edit_h + 24.0 };

        let appearance_h = 232.0;
        let appearance =
            Rect::from_min_size(egui::pos2(side_x, side_y), Vec2::new(side_w, appearance_h));
        self.profile_card(&painter, appearance, &theme);
        painter.text(
            egui::pos2(appearance.left() + 24.0, appearance.top() + 30.0),
            Align2::LEFT_CENTER,
            "外观与偏好",
            fonts::bold(18.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(appearance.left() + 24.0, appearance.top() + 54.0),
            Align2::LEFT_CENTER,
            "保持简约，不做多余的渐变和装饰。",
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        let row_x = appearance.left() + 20.0;
        let row_w = appearance.width() - 40.0;
        let theme_row = Rect::from_min_size(
            egui::pos2(row_x, appearance.top() + 76.0),
            Vec2::new(row_w, 64.0),
        );
        let theme_response =
            ui.interact(theme_row, Id::unique("profile-theme-row"), Sense::click());
        if theme_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            widgets::fill_rounded(&painter, theme_row, 12.0, theme.accent());
        }
        widgets::fill_rounded(&painter, theme_row, 12.0, theme.background());
        widgets::stroke_rounded(&painter, theme_row, 12.0, theme.border(), 1.0);
        painter.text(
            egui::pos2(theme_row.left() + 16.0, theme_row.top() + 22.0),
            Align2::LEFT_CENTER,
            "界面主题",
            fonts::bold(14.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(theme_row.left() + 16.0, theme_row.top() + 44.0),
            Align2::LEFT_CENTER,
            if theme.is_dark() {
                "当前为 深色模式，点击即可切换。"
            } else {
                "当前为 浅色模式，点击即可切换。"
            },
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        self.paint_icon(
            ctx,
            &painter,
            if theme.is_dark() { "Moon" } else { "Sun" },
            Rect::from_center_size(
                egui::pos2(theme_row.right() - 24.0, theme_row.center().y),
                Vec2::splat(20.0),
            ),
            theme.muted_fg(),
        );
        if theme_response.clicked() {
            self.toggle_theme(ctx);
        }
        let quick_row = Rect::from_min_size(
            egui::pos2(row_x, theme_row.bottom() + 12.0),
            Vec2::new(row_w, 64.0),
        );
        let quick_response =
            ui.interact(quick_row, Id::unique("profile-quick-row"), Sense::click());
        if quick_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            widgets::fill_rounded(&painter, quick_row, 12.0, theme.accent());
        }
        widgets::fill_rounded(&painter, quick_row, 12.0, theme.background());
        widgets::stroke_rounded(&painter, quick_row, 12.0, theme.border(), 1.0);
        painter.text(
            egui::pos2(quick_row.left() + 16.0, quick_row.top() + 22.0),
            Align2::LEFT_CENTER,
            "快捷入口",
            fonts::bold(14.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(quick_row.left() + 16.0, quick_row.top() + 44.0),
            Align2::LEFT_CENTER,
            format!("点击跳转到默认进入页：{start_label}"),
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        self.paint_icon(
            ctx,
            &painter,
            "FolderOpen",
            Rect::from_center_size(
                egui::pos2(quick_row.right() - 24.0, quick_row.center().y),
                Vec2::splat(20.0),
            ),
            theme.muted_fg(),
        );
        if quick_response.clicked() {
            self.navigate_start_page(ctx);
        }
        side_y += appearance_h + 24.0;

        let info_h = 404.0;
        let info_card = Rect::from_min_size(egui::pos2(side_x, side_y), Vec2::new(side_w, info_h));
        self.profile_card(&painter, info_card, &theme);
        painter.text(
            egui::pos2(info_card.left() + 24.0, info_card.top() + 30.0),
            Align2::LEFT_CENTER,
            "个人信息",
            fonts::bold(18.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(info_card.left() + 24.0, info_card.top() + 54.0),
            Align2::LEFT_CENTER,
            "把身份信息和实际产出放在一起，查看时更直观。",
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        let info_rows = [
            ("UserRound", "显示名称", self.profile.display_name.clone()),
            (
                "MapPin",
                "所在地",
                if self.profile.location.trim().is_empty() {
                    "未设置所在地".to_owned()
                } else {
                    self.profile.location.clone()
                },
            ),
            (
                "Heart",
                "主页链接",
                if self.profile.website.trim().is_empty() {
                    "还没有设置个人链接，可以留空，也可以放自己的展示页或社媒主页。".to_owned()
                } else {
                    self.profile.website.clone()
                },
            ),
        ];
        for (index, (icon, label, value)) in info_rows.iter().enumerate() {
            let row = Rect::from_min_size(
                egui::pos2(
                    info_card.left() + 20.0,
                    info_card.top() + 76.0 + index as f32 * 104.0,
                ),
                Vec2::new(info_card.width() - 40.0, 96.0),
            );
            widgets::fill_rounded(&painter, row, 12.0, theme.background());
            widgets::stroke_rounded(&painter, row, 12.0, theme.border(), 1.0);
            self.paint_icon(
                ctx,
                &painter,
                icon,
                Rect::from_center_size(
                    egui::pos2(row.left() + 16.0 + 8.0, row.top() + 22.0),
                    Vec2::splat(16.0),
                ),
                theme.fg(),
            );
            painter.text(
                egui::pos2(row.left() + 16.0 + 16.0 + 8.0, row.top() + 22.0),
                Align2::LEFT_CENTER,
                *label,
                fonts::bold(14.0),
                theme.fg(),
            );
            let value_galley = widgets::wrapped_lh(
                &painter,
                value,
                fonts::regular(14.0),
                theme.muted_fg(),
                row.width() - 32.0,
                2,
                24.0,
            );
            painter.galley(
                egui::pos2(row.left() + 16.0, row.top() + 44.0),
                value_galley,
                theme.muted_fg(),
            );
        }
        side_y += info_h + 24.0;

        let wallpaper_h = 840.0;
        let wallpaper_card =
            Rect::from_min_size(egui::pos2(side_x, side_y), Vec2::new(side_w, wallpaper_h));
        self.profile_card(&painter, wallpaper_card, &theme);
        self.draw_profile_wallpaper_panel(ctx, ui, &painter, wallpaper_card, &theme);
        side_y += wallpaper_h;

        let bottom_h = if two_col {
            edit_h.max(side_y - y)
        } else {
            edit_h + 24.0 + side_y - (y + edit_h + 24.0)
        };
        y += bottom_h + 32.0;
        let content_bottom = (y + scroll).max(main_rect.top() + 32.0);
        let max_scroll = (content_bottom - (main_rect.bottom() - 32.0)).max(0.0);
        self.profile_max_scroll = max_scroll;
        self.profile_scroll = self.profile_scroll.clamp(0.0, max_scroll);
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
                + (track.height() - thumb_h) * (self.profile_scroll / max_scroll).clamp(0.0, 1.0);
            widgets::fill_rounded(
                &painter,
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(4.0, thumb_h)),
                2.0,
                theme.muted_fg().gamma_multiply(0.6),
            );
        }
    }

    fn draw_profile_wallpaper_panel(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        card: Rect,
        theme: &Theme,
    ) {
        let left = card.left() + 24.0;
        let right = card.right() - 24.0;
        let width = right - left;
        painter.text(
            egui::pos2(left, card.top() + 30.0),
            Align2::LEFT_CENTER,
            "背景壁纸",
            fonts::bold(18.0),
            theme.fg(),
        );
        let desc = widgets::wrapped_lh(
            painter,
            "给整个界面铺一张底图，侧栏、卡片和浮层会半透明地透出它。",
            fonts::regular(12.0),
            theme.muted_fg(),
            width,
            2,
            18.0,
        );
        painter.galley(
            egui::pos2(left, card.top() + 44.0),
            desc.clone(),
            theme.muted_fg(),
        );
        let has_image = !self.wallpaper.image_path.is_empty();
        let preview_h = width * 10.0 / 16.0;
        let preview = Rect::from_min_size(
            egui::pos2(left, card.top() + 44.0 + desc.size().y + 12.0),
            Vec2::new(width, preview_h),
        );
        widgets::fill_rounded(painter, preview, 16.0, theme.muted().gamma_multiply(0.5));
        if let Some(handle) = self.wallpaper_texture.clone() {
            let uv = cover_uv(handle.resolution_vec2(), preview.size());
            ui.painter()
                .with_clip_rect(preview)
                .image(handle.id(), preview, uv, Color32::WHITE);
            if !self.wallpaper.enabled {
                ui.painter().with_clip_rect(preview).rect_filled(
                    preview,
                    0.0,
                    Color32::from_black_alpha(120),
                );
                painter.text(
                    preview.center(),
                    Align2::CENTER_CENTER,
                    "已停用，点下方开关启用",
                    fonts::regular(12.0),
                    Color32::from_white_alpha(230),
                );
            }
        } else {
            self.paint_icon(
                ctx,
                painter,
                "ImageIcon",
                Rect::from_center_size(
                    egui::pos2(preview.center().x, preview.center().y - 14.0),
                    Vec2::splat(24.0),
                ),
                theme.muted_fg(),
            );
            painter.text(
                egui::pos2(preview.center().x, preview.center().y + 16.0),
                Align2::CENTER_CENTER,
                if self.wallpaper_load_failed {
                    "图片读取失败，请重新选择"
                } else {
                    "还没有设置壁纸"
                },
                fonts::regular(13.0),
                theme.muted_fg(),
            );
        }
        widgets::stroke_rounded(painter, preview, 16.0, theme.border(), 1.0);

        let select_rect = Rect::from_min_size(
            egui::pos2(left, preview.bottom() + 16.0),
            Vec2::new(width, 44.0),
        );
        if self.profile_button(
            ctx,
            ui,
            painter,
            select_rect,
            "ImageIcon",
            if has_image {
                "更换壁纸"
            } else {
                "选择壁纸图片"
            },
            true,
            true,
            "profile-wallpaper-select",
            theme,
        ) {
            self.select_wallpaper_now(ctx);
        }
        let clear_rect = Rect::from_min_size(
            egui::pos2(left, select_rect.bottom() + 8.0),
            Vec2::new(width, 44.0),
        );
        if self.profile_button(
            ctx,
            ui,
            painter,
            clear_rect,
            "Trash2",
            "移除壁纸",
            false,
            has_image,
            "profile-wallpaper-clear",
            theme,
        ) {
            self.clear_wallpaper_now(ctx);
        }
        let note = widgets::wrapped_lh(
            painter,
            "图片会复制到应用数据目录（data/wallpaper），原图移动或删除都不影响显示。",
            fonts::regular(12.0),
            theme.muted_fg(),
            width,
            3,
            20.0,
        );
        let note_y = clear_rect.bottom() + 12.0;
        painter.galley(egui::pos2(left, note_y), note.clone(), theme.muted_fg());
        let mut y = note_y + note.size().y + 16.0;
        painter.line_segment(
            [egui::pos2(left, y), egui::pos2(right, y)],
            Stroke::new(1.0, theme.border()),
        );
        y += 20.0;

        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "启用壁纸",
            fonts::bold(13.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left, y + 18.0),
            Align2::LEFT_CENTER,
            "关闭后立即恢复不透明界面，图片仍保留。",
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        let enable_rect =
            Rect::from_min_size(egui::pos2(right - 46.0, y - 12.0), Vec2::new(46.0, 24.0));
        if self.appearance_toggle(
            ctx,
            ui,
            enable_rect,
            self.wallpaper.enabled,
            has_image,
            "profile-wallpaper-enabled",
            theme,
        ) {
            self.mutate_wallpaper(ctx, |config| config.enabled = !config.enabled);
            self.save_wallpaper_now(ctx);
        }
        y += 52.0;

        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "填充方式",
            fonts::bold(13.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(right, y),
            Align2::RIGHT_CENTER,
            fit_label(&self.wallpaper.fit),
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        let seg_rect = Rect::from_min_size(egui::pos2(left, y + 16.0), Vec2::new(width, 36.0));
        widgets::stroke_rounded(painter, seg_rect, 12.0, theme.border(), 1.0);
        let seg_gap = 4.0;
        let seg_w = (seg_rect.width() - 8.0 - seg_gap * 2.0) / 3.0;
        for (index, (value, label)) in [("cover", "铺满"), ("contain", "完整"), ("auto", "原始")]
            .into_iter()
            .enumerate()
        {
            let rect = Rect::from_min_size(
                egui::pos2(
                    seg_rect.left() + 4.0 + index as f32 * (seg_w + seg_gap),
                    seg_rect.top() + 4.0,
                ),
                Vec2::new(seg_w, seg_rect.height() - 8.0),
            );
            let active = self.wallpaper.fit == value;
            let response = ui.interact(
                rect,
                Id::unique(("profile-wallpaper-fit", value)),
                if has_image {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            if has_image && response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let bg = if !has_image {
                theme.secondary().gamma_multiply(0.5)
            } else if active {
                theme.secondary()
            } else if response.hovered() {
                theme.accent()
            } else {
                Color32::TRANSPARENT
            };
            if bg != Color32::TRANSPARENT {
                widgets::fill_rounded(painter, rect, 8.0, bg);
            }
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                if active {
                    fonts::bold(12.0)
                } else {
                    fonts::regular(12.0)
                },
                if has_image {
                    theme.fg()
                } else {
                    theme.muted_fg()
                },
            );
            if has_image && response.clicked() {
                self.mutate_wallpaper(ctx, |config| config.fit = value.to_owned());
                self.save_wallpaper_now(ctx);
            }
        }
        y += 68.0;

        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "压暗",
            fonts::bold(13.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(right, y),
            Align2::RIGHT_CENTER,
            format!("{}%", (self.wallpaper.dim * 100.0).round() as i64),
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        let dim_rect = Rect::from_min_size(egui::pos2(left, y + 14.0), Vec2::new(width, 26.0));
        let mut dim = self.wallpaper.dim;
        let (changed, finished) = self.appearance_slider(
            ctx,
            ui,
            dim_rect,
            &mut dim,
            0.0,
            1.0,
            0.05,
            has_image,
            "profile-wallpaper-dim",
            theme,
        );
        if changed {
            self.mutate_wallpaper(ctx, |config| config.dim = dim);
        }
        if finished {
            self.save_wallpaper_now(ctx);
        }
        y += 52.0;

        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "面板不透明度",
            fonts::bold(13.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(right, y),
            Align2::RIGHT_CENTER,
            format!("{}%", (self.wallpaper.surface_alpha * 100.0).round() as i64),
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        let surface_rect = Rect::from_min_size(egui::pos2(left, y + 14.0), Vec2::new(width, 26.0));
        let mut surface = self.wallpaper.surface_alpha;
        let (changed, finished) = self.appearance_slider(
            ctx,
            ui,
            surface_rect,
            &mut surface,
            0.3,
            1.0,
            0.02,
            has_image,
            "profile-wallpaper-surface",
            theme,
        );
        if changed {
            self.mutate_wallpaper(ctx, |config| config.surface_alpha = surface);
        }
        if finished {
            self.save_wallpaper_now(ctx);
        }
        painter.text(
            egui::pos2(left, y + 48.0),
            Align2::LEFT_CENTER,
            "调低面板会更透、壁纸更明显；调高则界面更实。",
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        y += 72.0;

        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "面板毛玻璃",
            fonts::bold(13.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left, y + 18.0),
            Align2::LEFT_CENTER,
            "给侧栏与浮层加一层背景模糊。",
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        let blur_rect =
            Rect::from_min_size(egui::pos2(right - 46.0, y - 12.0), Vec2::new(46.0, 24.0));
        if self.appearance_toggle(
            ctx,
            ui,
            blur_rect,
            self.wallpaper.blur,
            has_image,
            "profile-wallpaper-blur",
            theme,
        ) {
            self.mutate_wallpaper(ctx, |config| config.blur = !config.blur);
            self.save_wallpaper_now(ctx);
        }
        y += 52.0;

        let reset_rect = Rect::from_min_size(egui::pos2(left, y), Vec2::new(width, 40.0));
        if self.profile_button(
            ctx,
            ui,
            painter,
            reset_rect,
            "RotateCcw",
            "恢复默认外观",
            false,
            true,
            "profile-wallpaper-reset",
            theme,
        ) {
            self.reset_wallpaper_appearance_now(ctx);
        }
    }

    pub(crate) fn navigate_start_page(&mut self, ctx: &Context) {
        match self.profile.preferred_start_page.as_str() {
            "dashboard" => {
                self.gate = GateScreen::Home;
                self.home_dirty = true;
            }
            "date-workbench" => {
                self.gate = GateScreen::DateWorkbench;
                self.date_scroll = 0.0;
            }
            "statistics" => {
                self.gate = GateScreen::Statistics;
                self.stats_dirty = true;
            }
            "profile" => {
                self.gate = GateScreen::Profile;
                self.profile_scroll = 0.0;
            }
            "favorites" => {
                self.select_favorites_root(ctx);
            }
            "documentation" => {
                self.gate = GateScreen::Documentation;
                self.doc_scroll = 0.0;
            }
            "output" => {
                self.select_default_root(ctx);
            }
            _ => {
                self.gate = GateScreen::Home;
                self.home_dirty = true;
            }
        }
    }
}
