use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::health::{
    build_directory_health, clean_empty_folders, cleanup_favorite_references,
    cleanup_tag_references, clear_preview_cache,
};
use comfy_core::library::{
    add_custom_root, delete_custom_root, generated_id, load_custom_roots, load_favorite_groups,
    load_image_tags, normalize_favorite_groups, save_favorite_groups, set_custom_root_enabled,
};
use comfy_core::settings::update_settings;
use comfy_core::trash::{delete_trash_item, list_trash, restore_trash, TrashItem};
use comfy_core::types::{FavoriteGroup, DEFAULT_FAVORITE_GROUP_ID};
use comfy_ui::fonts;
use comfy_ui::theme::Theme;
use comfy_ui::tokens;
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
    const ALL: [SettingsSection; 8] = [
        SettingsSection::ToolMenu,
        SettingsSection::Appearance,
        SettingsSection::Performance,
        SettingsSection::Trash,
        SettingsSection::Favorites,
        SettingsSection::Shortcuts,
        SettingsSection::Folders,
        SettingsSection::CacheHealth,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsSection::ToolMenu => "工具菜单",
            SettingsSection::Appearance => "外观",
            SettingsSection::Performance => "性能",
            SettingsSection::Trash => "回收站",
            SettingsSection::Favorites => "收藏夹",
            SettingsSection::Shortcuts => "快捷键",
            SettingsSection::Folders => "文件夹",
            SettingsSection::CacheHealth => "缓存与健康",
        }
    }
}

type BoolField = fn(&mut PrototypeApp) -> &mut bool;

fn cycle_number(options: &[i64], current: i64) -> i64 {
    match options.iter().position(|value| *value == current) {
        Some(index) if index + 1 < options.len() => options[index + 1],
        _ => options[0],
    }
}

impl PrototypeApp {
    pub fn page_size(&self) -> u32 {
        self.perf.page_size.clamp(1, 500) as u32
    }

    pub fn set_status(&mut self, text: impl Into<String>) {
        self.status = Some((text.into(), std::time::Instant::now()));
    }

