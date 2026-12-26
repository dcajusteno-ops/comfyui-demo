use std::collections::HashSet;

use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::health::{
    build_directory_health, clean_empty_folders, cleanup_favorite_references,
    cleanup_tag_references, clear_preview_cache,
};
use comfy_core::library::{
    delete_custom_root, generated_id, load_custom_roots, load_favorite_groups, load_image_tags,
    move_custom_root, normalize_favorite_groups, pin_custom_root, save_favorite_groups,
    set_custom_root_enabled, update_favorite_group,
};
use comfy_core::settings::update_settings;
use comfy_core::trash::{
    batch_delete_trash, batch_restore_trash, delete_trash_item, list_trash, restore_trash,
    TrashItem,
};
use comfy_core::types::{FavoriteGroup, DEFAULT_FAVORITE_GROUP_ID};
use comfy_ui::fonts;
use comfy_ui::theme::Theme;
use comfy_ui::widgets;

use crate::{format_size, Modal, PrototypeApp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    ToolMenu,
    Appearance,
    Performance,
    Trash,
    Favorites,
    Shortcuts,
    Folders,
    CacheHealth,
}

impl SettingsSection {
    const ALL: [SettingsSection; 6] = [
        SettingsSection::ToolMenu,
        SettingsSection::Appearance,
        SettingsSection::Performance,
        SettingsSection::Favorites,
        SettingsSection::Shortcuts,
        SettingsSection::CacheHealth,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsSection::ToolMenu => "工具菜单",
            SettingsSection::Appearance => "外观模式",
            SettingsSection::Performance => "性能模式",
            SettingsSection::Trash => "回收站",
            SettingsSection::Favorites => "收藏分组",
            SettingsSection::Shortcuts => "快捷键设置",
            SettingsSection::Folders => "文件夹",
            SettingsSection::CacheHealth => "目录健康",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            SettingsSection::ToolMenu => "控制菜单顺序与显示",
            SettingsSection::Appearance => "主题与视觉偏好",
            SettingsSection::Performance => "大型图库加载策略",
            SettingsSection::Trash => "查看已删除图片",
            SettingsSection::Favorites => "整理收藏夹结构",
            SettingsSection::Shortcuts => "调整全局快捷键",
            SettingsSection::Folders => "维护自定义目录与显示顺序",
            SettingsSection::CacheHealth => "缓存与引用检查",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            SettingsSection::ToolMenu => "ListOrdered",
            SettingsSection::Appearance => "Sparkles",
            SettingsSection::Performance => "Gauge",
            SettingsSection::Trash => "Trash2",
            SettingsSection::Favorites => "Heart",
            SettingsSection::Shortcuts => "Keyboard",
            SettingsSection::Folders => "FolderSymlink",
            SettingsSection::CacheHealth => "ShieldCheck",
        }
    }
}

type BoolField = fn(&mut PrototypeApp) -> &mut bool;

impl PrototypeApp {
    pub fn page_size(&self) -> u32 {
        self.gallery_page_size.clamp(1, 500)
    }

    pub fn set_status(&mut self, text: impl Into<String>) {
        self.status = Some((text.into(), std::time::Instant::now()));
    }

    pub fn reload_trash(&mut self) {
        self.trash_items = list_trash(&self.app_paths.app_dir, &self.data_dir);
        let existing: HashSet<String> = self
            .trash_items
            .iter()
            .map(|item| item.filename.clone())
            .collect();
        self.trash_selected.retain(|name| existing.contains(name));
    }

    pub(crate) fn restore_trash_item(&mut self, filename: &str) {
        let Some(root) = self.root_dir.clone() else {
            self.set_status("恢复失败：尚未绑定输出目录");
            return;
        };
        match restore_trash(&self.app_paths.app_dir, &self.data_dir, &root, filename) {
            Ok(path) => {
                self.set_status(format!("已恢复：{}", path.display()));
                self.start_scan();
            }
            Err(error) => self.set_status(format!("恢复失败：{error}")),
        }
        self.reload_trash();
    }

    pub fn reload_health(&mut self) {
        let (Some(root), Some(output)) = (self.root_dir.clone(), self.output_dir.clone()) else {
            self.health = None;
            return;
        };
        let summary = build_directory_health(
            &self.data_dir,
            &root,
            &output,
            Some(&self.app_paths.app_dir),
            &self.custom_roots,
            &self.image_tags,
            &self.favorites,
        );
        self.health = Some(summary);
    }

    fn save_performance(&mut self) {
        let perf = self.perf.clone();
        if let Err(error) = update_settings(&self.data_dir, |settings| {
            settings.apply_gallery_performance(&perf);
        }) {
            self.set_status(format!("保存设置失败：{error}"));
        }
    }

    pub(crate) fn settings_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        primary: bool,
        danger: bool,
    ) -> bool {
        let theme = self.theme.clone();
        let response = ui.interact(
            rect,
            Id::unique(("settings-btn", label, rect.left() as i32, rect.top() as i32)),
            Sense::click(),
        );
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let painter = ui.painter().clone();
        let (bg, fg, border) = if danger {
            (
                Color32::from_rgb(168, 54, 54),
                Color32::WHITE,
                Color32::from_rgb(196, 74, 74),
            )
        } else if primary {
            (theme.primary(), theme.primary_fg(), theme.primary())
        } else {
            (
                if response.hovered() {
                    theme.accent()
                } else {
                    theme.secondary()
                },
                theme.fg(),
                theme.tokens.input.to_color32(),
            )
        };
        widgets::fill_rounded(&painter, rect, 9.0, bg);
        widgets::stroke_rounded(&painter, rect, 9.0, border, 1.0);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            fonts::bold(11.5),
            fg,
        );
        response.clicked()
    }

    pub(crate) fn settings_toggle(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        on: bool,
    ) -> bool {
        let theme = self.theme.clone();
        let response = ui.interact(
            rect,
            Id::unique(("settings-toggle", rect.left() as i32, rect.top() as i32)),
            Sense::click(),
        );
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let painter = ui.painter().clone();
        widgets::fill_rounded(
            &painter,
            rect,
            rect.height() / 2.0,
            if on { theme.primary() } else { theme.muted() },
        );
        let knob_radius = rect.height() / 2.0 - 3.0;
        let knob_x = if on {
            rect.right() - rect.height() / 2.0
        } else {
            rect.left() + rect.height() / 2.0
        };
        painter.circle_filled(
            egui::pos2(knob_x, rect.center().y),
            knob_radius,
            if on {
                theme.primary_fg()
            } else {
                theme.muted_fg()
            },
        );
        response.clicked()
    }

    pub(crate) fn settings_icon_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        icon: &str,
        enabled: bool,
        active: bool,
    ) -> bool {
        let theme = self.theme.clone();
        let response = if enabled {
            let response = ui.interact(
                rect,
                Id::unique(("settings-icon", icon, rect.left() as i32, rect.top() as i32)),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            Some(response)
        } else {
            None
        };
        let hovered = response.as_ref().map(|r| r.hovered()).unwrap_or(false);
        let painter = ui.painter().clone();
        if hovered {
            widgets::fill_rounded(&painter, rect, 7.0, theme.accent());
        } else if active {
            widgets::fill_rounded(&painter, rect, 7.0, theme.primary().gamma_multiply(0.18));
        }
        let color = if !enabled {
            theme.muted_fg().gamma_multiply(0.45)
        } else if active {
            theme.primary()
        } else if hovered {
            theme.fg()
        } else {
            theme.muted_fg()
        };
        self.paint_icon(
            ctx,
            &painter,
            icon,
            Rect::from_center_size(rect.center(), Vec2::splat(15.0)),
            color,
        );
        response.map(|r| r.clicked()).unwrap_or(false)
    }

    pub(crate) fn settings_checkbox(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        checked: bool,
    ) -> bool {
        let theme = self.theme.clone();
        let response = ui.interact(
            rect,
            Id::unique(("settings-check", rect.left() as i32, rect.top() as i32)),
            Sense::click(),
        );
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let painter = ui.painter().clone();
        if checked {
            widgets::fill_rounded(&painter, rect, 5.0, theme.primary());
            self.paint_icon(
                ctx,
                &painter,
                "Check",
                Rect::from_center_size(rect.center(), Vec2::splat(13.0)),
                theme.primary_fg(),
            );
        } else {
            widgets::fill_rounded(&painter, rect, 5.0, theme.background());
            widgets::stroke_rounded(&painter, rect, 5.0, theme.control_border(), 1.0);
        }
        response.clicked()
    }

    pub(crate) fn paint_row_header(
        painter: &egui::Painter,
        x: f32,
        y: f32,
        title: &str,
        description: &str,
        theme: &Theme,
    ) {
        painter.text(
            egui::pos2(x, y),
            Align2::LEFT_CENTER,
            title,
            fonts::bold(13.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(x, y + 20.0),
            Align2::LEFT_CENTER,
            description,
            fonts::regular(11.0),
            theme.muted_fg(),
        );
    }

    pub fn draw_settings(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let theme = self.theme.clone();
        let bg_painter = ui.painter().with_clip_rect(area);
        if !theme.has_wallpaper {
            bg_painter.rect_filled(area, 0.0, theme.background());
        }

        let sidebar_rect =
            Rect::from_min_size(area.min, Vec2::new(self.sidebar_width(), area.height()));
        self.draw_sidebar(ctx, ui, sidebar_rect, "个人中心");

        let dialog_w = (area.width() - 80.0).clamp(760.0, 1100.0);
        let dialog_h = (area.height() * 0.82).clamp(520.0, area.height() - 40.0);
        let dialog = Rect::from_center_size(area.center(), Vec2::new(dialog_w, dialog_h));
        let backdrop = ui.interact(area, Id::unique("settings-backdrop"), Sense::click());
        if backdrop.clicked() {
            let inside = ctx
                .input(|input| input.pointer.interact_pos())
                .map(|pos| dialog.contains(pos))
                .unwrap_or(false);
            if !inside {
                self.gate = self.settings_return_gate;
                return;
            }
        }
        let painter = ui.painter().with_clip_rect(area);
        painter.rect_filled(area, 0.0, Color32::from_black_alpha(120));
        widgets::dialog_shadow(&painter, dialog, 10.0);
        widgets::fill_glass_rounded_dim(&painter, dialog, 10.0, theme.card(), 150.0 / 255.0);

        let nav_w = 260.0_f32.min(dialog.width() * 0.34);
        let nav_rect = Rect::from_min_max(
            dialog.min,
            egui::pos2(dialog.left() + nav_w, dialog.bottom()),
        );
        let content_rect =
            Rect::from_min_max(egui::pos2(nav_rect.right(), dialog.top()), dialog.max);
        let nav_bg = theme.muted();
        painter.add(egui::Shape::rect_filled(
            nav_rect,
            egui::CornerRadius {
                nw: 10,
                ne: 0,
                sw: 10,
                se: 0,
            },
            Color32::from_rgba_unmultiplied(nav_bg.r(), nav_bg.g(), nav_bg.b(), 70),
        ));
        let content_bg = theme.background();
        painter.add(egui::Shape::rect_filled(
            content_rect,
            egui::CornerRadius {
                nw: 0,
                ne: 10,
                sw: 0,
                se: 10,
            },
            Color32::from_rgba_unmultiplied(content_bg.r(), content_bg.g(), content_bg.b(), 160),
        ));
        painter.line_segment(
            [
                egui::pos2(nav_rect.right(), dialog.top() + 1.0),
                egui::pos2(nav_rect.right(), dialog.bottom() - 1.0),
            ],
            Stroke::new(1.0, theme.border()),
        );
        widgets::stroke_rounded(&painter, dialog, 10.0, theme.border(), 1.0);

        let nav_left = nav_rect.left() + 20.0;
        let nav_right = nav_rect.right() - 12.0;
        self.paint_icon(
            ctx,
            &painter,
            "Wrench",
            Rect::from_center_size(
                egui::pos2(nav_left + 10.0, dialog.top() + 34.0),
                Vec2::splat(18.0),
            ),
            theme.primary(),
        );
        painter.text(
            egui::pos2(nav_left + 26.0, dialog.top() + 34.0),
            Align2::LEFT_CENTER,
            "设置中心",
            fonts::bold(18.0),
            theme.fg(),
        );
        let desc_galley = widgets::wrapped(
            &painter,
            "把常用的系统功能集中到一个地方，右侧按模块查看与操作。",
            fonts::regular(11.5),
            theme.muted_fg(),
            (nav_right - nav_left).max(80.0),
            2,
        );
        painter.galley(
            egui::pos2(nav_left, dialog.top() + 54.0),
            desc_galley,
            theme.muted_fg(),
        );

        let mut y = dialog.top() + 112.0;
        let item_h = 64.0;
        let item_gap = 4.0;
        for section in SettingsSection::ALL {
            let rect = Rect::from_min_size(
                egui::pos2(nav_left - 8.0, y),
                Vec2::new((nav_right - nav_left + 16.0).max(80.0), item_h),
            );
            let response = ui.interact(
                rect,
                Id::unique(("settings-nav", section.label())),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let active = self.settings_section == section;
            if active {
                widgets::fill_rounded(&painter, rect, 10.0, theme.card());
                widgets::stroke_rounded(&painter, rect, 10.0, theme.border(), 1.0);
            } else if response.hovered() {
                widgets::fill_rounded(&painter, rect, 10.0, theme.accent());
            }
            self.paint_icon(
                ctx,
                &painter,
                section.icon(),
                Rect::from_center_size(
                    egui::pos2(rect.left() + 20.0, rect.top() + 22.0),
                    Vec2::splat(16.0),
                ),
                if active {
                    theme.primary()
                } else {
                    theme.muted_fg()
                },
            );
            painter.text(
                egui::pos2(rect.left() + 40.0, rect.top() + 18.0),
                Align2::LEFT_CENTER,
                section.label(),
                if active {
                    fonts::bold(13.0)
                } else {
                    fonts::regular(13.0)
                },
                theme.fg(),
            );
            painter.text(
                egui::pos2(rect.left() + 40.0, rect.top() + 40.0),
                Align2::LEFT_CENTER,
                section.description(),
                fonts::regular(11.0),
                theme.muted_fg(),
            );
            if response.clicked() {
                self.settings_section = section;
                if section == SettingsSection::ToolMenu {
                    self.reset_toolmenu_draft();
                }
                if section == SettingsSection::Shortcuts {
                    self.reset_shortcut_draft();
                    self.shortcut_scroll = 0.0;
                }
                if section == SettingsSection::CacheHealth {
                    self.health = None;
                }
                if section == SettingsSection::Performance {
                    self.perf_draft_loaded = false;
                }
            }
            y += item_h + item_gap;
        }

        if !SettingsSection::ALL.contains(&self.settings_section) {
            let back_rect = Rect::from_min_size(
                egui::pos2(content_rect.right() - 164.0, content_rect.top() + 18.0),
                Vec2::new(120.0, 32.0),
            );
            if self.settings_button(ctx, ui, back_rect, "返回设置", false, false) {
                self.settings_section = SettingsSection::ToolMenu;
            }
        }

        if !matches!(
            self.settings_section,
            SettingsSection::ToolMenu | SettingsSection::Shortcuts
        ) {
            painter.line_segment(
                [
                    egui::pos2(content_rect.left(), content_rect.top() + 68.0),
                    egui::pos2(content_rect.right(), content_rect.top() + 68.0),
                ],
                Stroke::new(1.0, theme.border().gamma_multiply(0.7)),
            );
        }

        match self.settings_section {
            SettingsSection::ToolMenu => self.draw_settings_toolmenu(ctx, ui, content_rect, &theme),
            SettingsSection::Appearance => {
                self.draw_settings_appearance(ctx, ui, content_rect, &theme)
            }
            SettingsSection::Performance => {
                self.draw_settings_performance(ctx, ui, content_rect, &theme)
            }
            SettingsSection::Trash => self.draw_settings_trash(ctx, ui, content_rect, &theme),
            SettingsSection::Favorites => {
                self.draw_settings_favorites(ctx, ui, content_rect, &theme)
            }
            SettingsSection::Shortcuts => {
                self.draw_settings_shortcuts(ctx, ui, content_rect, &theme)
            }
            SettingsSection::Folders => self.draw_settings_folders(ctx, ui, content_rect, &theme),
            SettingsSection::CacheHealth => self.draw_settings_cache(ctx, ui, content_rect, &theme),
        }

        let close_rect = Rect::from_min_size(
            egui::pos2(dialog.right() - 40.0, dialog.top() + 14.0),
            Vec2::splat(28.0),
        );
        if self.icon_button(ctx, ui, close_rect, "X", "settings-close") {
            self.gate = self.settings_return_gate;
        }
    }

    pub(crate) fn paint_settings_title(
        &mut self,
        ctx: &Context,
        painter: &egui::Painter,
        card: Rect,
        icon: &str,
        title: &str,
        theme: &Theme,
    ) -> f32 {
        self.paint_icon(
            ctx,
            painter,
            icon,
            Rect::from_center_size(
                egui::pos2(card.left() + 24.0, card.top() + 26.0),
                Vec2::splat(18.0),
            ),
            theme.primary(),
        );
        let title_x = card.left() + 48.0;
        painter.text(
            egui::pos2(title_x, card.top() + 26.0),
            Align2::LEFT_CENTER,
            title,
            fonts::bold(14.0),
            theme.fg(),
        );
        title_x
    }

    fn draw_settings_performance(&mut self, ctx: &Context, ui: &mut Ui, card: Rect, theme: &Theme) {
        if !self.perf_draft_loaded {
            self.perf_page_size_input = self.perf.page_size.to_string();
            self.perf_initial_batch_input = self.perf.initial_batch_size.to_string();
            self.perf_draft_loaded = true;
        }
        let painter = ui.painter().with_clip_rect(card);
        let x = card.left() + 24.0;
        let right = card.right() - 24.0;
        let title_x = self.paint_settings_title(ctx, &painter, card, "Gauge", "性能模式", theme);
        painter.text(
            egui::pos2(title_x, card.top() + 52.0),
            Align2::LEFT_CENTER,
            "写入 settings.json 的 galleryPerformance* 字段，与 Go 版兼容。",
            fonts::regular(11.5),
            theme.muted_fg(),
        );

        let mut y = card.top() + 98.0;
        let row_h = 68.0;

        Self::paint_row_header(
            &painter,
            x,
            y,
            "当前模式",
            "auto：自动判断；standard：标准；performance：性能优先",
            theme,
        );
        let mode_label = match self.perf.mode.as_str() {
            "standard" => "标准",
            "performance" => "性能优先",
            _ => "自动",
        };
        let mode_rect =
            Rect::from_min_size(egui::pos2(right - 140.0, y - 16.0), Vec2::new(140.0, 32.0));
        let mode_options = vec!["自动".to_owned(), "标准".to_owned(), "性能优先".to_owned()];
        if let Some(value) = self.searchable_select(
            ctx,
            ui,
            mode_rect,
            "perf-mode",
            mode_label,
            "",
            &mode_options,
            false,
            "",
        ) {
            self.perf.mode = match value.as_str() {
                "标准" => "standard".to_owned(),
                "性能优先" => "performance".to_owned(),
                _ => "auto".to_owned(),
            };
        }
        y += row_h;

        Self::paint_row_header(
            &painter,
            x,
            y,
            "首屏加载数量",
            "首屏统计与预热的批次大小（默认 60）",
            theme,
        );
        let batch_rect =
            Rect::from_min_size(egui::pos2(right - 140.0, y - 16.0), Vec2::new(140.0, 32.0));
        let frame = egui::Frame::NONE
            .fill(theme.background())
            .stroke(egui::Stroke::new(1.0, theme.tokens.input.to_color32()))
            .corner_radius(9.0)
            .inner_margin(egui::Margin::symmetric(10, 8));
        widgets::put_fitted(
            ui,
            batch_rect,
            egui::TextEdit::singleline(&mut self.perf_initial_batch_input)
                .id(Id::unique("perf-initial-batch"))
                .frame(frame)
                .desired_width(f32::INFINITY)
                .font(fonts::regular(12.5))
                .text_color(theme.fg())
                .hint_text(egui::RichText::new("60").color(theme.muted_fg())),
        );
        y += row_h;

        Self::paint_row_header(
            &painter,
            x,
            y,
            "默认每页数量",
            "图库每页加载的图片数量（默认 50）",
            theme,
        );
        let page_rect =
            Rect::from_min_size(egui::pos2(right - 140.0, y - 16.0), Vec2::new(140.0, 32.0));
        widgets::put_fitted(
            ui,
            page_rect,
            egui::TextEdit::singleline(&mut self.perf_page_size_input)
                .id(Id::unique("perf-page-size"))
                .frame(frame)
                .desired_width(f32::INFINITY)
                .font(fonts::regular(12.5))
                .text_color(theme.fg())
                .hint_text(egui::RichText::new("50").color(theme.muted_fg())),
        );
        y += row_h;

        let toggles: [(&str, &str, BoolField); 3] = [
            (
                "优先显示缩略图",
                "列表卡片优先加载 640px 缩略图而不是原图",
                |app| &mut app.perf.thumb_preferred,
            ),
            (
                "后台预热缩略图",
                "后台预生成 1600px 预览缓存，打开灯箱更快",
                |app| &mut app.perf.background_variant_warmup,
            ),
            (
                "延迟读取元数据",
                "只为可见页按需解析 PNG 元数据（关闭后会在扫描后尽量解析）",
                |app| &mut app.perf.metadata_lazy,
            ),
        ];
        for (index, (title, description, field)) in toggles.into_iter().enumerate() {
            if index > 0 {
                painter.line_segment(
                    [egui::pos2(x, y - 24.0), egui::pos2(right, y - 24.0)],
                    Stroke::new(1.0, theme.border()),
                );
            }
            Self::paint_row_header(&painter, x, y, title, description, theme);
            let value = *field(self);
            let toggle_rect =
                Rect::from_min_size(egui::pos2(right - 46.0, y - 12.0), Vec2::new(46.0, 24.0));
            if self.settings_toggle(ctx, ui, toggle_rect, value) {
                *field(self) = !value;
            }
            y += row_h;
        }

        let save_rect =
            Rect::from_min_size(egui::pos2(right - 140.0, y - 4.0), Vec2::new(140.0, 36.0));
        if self.settings_button(ctx, ui, save_rect, "保存设置", true, false) {
            if let Ok(value) = self.perf_initial_batch_input.trim().parse::<i64>() {
                self.perf.initial_batch_size = value.clamp(1, 2000);
            }
            if let Ok(value) = self.perf_page_size_input.trim().parse::<i64>() {
                self.perf.page_size = value.clamp(1, 500);
            }
            self.perf_initial_batch_input = self.perf.initial_batch_size.to_string();
            self.perf_page_size_input = self.perf.page_size.to_string();
            self.save_performance();
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.refresh_page(ctx);
            self.set_status("性能设置已保存");
        }
    }

    pub(crate) fn draw_custom_roots_modal(&mut self, ctx: &Context, ui: &mut Ui, full: Rect) {
        let theme = self.theme.clone();
        ui.interact(
            full,
            Id::unique("custom-roots-modal-backdrop"),
            Sense::click(),
        );
        let anim_t = self.modal_anim_t;
        let painter = ui.painter().with_clip_rect(full);
        painter.rect_filled(full, 0.0, Color32::from_black_alpha((150.0 * anim_t) as u8));
        let card = Rect::from_center_size(full.center(), Vec2::new(900.0, 640.0))
            .translate(Vec2::new(0.0, (1.0 - anim_t) * 12.0));
        widgets::soft_shadow(&painter, card, 18.0, 0.5);
        widgets::fill_glass_rounded_dim(&painter, card, 10.0, theme.card(), 150.0 / 255.0);
        widgets::stroke_rounded(&painter, card, 10.0, theme.border(), 1.0);
        let close_rect = Rect::from_min_size(
            egui::pos2(card.right() - 42.0, card.top() + 14.0),
            Vec2::splat(30.0),
        );
        if self.icon_button(ctx, ui, close_rect, "X", "custom-roots-modal-close") {
            self.modal = None;
            self.custom_roots_manager_open = false;
            return;
        }
        self.draw_settings_folders(ctx, ui, card, &theme);
        if self.modal.is_none() {
            self.modal = Some(Modal::CustomRoots);
        }
    }

    pub(crate) fn draw_directory_binding_modal(&mut self, ctx: &Context, ui: &mut Ui, full: Rect) {
        let theme = self.theme.clone();
        ui.interact(full, Id::unique("binding-modal-backdrop"), Sense::click());
        let anim_t = self.modal_anim_t;
        let painter = ui.painter().with_clip_rect(full);
        painter.rect_filled(full, 0.0, Color32::from_black_alpha((150.0 * anim_t) as u8));
        let card = Rect::from_center_size(full.center(), Vec2::new(620.0, 360.0))
            .translate(Vec2::new(0.0, (1.0 - anim_t) * 12.0));
        widgets::soft_shadow(&painter, card, 18.0, 0.5);
        widgets::fill_glass_rounded_dim(&painter, card, 10.0, theme.card(), 150.0 / 255.0);
        widgets::stroke_rounded(&painter, card, 10.0, theme.border(), 1.0);
        let x = card.left() + 24.0;
        let right = card.right() - 24.0;
        painter.text(
            egui::pos2(x, card.top() + 30.0),
            Align2::LEFT_CENTER,
            "切换 output 位置",
            fonts::bold(16.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(x, card.top() + 56.0),
            Align2::LEFT_CENTER,
            "重新选择 ComfyUI 的 output 文件夹，根目录会自动取其上一级。",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let close_rect = Rect::from_min_size(
            egui::pos2(right - 30.0, card.top() + 14.0),
            Vec2::splat(30.0),
        );
        if self.icon_button(ctx, ui, close_rect, "X", "binding-modal-close") {
            self.modal = None;
            return;
        }
        let root_text = if self.binding.root_dir.trim().is_empty() {
            "未绑定".to_owned()
        } else {
            self.binding.root_dir.clone()
        };
        let output_text = if self.binding.output_dir.trim().is_empty() {
            "未绑定".to_owned()
        } else {
            self.binding.output_dir.clone()
        };
        let mut y = card.top() + 104.0;
        for (label, value) in [("根目录", root_text), ("输出目录", output_text)] {
            painter.text(
                egui::pos2(x, y),
                Align2::LEFT_CENTER,
                label,
                fonts::bold(12.0),
                theme.fg(),
            );
            let galley = widgets::single_line(
                &painter,
                &value,
                fonts::regular(11.5),
                theme.muted_fg(),
                right - x,
            );
            painter.galley(egui::pos2(x, y + 20.0), galley, theme.muted_fg());
            y += 72.0;
        }
        let pick_rect = Rect::from_min_size(
            egui::pos2(right - 160.0, card.bottom() - 56.0),
            Vec2::new(160.0, 36.0),
        );
        if self.settings_button(ctx, ui, pick_rect, "重新选择 output", true, false) {
            self.modal = None;
            self.handle_pick_output(ctx);
            self.reload_health();
            return;
        }
        let close_btn_rect = Rect::from_min_size(
            egui::pos2(right - 250.0, card.bottom() - 56.0),
            Vec2::new(80.0, 36.0),
        );
        if self.settings_button(ctx, ui, close_btn_rect, "关闭", false, false) {
            self.modal = None;
            return;
        }
        if self.modal.is_none() {
            self.modal = Some(Modal::DirectoryBinding);
        }
    }

    pub(crate) fn draw_trash_manager_modal(&mut self, ctx: &Context, ui: &mut Ui, full: Rect) {
        let theme = self.theme.clone();
        ui.interact(full, Id::unique("trash-modal-backdrop"), Sense::click());
        let anim_t = self.modal_anim_t;
        let painter = ui.painter().with_clip_rect(full);
        painter.rect_filled(full, 0.0, Color32::from_black_alpha((150.0 * anim_t) as u8));
        let card = Rect::from_center_size(full.center(), Vec2::new(760.0, 620.0))
            .translate(Vec2::new(0.0, (1.0 - anim_t) * 12.0));
        widgets::soft_shadow(&painter, card, 18.0, 0.5);
        widgets::fill_glass_rounded_dim(&painter, card, 10.0, theme.card(), 150.0 / 255.0);
        widgets::stroke_rounded(&painter, card, 10.0, theme.border(), 1.0);
        let close_rect = Rect::from_min_size(
            egui::pos2(card.right() - 42.0, card.top() + 14.0),
            Vec2::splat(30.0),
        );
        if self.icon_button(ctx, ui, close_rect, "X", "trash-modal-close") {
            self.modal = None;
            self.trash_manager_open = false;
            return;
        }
        self.draw_settings_trash(ctx, ui, card, &theme);
        if self.modal.is_none() {
            self.modal = Some(Modal::TrashManager);
        }
    }

    fn draw_settings_trash(&mut self, ctx: &Context, ui: &mut Ui, card: Rect, theme: &Theme) {
        let painter = ui.painter().with_clip_rect(card);
        let x = card.left() + 24.0;
        let right = card.right() - 24.0;
        self.paint_settings_title(ctx, &painter, card, "Trash2", "回收站管理", theme);

        let mut y = card.top() + 76.0;
        Self::paint_row_header(
            &painter,
            x,
            y,
            "保留天数",
            "超过保留天数的回收站文件会在启动时自动清理",
            theme,
        );
        let minus_rect =
            Rect::from_min_size(egui::pos2(right - 148.0, y - 15.0), Vec2::new(30.0, 28.0));
        let plus_rect =
            Rect::from_min_size(egui::pos2(right - 30.0, y - 15.0), Vec2::new(30.0, 28.0));
        painter.text(
            egui::pos2(right - 74.0, y),
            Align2::CENTER_CENTER,
            format!("{} 天", self.trash_retention_days),
            fonts::bold(12.5),
            theme.fg(),
        );
        if self.settings_button(ctx, ui, minus_rect, "−", false, false) {
            self.trash_retention_days = (self.trash_retention_days - 1).max(1);
            let days = self.trash_retention_days;
            let _ = update_settings(&self.data_dir, |settings| {
                settings.trash_retention_days = days;
            });
            self.set_status(format!("回收站保留天数已设为 {days} 天"));
        }
        if self.settings_button(ctx, ui, plus_rect, "+", false, false) {
            self.trash_retention_days = (self.trash_retention_days + 1).min(365);
            let days = self.trash_retention_days;
            let _ = update_settings(&self.data_dir, |settings| {
                settings.trash_retention_days = days;
            });
            self.set_status(format!("回收站保留天数已设为 {days} 天"));
        }
        y += 62.0;
        painter.line_segment(
            [egui::pos2(x, y - 20.0), egui::pos2(right, y - 20.0)],
            Stroke::new(1.0, theme.border()),
        );

        let items: Vec<TrashItem> = self.trash_items.clone();
        painter.text(
            egui::pos2(x, y),
            Align2::LEFT_CENTER,
            format!("回收站文件：{} 个", items.len()),
            fonts::bold(13.0),
            theme.fg(),
        );
        let refresh_rect =
            Rect::from_min_size(egui::pos2(right - 196.0, y - 15.0), Vec2::new(72.0, 30.0));
        let empty_rect =
            Rect::from_min_size(egui::pos2(right - 116.0, y - 15.0), Vec2::new(116.0, 30.0));
        if self.settings_button(ctx, ui, refresh_rect, "刷新列表", false, false) {
            self.reload_trash();
        }
        if self.settings_button(ctx, ui, empty_rect, "清空回收站", false, true) && !items.is_empty()
        {
            self.modal = Some(Modal::ConfirmEmptyTrash);
        }
        y += 40.0;

        if items.is_empty() {
            painter.text(
                egui::pos2(card.center().x, y + 48.0),
                Align2::CENTER_CENTER,
                "回收站是空的",
                fonts::regular(12.5),
                theme.muted_fg(),
            );
            return;
        }

        let all_selected = items
            .iter()
            .all(|item| self.trash_selected.contains(&item.filename));
        let select_all_rect = Rect::from_min_size(egui::pos2(x, y - 14.0), Vec2::new(84.0, 28.0));
        if self.settings_button(
            ctx,
            ui,
            select_all_rect,
            if all_selected {
                "取消全选"
            } else {
                "全选"
            },
            false,
            false,
        ) {
            if all_selected {
                self.trash_selected.clear();
            } else {
                self.trash_selected = items.iter().map(|item| item.filename.clone()).collect();
            }
        }
        let selected_count = items
            .iter()
            .filter(|item| self.trash_selected.contains(&item.filename))
            .count();
        painter.text(
            egui::pos2(x + 96.0, y),
            Align2::LEFT_CENTER,
            format!("已选择 {selected_count} 项"),
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        if selected_count > 0 {
            let batch_restore_rect =
                Rect::from_min_size(egui::pos2(right - 176.0, y - 14.0), Vec2::new(84.0, 28.0));
            let batch_delete_rect =
                Rect::from_min_size(egui::pos2(right - 84.0, y - 14.0), Vec2::new(84.0, 28.0));
            if self.settings_button(ctx, ui, batch_restore_rect, "批量还原", false, false) {
                let filenames: Vec<String> = items
                    .iter()
                    .filter(|item| self.trash_selected.contains(&item.filename))
                    .map(|item| item.filename.clone())
                    .collect();
                if let Some(root) = self.root_dir.clone() {
                    let count = batch_restore_trash(
                        &self.app_paths.app_dir,
                        &self.data_dir,
                        &root,
                        &filenames,
                    );
                    self.trash_selected.clear();
                    self.reload_trash();
                    if count > 0 {
                        self.start_scan();
                    }
                    self.set_status(format!("成功还原 {count} 个文件"));
                } else {
                    self.set_status("恢复失败：尚未绑定输出目录");
                }
            }
            if self.settings_button(ctx, ui, batch_delete_rect, "批量删除", false, true) {
                let filenames: Vec<String> = items
                    .iter()
                    .filter(|item| self.trash_selected.contains(&item.filename))
                    .map(|item| item.filename.clone())
                    .collect();
                let count = batch_delete_trash(&self.app_paths.app_dir, &self.data_dir, &filenames);
                self.trash_selected.clear();
                self.reload_trash();
                self.set_status(format!("永久删除 {count} 个文件"));
            }
        } else {
            painter.text(
                egui::pos2(right, y),
                Align2::RIGHT_CENTER,
                "勾选文件后可批量还原或删除",
                fonts::regular(10.5),
                theme.muted_fg(),
            );
        }
        y += 34.0;

        let row_h = 46.0;
        let max_rows = (((card.bottom() - 16.0 - y) / row_h).floor().max(0.0)) as usize;
        for (index, item) in items.iter().take(max_rows).enumerate() {
            let row_top = y + index as f32 * row_h;
            if index > 0 {
                painter.line_segment(
                    [
                        egui::pos2(x, row_top - 2.0),
                        egui::pos2(right, row_top - 2.0),
                    ],
                    Stroke::new(1.0, theme.border().gamma_multiply(0.6)),
                );
            }
            let checkbox_rect =
                Rect::from_min_size(egui::pos2(x, row_top + 13.0), Vec2::splat(20.0));
            let checked = self.trash_selected.contains(&item.filename);
            if self.settings_checkbox(ctx, ui, checkbox_rect, checked)
                && !self.trash_selected.remove(&item.filename)
            {
                self.trash_selected.insert(item.filename.clone());
            }
            let text_x = x + 30.0;
            let name_galley = widgets::single_line(
                &painter,
                &item.filename,
                fonts::bold(12.0),
                theme.fg(),
                right - text_x - 150.0,
            );
            painter.galley(egui::pos2(text_x, row_top + 8.0), name_galley, theme.fg());
            let sub = widgets::single_line(
                &painter,
                &format!("{} · {}", item.original_path, item.deleted_at),
                fonts::regular(10.5),
                theme.muted_fg(),
                right - text_x - 150.0,
            );
            painter.galley(egui::pos2(text_x, row_top + 26.0), sub, theme.muted_fg());

            let restore_rect = Rect::from_min_size(
                egui::pos2(right - 132.0, row_top + 9.0),
                Vec2::new(60.0, 28.0),
            );
            let delete_rect = Rect::from_min_size(
                egui::pos2(right - 66.0, row_top + 9.0),
                Vec2::new(60.0, 28.0),
            );
            if self.settings_button(ctx, ui, restore_rect, "恢复", false, false) {
                self.trash_selected.remove(&item.filename);
                self.restore_trash_item(&item.filename);
            }
            if self.settings_button(ctx, ui, delete_rect, "删除", false, true) {
                self.trash_selected.remove(&item.filename);
                match delete_trash_item(&self.app_paths.app_dir, &self.data_dir, &item.filename) {
                    Ok(()) => self.set_status(format!("已永久删除：{}", item.filename)),
                    Err(error) => self.set_status(format!("删除失败：{error}")),
                }
                self.reload_trash();
            }
        }
    }

    fn draw_settings_favorites(&mut self, ctx: &Context, ui: &mut Ui, card: Rect, theme: &Theme) {
        let painter = ui.painter().with_clip_rect(card);
        let x = card.left() + 24.0;
        let right = card.right() - 24.0;
        let title_x = self.paint_settings_title(ctx, &painter, card, "Heart", "收藏夹", theme);
        let groups: Vec<FavoriteGroup> = self.favorites.clone();
        let total_paths: usize = groups.iter().map(|group| group.paths.len()).sum();
        painter.text(
            egui::pos2(title_x, card.top() + 52.0),
            Align2::LEFT_CENTER,
            format!(
                "共 {} 个分组 · 收藏路径 {} 条；默认分组用于卡片心形收藏。",
                groups.len(),
                total_paths
            ),
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let new_rect = Rect::from_min_size(
            egui::pos2(right - 104.0, card.top() + 18.0),
            Vec2::new(104.0, 32.0),
        );
        if self.settings_button(ctx, ui, new_rect, "新建分组", true, false) {
            self.modal = Some(Modal::NewFavoriteGroup {
                name: format!("新分组 {}", groups.len() + 1),
                error: None,
            });
        }

        let mut y = card.top() + 94.0;
        let row_h = 58.0;
        for (index, group) in groups.iter().enumerate() {
            if index > 0 {
                painter.line_segment(
                    [egui::pos2(x, y - 14.0), egui::pos2(right, y - 14.0)],
                    Stroke::new(1.0, theme.border()),
                );
            }
            let editing = self.favorite_rename_id.as_deref() == Some(group.id.as_str());
            if editing {
                let input_rect = Rect::from_min_size(
                    egui::pos2(x, y - 17.0),
                    Vec2::new((right - x - 140.0).max(120.0), 34.0),
                );
                let mut rename_name = self.favorite_rename_name.clone();
                self.modal_input(
                    ui,
                    input_rect,
                    &mut rename_name,
                    "输入分组名称",
                    "fav-rename",
                );
                self.favorite_rename_name = rename_name;
                let save_rect =
                    Rect::from_min_size(egui::pos2(right - 132.0, y - 16.0), Vec2::new(60.0, 32.0));
                let cancel_rect =
                    Rect::from_min_size(egui::pos2(right - 66.0, y - 16.0), Vec2::new(60.0, 32.0));
                if self.settings_button(ctx, ui, save_rect, "保存", true, false) {
                    match update_favorite_group(
                        &self.data_dir,
                        &group.id,
                        &self.favorite_rename_name,
                    ) {
                        Ok(updated) => {
                            self.favorites = load_favorite_groups(&self.data_dir);
                            self.favorite_rename_id = None;
                            self.favorite_rename_name.clear();
                            self.set_status(format!("分组名称已更新：{}", updated.name));
                            if self.gate == crate::GateScreen::Gallery {
                                self.refresh_page(ctx);
                            }
                        }
                        Err(error) => self.set_status(format!("更新分组失败：{error}")),
                    }
                }
                if self.settings_button(ctx, ui, cancel_rect, "取消", false, false) {
                    self.favorite_rename_id = None;
                    self.favorite_rename_name.clear();
                }
            } else {
                painter.text(
                    egui::pos2(x, y),
                    Align2::LEFT_CENTER,
                    &group.name,
                    fonts::bold(13.0),
                    theme.fg(),
                );
                painter.text(
                    egui::pos2(x, y + 20.0),
                    Align2::LEFT_CENTER,
                    format!("{} 个收藏路径", group.paths.len()),
                    fonts::regular(11.0),
                    theme.muted_fg(),
                );
                let rename_rect =
                    Rect::from_min_size(egui::pos2(right - 136.0, y - 15.0), Vec2::new(66.0, 30.0));
                if self.settings_button(ctx, ui, rename_rect, "重命名", false, false) {
                    self.favorite_rename_id = Some(group.id.clone());
                    self.favorite_rename_name = group.name.clone();
                }
                if group.id != DEFAULT_FAVORITE_GROUP_ID {
                    let delete_rect = Rect::from_min_size(
                        egui::pos2(right - 66.0, y - 15.0),
                        Vec2::new(60.0, 30.0),
                    );
                    if self.settings_button(ctx, ui, delete_rect, "删除", false, true) {
                        self.modal = Some(Modal::ConfirmDeleteFavoriteGroup {
                            id: group.id.clone(),
                            name: group.name.clone(),
                        });
                    }
                } else {
                    painter.text(
                        egui::pos2(right, y),
                        Align2::RIGHT_CENTER,
                        "默认分组",
                        fonts::regular(11.0),
                        theme.muted_fg(),
                    );
                }
            }
            y += row_h;
            if y > card.bottom() - 30.0 {
                break;
            }
        }
    }

    fn draw_settings_folders(&mut self, ctx: &Context, ui: &mut Ui, card: Rect, theme: &Theme) {
        let painter = ui.painter().with_clip_rect(card);
        let x = card.left() + 24.0;
        let right = card.right() - 24.0;
        self.paint_settings_title(
            ctx,
            &painter,
            card,
            "FolderSymlink",
            "管理自定义目录",
            theme,
        );

        let mut y = card.top() + 78.0;
        Self::paint_row_header(
            &painter,
            x,
            y,
            "目录绑定",
            &format!(
                "根目录：{}    输出目录：{}",
                if self.binding.root_dir.is_empty() {
                    "—"
                } else {
                    self.binding.root_dir.as_str()
                },
                if self.binding.output_dir.is_empty() {
                    "—"
                } else {
                    self.binding.output_dir.as_str()
                }
            ),
            theme,
        );
        let rebind_rect =
            Rect::from_min_size(egui::pos2(right - 140.0, y - 16.0), Vec2::new(140.0, 32.0));
        if self.settings_button(ctx, ui, rebind_rect, "重新选择 output", false, false) {
            self.handle_pick_output(ctx);
            if self.root_dir.is_some() {
                self.reload_health();
            }
        }
        y += 64.0;
        painter.line_segment(
            [egui::pos2(x, y - 22.0), egui::pos2(right, y - 22.0)],
            Stroke::new(1.0, theme.border()),
        );

        let roots: Vec<_> = self.custom_roots.clone();
        painter.text(
            egui::pos2(x, y),
            Align2::LEFT_CENTER,
            format!("自定义根目录：{} 个", roots.len()),
            fonts::bold(13.0),
            theme.fg(),
        );
        let add_rect =
            Rect::from_min_size(egui::pos2(right - 136.0, y - 15.0), Vec2::new(136.0, 30.0));
        if self.settings_button(ctx, ui, add_rect, "添加自定义目录", true, false) {
            self.open_custom_root_editor(None);
        }
        y += 30.0;

        let row_h = 44.0;
        let organize_h = 74.0;
        let max_rows = (((card.bottom() - 16.0 - organize_h - y) / row_h)
            .floor()
            .max(0.0)) as usize;
        for (index, root) in roots.iter().take(max_rows).enumerate() {
            let row_top = y + index as f32 * row_h;
            if index > 0 {
                painter.line_segment(
                    [
                        egui::pos2(x, row_top - 2.0),
                        egui::pos2(right, row_top - 2.0),
                    ],
                    Stroke::new(1.0, theme.border().gamma_multiply(0.6)),
                );
            }
            let name = if root.is_builtin {
                format!("{}（内置）", root.name)
            } else if root.pinned {
                format!("{}（置顶）", root.name)
            } else {
                root.name.clone()
            };
            let name_galley = widgets::single_line(
                &painter,
                &name,
                fonts::bold(12.0),
                theme.fg(),
                right - x - 230.0,
            );
            painter.galley(egui::pos2(x, row_top + 7.0), name_galley, theme.fg());
            let sub = widgets::single_line(
                &painter,
                &format!("路径：{}", root.path),
                fonts::regular(10.5),
                theme.muted_fg(),
                right - x - 230.0,
            );
            painter.galley(egui::pos2(x, row_top + 25.0), sub, theme.muted_fg());

            let toggle_rect = Rect::from_min_size(
                egui::pos2(right - 208.0, row_top + 10.0),
                Vec2::new(44.0, 24.0),
            );
            if self.settings_toggle(ctx, ui, toggle_rect, root.enabled) {
                match set_custom_root_enabled(&self.data_dir, &root.id, !root.enabled) {
                    Ok(()) => {
                        self.custom_roots = load_custom_roots(&self.data_dir);
                        self.start_scan();
                        self.health = None;
                        self.set_status(format!(
                            "{}：{}",
                            root.name,
                            if root.enabled {
                                "已停用"
                            } else {
                                "已启用"
                            }
                        ));
                    }
                    Err(error) => self.set_status(format!("更新目录失败：{error}")),
                }
            }

            let up_rect = Rect::from_min_size(
                egui::pos2(right - 158.0, row_top + 8.0),
                Vec2::new(28.0, 28.0),
            );
            let down_rect = Rect::from_min_size(
                egui::pos2(right - 126.0, row_top + 8.0),
                Vec2::new(28.0, 28.0),
            );
            let pin_rect = Rect::from_min_size(
                egui::pos2(right - 94.0, row_top + 8.0),
                Vec2::new(28.0, 28.0),
            );
            let edit_rect = Rect::from_min_size(
                egui::pos2(right - 62.0, row_top + 8.0),
                Vec2::new(28.0, 28.0),
            );
            let delete_rect = Rect::from_min_size(
                egui::pos2(right - 30.0, row_top + 8.0),
                Vec2::new(28.0, 28.0),
            );
            let can_move_up = index > 0;
            let can_move_down = index + 1 < roots.len();
            if self.settings_icon_button(ctx, ui, up_rect, "ArrowUp", can_move_up, false) {
                match move_custom_root(&self.data_dir, &root.id, "up") {
                    Ok(()) => {
                        self.custom_roots = load_custom_roots(&self.data_dir);
                        self.health = None;
                        self.set_status("已调整目录顺序");
                    }
                    Err(error) => self.set_status(format!("移动目录失败：{error}")),
                }
            }
            if self.settings_icon_button(ctx, ui, down_rect, "ArrowDown", can_move_down, false) {
                match move_custom_root(&self.data_dir, &root.id, "down") {
                    Ok(()) => {
                        self.custom_roots = load_custom_roots(&self.data_dir);
                        self.health = None;
                        self.set_status("已调整目录顺序");
                    }
                    Err(error) => self.set_status(format!("移动目录失败：{error}")),
                }
            }
            if self.settings_icon_button(ctx, ui, pin_rect, "ChevronsUp", true, root.pinned) {
                match pin_custom_root(&self.data_dir, &root.id) {
                    Ok(()) => {
                        self.custom_roots = load_custom_roots(&self.data_dir);
                        self.health = None;
                        self.set_status(if root.pinned {
                            "已取消置顶"
                        } else {
                            "目录已置顶"
                        });
                    }
                    Err(error) => self.set_status(format!("置顶目录失败：{error}")),
                }
            }
            let editable = !root.locked && !root.is_builtin;
            if editable {
                if self.settings_icon_button(ctx, ui, edit_rect, "Pencil", true, false) {
                    self.open_custom_root_editor(Some(root.id.clone()));
                }
                if self.settings_icon_button(ctx, ui, delete_rect, "Trash2", true, false) {
                    match delete_custom_root(&self.data_dir, &root.id) {
                        Ok(()) => {
                            self.custom_roots = load_custom_roots(&self.data_dir);
                            self.start_scan();
                            self.health = None;
                            self.set_status(format!("已删除自定义目录：{}", root.name));
                        }
                        Err(error) => self.set_status(format!("删除目录失败：{error}")),
                    }
                }
            } else {
                self.paint_icon(
                    ctx,
                    &painter,
                    "Lock",
                    Rect::from_center_size(delete_rect.center(), Vec2::splat(14.0)),
                    theme.muted_fg().gamma_multiply(0.6),
                );
            }
        }
        let organize_top = card.bottom() - organize_h;
        painter.line_segment(
            [egui::pos2(x, organize_top), egui::pos2(right, organize_top)],
            Stroke::new(1.0, theme.border()),
        );
        painter.text(
            egui::pos2(x, organize_top + 22.0),
            Align2::LEFT_CENTER,
            "按照日期整理文件",
            fonts::bold(13.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(x, organize_top + 44.0),
            Align2::LEFT_CENTER,
            "把根目录下的散落图片整理到日期目录，便于归档查看。",
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        let organize_rect = Rect::from_min_size(
            egui::pos2(right - 140.0, organize_top + 18.0),
            Vec2::new(140.0, 32.0),
        );
        if self.settings_button(ctx, ui, organize_rect, "按日期整理文件", true, false) {
            self.modal = Some(Modal::ConfirmOrganize);
        }
    }

    fn draw_settings_cache(&mut self, ctx: &Context, ui: &mut Ui, card: Rect, theme: &Theme) {
        if self.health.is_none() {
            self.reload_health();
        }
        let painter = ui.painter().with_clip_rect(card);
        let x = card.left() + 24.0;
        let right = card.right() - 24.0;
        self.paint_settings_title(ctx, &painter, card, "ShieldCheck", "目录健康", theme);
        let summary = self.health.clone().unwrap_or_default();
        let cells: [(&str, String); 6] = [
            ("图片总数", summary.total_images.to_string()),
            ("空文件夹", summary.empty_folder_count.to_string()),
            (
                "失效标签引用",
                summary.invalid_tag_reference_count.to_string(),
            ),
            (
                "失效收藏引用",
                summary.invalid_favorite_reference_count.to_string(),
            ),
            (
                "缩略图缓存",
                format!(
                    "{} 个 · {}",
                    summary.thumb_cache_count,
                    format_size(summary.thumb_cache_bytes)
                ),
            ),
            (
                "预览缓存",
                format!(
                    "{} 个 · {}",
                    summary.preview_cache_count,
                    format_size(summary.preview_cache_bytes)
                ),
            ),
        ];
        let cell_w = (right - x - 16.0) / 2.0;
        let cell_h = 54.0;
        let grid_top = card.top() + 52.0;
        for (index, (label, value)) in cells.iter().enumerate() {
            let col = index % 2;
            let row = index / 2;
            let cell = Rect::from_min_size(
                egui::pos2(
                    x + col as f32 * (cell_w + 16.0),
                    grid_top + row as f32 * (cell_h + 10.0),
                ),
                Vec2::new(cell_w, cell_h),
            );
            widgets::fill_rounded(&painter, cell, 10.0, theme.secondary());
            widgets::stroke_rounded(&painter, cell, 10.0, theme.tokens.border.to_color32(), 1.0);
            painter.text(
                egui::pos2(cell.left() + 14.0, cell.center().y),
                Align2::LEFT_CENTER,
                *label,
                fonts::regular(11.5),
                theme.muted_fg(),
            );
            painter.text(
                egui::pos2(cell.right() - 14.0, cell.center().y),
                Align2::RIGHT_CENTER,
                value,
                fonts::bold(12.5),
                theme.fg(),
            );
        }

        let actions_top = grid_top + 3.0 * (cell_h + 10.0) + 6.0;
        let buttons: [(&str, u8); 6] = [
            ("清理预览缓存", 1),
            ("清理空文件夹", 2),
            ("清理失效标签引用", 3),
            ("清理失效收藏引用", 4),
            ("重新扫描", 5),
            ("刷新健康检查", 6),
        ];
        let mut btn_x = x;
        let mut btn_y = actions_top;
        for (label, action) in buttons {
            let width = 34.0 + label.chars().count() as f32 * 12.0;
            if btn_x + width > right && btn_x > x {
                btn_x = x;
                btn_y += 40.0;
            }
            let rect = Rect::from_min_size(egui::pos2(btn_x, btn_y), Vec2::new(width, 32.0));
            let danger = action == 1 || action == 2;
            if self.settings_button(ctx, ui, rect, label, false, danger) {
                match action {
                    1 => self.modal = Some(Modal::ConfirmClearPreviewCache),
                    2 => self.modal = Some(Modal::ConfirmCleanEmptyFolders),
                    _ => self.run_cache_action(ctx, action),
                }
            }
            btn_x += width + 8.0;
        }

        let issues_top = btn_y + 52.0;
        painter.text(
            egui::pos2(x, issues_top),
            Align2::LEFT_CENTER,
            if summary.issues.is_empty() {
                "目录状态良好，没有需要处理的提示。"
            } else {
                "健康提示"
            },
            fonts::bold(12.5),
            if summary.issues.is_empty() {
                theme.muted_fg()
            } else {
                theme.fg()
            },
        );
        let mut issue_y = issues_top + 24.0;
        for issue in summary.issues.iter().take(4) {
            if issue_y > card.bottom() - 16.0 {
                break;
            }
            painter.text(
                egui::pos2(x, issue_y),
                Align2::LEFT_CENTER,
                format!("· {}（{}）", issue.title, issue.count),
                fonts::bold(12.0),
                theme.fg(),
            );
            painter.text(
                egui::pos2(x + 12.0, issue_y + 18.0),
                Align2::LEFT_CENTER,
                &issue.description,
                fonts::regular(11.0),
                theme.muted_fg(),
            );
            issue_y += 44.0;
        }
    }

    pub(crate) fn run_cache_action(&mut self, ctx: &Context, action: u8) {
        let (Some(root), Some(output)) = (self.root_dir.clone(), self.output_dir.clone()) else {
            self.set_status("尚未绑定目录");
            return;
        };
        match action {
            1 => match clear_preview_cache(&self.data_dir) {
                Ok(result) => {
                    self.thumbs.clear();
                    self.thumb_blurs.clear();
                    self.thumb_accents.clear();
                    self.preview = None;
                    self.thumb_failed.clear();
                    self.thumb_requests.clear();
                    self.refresh_page(ctx);
                    self.health = None;
                    self.set_status(format!(
                        "已清理 {} 个预览缓存文件，释放 {}",
                        result.deleted_files,
                        format_size(result.bytes_freed)
                    ));
                }
                Err(error) => self.set_status(format!("清理预览缓存失败：{error}")),
            },
            2 => match clean_empty_folders(&output) {
                Ok(removed) => {
                    self.health = None;
                    self.set_status(format!("已清理 {removed} 个空文件夹"));
                }
                Err(error) => self.set_status(format!("清理空文件夹失败：{error}")),
            },
            3 => match cleanup_tag_references(
                &self.data_dir,
                &root,
                &output,
                Some(&self.app_paths.app_dir),
                &self.custom_roots,
            ) {
                Ok(removed) => {
                    self.image_tags = load_image_tags(&self.data_dir);
                    self.refresh_page(ctx);
                    self.health = None;
                    self.set_status(format!("已清理 {removed} 条失效标签引用"));
                }
                Err(error) => self.set_status(format!("清理标签引用失败：{error}")),
            },
            4 => match cleanup_favorite_references(
                &self.data_dir,
                &root,
                &output,
                Some(&self.app_paths.app_dir),
                &self.custom_roots,
            ) {
                Ok(removed) => {
                    self.favorites = load_favorite_groups(&self.data_dir);
                    self.refresh_page(ctx);
                    self.health = None;
                    self.set_status(format!("已清理 {removed} 条失效收藏引用"));
                }
                Err(error) => self.set_status(format!("清理收藏引用失败：{error}")),
            },
            5 => {
                self.start_scan();
                self.health = None;
                self.set_status("正在重新扫描图库…");
            }
            _ => {
                self.reload_health();
                self.set_status("已刷新健康检查");
            }
        }
    }
}

/// Creates a new favorite group and persists it (used by modal submission).
pub fn create_favorite_group(
    data_dir: &std::path::Path,
    name: &str,
) -> anyhow::Result<FavoriteGroup> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        anyhow::bail!("分组名称不能为空");
    }
    let mut groups = load_favorite_groups(data_dir);
    if groups
        .iter()
        .any(|group| group.name.eq_ignore_ascii_case(trimmed))
    {
        anyhow::bail!("已存在同名分组");
    }
    let group = FavoriteGroup {
        id: generated_id("fav"),
        name: trimmed.to_owned(),
        paths: Vec::new(),
    };
    groups.push(group.clone());
    let saved = normalize_favorite_groups(groups);
    save_favorite_groups(data_dir, saved)?;
    Ok(group)
}