    pub fn reload_trash(&mut self) {
        self.trash_items = list_trash(&self.app_paths.app_dir, &self.data_dir);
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

    fn paint_row_header(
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
        bg_painter.rect_filled(area, 0.0, theme.background());

        let sidebar_rect =
            Rect::from_min_size(area.min, Vec2::new(self.sidebar_width(), area.height()));
        let main_rect = Rect::from_min_max(egui::pos2(sidebar_rect.right(), area.top()), area.max);
        self.draw_sidebar(ctx, ui, sidebar_rect, "个人中心");

        let painter = ui.painter().with_clip_rect(main_rect);
        let pad = 24.0;
        let left = main_rect.left() + pad;
        let right = main_rect.right() - pad;
        painter.text(
            egui::pos2(left, main_rect.top() + 22.0),
            Align2::LEFT_TOP,
            "个人中心",
            fonts::bold(22.0),
            theme.fg(),
        );
        let binding_text = if self.binding.output_dir.is_empty() {
            "未绑定目录".to_owned()
        } else {
            self.binding.output_dir.clone()
        };
        painter.text(
            egui::pos2(left, main_rect.top() + 54.0),
            Align2::LEFT_TOP,
            format!("{binding_text} · 数据目录：{}", self.data_dir.display()),
            fonts::regular(12.0),
            theme.muted_fg(),
        );

        let tab_y = main_rect.top() + 88.0;
        let mut tab_x = left;
        let tab_w = 112.0;
        for section in SettingsSection::ALL {
            let label = section.label();
            let rect = Rect::from_min_size(egui::pos2(tab_x, tab_y), Vec2::new(tab_w, 34.0));
            let response = ui.interact(rect, Id::unique(("settings-tab", label)), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let active = self.settings_section == section;
            if active {
                widgets::fill_rounded(&painter, rect, 10.0, theme.primary());
            } else if response.hovered() {
                widgets::fill_rounded(&painter, rect, 10.0, theme.accent());
            } else {
                widgets::fill_rounded(&painter, rect, 10.0, theme.secondary());
                widgets::stroke_rounded(&painter, rect, 10.0, theme.tokens.input.to_color32(), 1.0);
            }
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                if active {
                    fonts::bold(12.5)
                } else {
                    fonts::regular(12.5)
                },
                if active {
                    theme.primary_fg()
                } else {
                    theme.fg()
                },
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
                if section == SettingsSection::Trash {
                    self.reload_trash();
                }
                if section == SettingsSection::CacheHealth {
                    self.health = None;
                }
            }
            tab_x += tab_w + 8.0;
        }

        let card = Rect::from_min_max(
            egui::pos2(left, tab_y + 48.0),
            egui::pos2(right, main_rect.bottom() - 20.0),
        );
        widgets::fill_rounded(&painter, card, tokens::RADIUS_XL, theme.card());
        widgets::stroke_rounded(&painter, card, tokens::RADIUS_XL, theme.border(), 1.0);

        match self.settings_section {
            SettingsSection::ToolMenu => self.draw_settings_toolmenu(ctx, ui, card, &theme),
            SettingsSection::Appearance => self.draw_settings_appearance(ctx, ui, card, &theme),
            SettingsSection::Performance => self.draw_settings_performance(ctx, ui, card, &theme),
            SettingsSection::Trash => self.draw_settings_trash(ctx, ui, card, &theme),
            SettingsSection::Favorites => self.draw_settings_favorites(ctx, ui, card, &theme),
            SettingsSection::Shortcuts => self.draw_settings_shortcuts(ctx, ui, card, &theme),
            SettingsSection::Folders => self.draw_settings_folders(ctx, ui, card, &theme),
            SettingsSection::CacheHealth => self.draw_settings_cache(ctx, ui, card, &theme),
        }
    }

    fn draw_settings_appearance(&mut self, ctx: &Context, ui: &mut Ui, card: Rect, theme: &Theme) {
        let painter = ui.painter().with_clip_rect(card);
        let x = card.left() + 24.0;
        let right = card.right() - 24.0;
        painter.text(
            egui::pos2(x, card.top() + 26.0),
            Align2::LEFT_CENTER,
            "外观",
            fonts::bold(14.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(x, card.top() + 52.0),
            Align2::LEFT_CENTER,
            "主题与窗口行为；壁纸与个人资料外观将在后续切片移植。",
            fonts::regular(11.5),
            theme.muted_fg(),
        );

        let mut y = card.top() + 96.0;
        Self::paint_row_header(
            &painter,
            x,
            y,
            "主题",
            "在深色 / 浅色令牌之间切换（仅影响当前会话）",
            theme,
        );
        let dark_active = self.theme.is_dark();
        let dark_rect =
            Rect::from_min_size(egui::pos2(right - 160.0, y - 14.0), Vec2::new(74.0, 30.0));
        let light_rect =
            Rect::from_min_size(egui::pos2(right - 74.0, y - 14.0), Vec2::new(74.0, 30.0));
        if self.settings_button(ctx, ui, dark_rect, "深色", dark_active, false) && !dark_active {
            self.theme = Theme::dark();
            self.theme.apply(ctx);
        }
        if self.settings_button(ctx, ui, light_rect, "浅色", !dark_active, false) && dark_active {
            self.theme = Theme::light();
            self.theme.apply(ctx);
        }
        y += 72.0;
        painter.line_segment(
            [egui::pos2(x, y - 24.0), egui::pos2(right, y - 24.0)],
            Stroke::new(1.0, theme.border()),
        );

        Self::paint_row_header(
            &painter,
            x,
            y,
            "窗口置顶",
            "保持窗口在其他程序之上（写入 settings.json 的 alwaysOnTop）",
            theme,
        );
        let toggle_rect =
            Rect::from_min_size(egui::pos2(right - 46.0, y - 12.0), Vec2::new(46.0, 24.0));
        if self.settings_toggle(ctx, ui, toggle_rect, self.always_on_top) {
            self.always_on_top = !self.always_on_top;
            let on = self.always_on_top;
            match update_settings(&self.data_dir, |settings| settings.always_on_top = on) {
                Ok(_) => self.set_status(if on {
                    "已开启窗口置顶"
                } else {
                    "已取消窗口置顶"
                }),
                Err(error) => self.set_status(format!("保存设置失败：{error}")),
            }
            let level = if on {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
        }
    }

    fn draw_settings_performance(&mut self, ctx: &Context, ui: &mut Ui, card: Rect, theme: &Theme) {
        let painter = ui.painter().with_clip_rect(card);
        let x = card.left() + 24.0;
        let right = card.right() - 24.0;
        painter.text(
            egui::pos2(x, card.top() + 26.0),
            Align2::LEFT_CENTER,
            "性能",
            fonts::bold(14.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(x, card.top() + 52.0),
            Align2::LEFT_CENTER,
            "写入 settings.json 的 galleryPerformance* 字段，与 Go 版兼容。",
            fonts::regular(11.5),
            theme.muted_fg(),
        );

        let mut y = card.top() + 98.0;
        let row_h = 68.0;

        // 性能模式
        Self::paint_row_header(
            &painter,
            x,
            y,
            "图库性能模式",
            "auto：自动判断；standard：标准；performance：优先性能",
            theme,
        );
        let mode_label = match self.perf.mode.as_str() {
            "standard" => "标准",
            "performance" => "高性能",
            _ => "自动",
        };
        let mode_rect =
            Rect::from_min_size(egui::pos2(right - 104.0, y - 16.0), Vec2::new(104.0, 32.0));
        if self.settings_button(ctx, ui, mode_rect, mode_label, false, false) {
            self.perf.mode = match self.perf.mode.as_str() {
                "auto" => "standard".to_owned(),
                "standard" => "performance".to_owned(),
                _ => "auto".to_owned(),
            };
            self.save_performance();
        }
        y += row_h;

        // 分页大小
        Self::paint_row_header(
            &painter,
            x,
            y,
            "图库分页大小",
            "每页加载的图片数量（12 / 24 / 50 / 100）",
            theme,
        );
        let page_rect =
            Rect::from_min_size(egui::pos2(right - 104.0, y - 16.0), Vec2::new(104.0, 32.0));
        if self.settings_button(
            ctx,
            ui,
            page_rect,
            &format!("{} 张", self.perf.page_size),
            false,
            false,
        ) {
            self.perf.page_size = cycle_number(&[12, 24, 50, 100], self.perf.page_size);
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.save_performance();
            self.refresh_page(ctx);
        }
        y += row_h;

        // 初始批量大小
        Self::paint_row_header(
            &painter,
            x,
            y,
            "初始批量大小",
            "首屏统计与预热的批次大小（30 / 60 / 120 / 200）",
            theme,
        );
        let batch_rect =
            Rect::from_min_size(egui::pos2(right - 104.0, y - 16.0), Vec2::new(104.0, 32.0));
        if self.settings_button(
            ctx,
            ui,
            batch_rect,
            &format!("{} 张", self.perf.initial_batch_size),
            false,
            false,
        ) {
            self.perf.initial_batch_size =
                cycle_number(&[30, 60, 120, 200], self.perf.initial_batch_size);
            self.save_performance();
        }
        y += row_h;

        let toggles: [(&str, &str, BoolField); 3] = [
            (
                "优先使用缩略图",
                "列表卡片优先加载 640px 缩略图而不是原图",
                |app| &mut app.perf.thumb_preferred,
            ),
            (
                "后台预热预览变体",
                "后台预生成 1600px 预览缓存，打开灯箱更快",
                |app| &mut app.perf.background_variant_warmup,
            ),
            (
                "延迟元数据加载",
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
                self.save_performance();
            }
            y += row_h;
        }
    }

    fn draw_settings_trash(&mut self, ctx: &Context, ui: &mut Ui, card: Rect, theme: &Theme) {
        let painter = ui.painter().with_clip_rect(card);
        let x = card.left() + 24.0;
        let right = card.right() - 24.0;
        painter.text(
            egui::pos2(x, card.top() + 26.0),
            Align2::LEFT_CENTER,
            "回收站",
            fonts::bold(14.0),
            theme.fg(),
        );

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
        y += 26.0;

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
            let name_galley = widgets::single_line(
                &painter,
                &item.filename,
                fonts::bold(12.0),
                theme.fg(),
                right - x - 200.0,
            );
            painter.galley(egui::pos2(x, row_top + 8.0), name_galley, theme.fg());
            let sub = widgets::single_line(
                &painter,
                &format!("{} · {}", item.original_path, item.deleted_at),
                fonts::regular(10.5),
                theme.muted_fg(),
                right - x - 200.0,
            );
            painter.galley(egui::pos2(x, row_top + 26.0), sub, theme.muted_fg());

            let restore_rect = Rect::from_min_size(
                egui::pos2(right - 132.0, row_top + 9.0),
                Vec2::new(60.0, 28.0),
            );
            let delete_rect = Rect::from_min_size(
                egui::pos2(right - 66.0, row_top + 9.0),
                Vec2::new(60.0, 28.0),
            );
            if self.settings_button(ctx, ui, restore_rect, "恢复", false, false) {
                self.restore_trash_item(&item.filename);
            }
            if self.settings_button(ctx, ui, delete_rect, "删除", false, true) {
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
        painter.text(
            egui::pos2(x, card.top() + 26.0),
            Align2::LEFT_CENTER,
            "收藏夹",
            fonts::bold(14.0),
            theme.fg(),
        );
        let groups: Vec<FavoriteGroup> = self.favorites.clone();
        let total_paths: usize = groups.iter().map(|group| group.paths.len()).sum();
        painter.text(
            egui::pos2(x, card.top() + 52.0),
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
            if group.id != DEFAULT_FAVORITE_GROUP_ID {
                let delete_rect =
                    Rect::from_min_size(egui::pos2(right - 66.0, y - 14.0), Vec2::new(66.0, 30.0));
                if self.settings_button(ctx, ui, delete_rect, "删除", false, true) {
                    let mut next = load_favorite_groups(&self.data_dir);
                    next.retain(|entry| entry.id != group.id);
                    match save_favorite_groups(&self.data_dir, normalize_favorite_groups(next)) {
                        Ok(()) => {
                            self.favorites = load_favorite_groups(&self.data_dir);
                            self.set_status(format!("已删除分组：{}", group.name));
                            if self.gate == crate::GateScreen::Gallery {
                                self.refresh_page(ctx);
                            }
                        }
                        Err(error) => self.set_status(format!("删除分组失败：{error}")),
                    }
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
        painter.text(
            egui::pos2(x, card.top() + 26.0),
            Align2::LEFT_CENTER,
            "文件夹",
            fonts::bold(14.0),
            theme.fg(),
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
            if let Some(root_dir) = self.root_dir.clone() {
                if let Some(picked) = comfy_platform::pick_folder("选择自定义根目录") {
                    match add_custom_root(&self.data_dir, &root_dir, &picked.to_string_lossy(), "")
                    {
                        Ok(root) => {
                            self.set_status(format!("已添加自定义目录：{}", root.name));
                            self.custom_roots = load_custom_roots(&self.data_dir);
                            self.start_scan();
                            self.health = None;
                        }
                        Err(error) => self.set_status(format!("添加目录失败：{error}")),
                    }
                }
            } else {
                self.set_status("请先绑定 output 目录");
            }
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
            } else {
                root.name.clone()
            };
            let name_galley = widgets::single_line(
                &painter,
                &name,
                fonts::bold(12.0),
                theme.fg(),
                right - x - 180.0,
            );
            painter.galley(egui::pos2(x, row_top + 7.0), name_galley, theme.fg());
            let sub = widgets::single_line(
                &painter,
                &format!("路径：{}", root.path),
                fonts::regular(10.5),
                theme.muted_fg(),
                right - x - 180.0,
            );
            painter.galley(egui::pos2(x, row_top + 25.0), sub, theme.muted_fg());

            let toggle_rect = Rect::from_min_size(
                egui::pos2(right - 122.0, row_top + 10.0),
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
            if !root.locked && !root.is_builtin {
                let delete_rect = Rect::from_min_size(
                    egui::pos2(right - 66.0, row_top + 8.0),
                    Vec2::new(66.0, 28.0),
                );
                if self.settings_button(ctx, ui, delete_rect, "删除", false, true) {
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
        painter.text(
            egui::pos2(x, card.top() + 26.0),
            Align2::LEFT_CENTER,
            "缓存与健康",
            fonts::bold(14.0),
            theme.fg(),
        );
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
                self.run_cache_action(ctx, action);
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

    fn run_cache_action(&mut self, ctx: &Context, action: u8) {
        let (Some(root), Some(output)) = (self.root_dir.clone(), self.output_dir.clone()) else {
            self.set_status("尚未绑定目录");
            return;
        };
        match action {
            1 => match clear_preview_cache(&self.data_dir) {
                Ok(result) => {
                    self.thumbs.clear();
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
