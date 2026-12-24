use std::time::UNIX_EPOCH;

use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::appearance::{
    clear_user_profile_image, clear_wallpaper_image, normalize_wallpaper_config,
    resolve_profile_asset_path, resolve_wallpaper_asset_path, save_user_profile, save_wallpaper,
    select_user_profile_image, select_wallpaper_image, WallpaperConfig, DEFAULT_WALLPAPER_DIM,
    DEFAULT_WALLPAPER_FIT, DEFAULT_WALLPAPER_SURFACE_ALPHA, PROFILE_START_PAGES,
};
use comfy_core::ui_state::save_theme_preference;
use comfy_media::variants::{
    blur_decoded, decode_scaled_rgba, AVATAR_MAX_DIMENSION, WALLPAPER_MAX_DIMENSION,
};
use comfy_ui::fonts;
use comfy_ui::theme::{Theme, ThemeMode};
use comfy_ui::widgets;

use crate::proto_common::cover_uv;
use crate::PrototypeApp;

pub(crate) fn profile_initials(name: &str) -> String {
    let plain: String = name.chars().filter(|ch| !ch.is_whitespace()).collect();
    let initials: String = plain.chars().take(2).collect();
    if initials.is_empty() {
        "作者".to_owned()
    } else {
        initials.to_uppercase()
    }
}

pub(crate) fn start_page_label(value: &str) -> &'static str {
    match value {
        "statistics" => "数据视界",
        "profile" => "个人中心",
        "favorites" => "收藏夹",
        "documentation" => "使用文档",
        "output" => "默认目录",
        _ => "工作台总览",
    }
}

fn next_start_page(current: &str) -> &'static str {
    let index = PROFILE_START_PAGES
        .iter()
        .position(|value| *value == current)
        .unwrap_or(0);
    PROFILE_START_PAGES[(index + 1) % PROFILE_START_PAGES.len()]
}

pub(crate) fn fit_label(value: &str) -> &'static str {
    match value {
        "contain" => "完整",
        "auto" => "原始",
        _ => "铺满",
    }
}

pub(crate) fn appearance_input(
    ui: &mut Ui,
    rect: Rect,
    value: &mut String,
    placeholder: &str,
    id: &str,
    theme: &Theme,
    max_chars: Option<usize>,
) -> bool {
    let frame = egui::Frame::NONE
        .fill(theme.background())
        .stroke(Stroke::new(1.0, theme.tokens.input.to_color32()))
        .corner_radius(9.0)
        .inner_margin(egui::Margin::symmetric(10, 7));
    let mut edit = egui::TextEdit::singleline(value)
        .id(Id::unique(("appearance-input", id)))
        .frame(frame)
        .desired_width(f32::INFINITY)
        .font(fonts::regular(12.0))
        .text_color(theme.fg())
        .hint_text(egui::RichText::new(placeholder).color(theme.muted_fg()));
    if let Some(limit) = max_chars {
        edit = edit.char_limit(limit);
    }
    ui.put(rect, edit).changed()
}

pub(crate) fn appearance_multiline(
    ui: &mut Ui,
    rect: Rect,
    value: &mut String,
    placeholder: &str,
    id: &str,
    theme: &Theme,
    max_chars: Option<usize>,
) -> bool {
    let frame = egui::Frame::NONE
        .fill(theme.background())
        .stroke(Stroke::new(1.0, theme.tokens.input.to_color32()))
        .corner_radius(9.0)
        .inner_margin(egui::Margin::symmetric(10, 8));
    let mut edit = egui::TextEdit::multiline(value)
        .id(Id::unique(("appearance-multiline", id)))
        .frame(frame)
        .desired_width(f32::INFINITY)
        .desired_rows(3)
        .font(fonts::regular(12.0))
        .text_color(theme.fg())
        .hint_text(egui::RichText::new(placeholder).color(theme.muted_fg()));
    if let Some(limit) = max_chars {
        edit = edit.char_limit(limit);
    }
    ui.put(rect, edit).changed()
}

impl PrototypeApp {
    pub fn apply_theme(&mut self, ctx: &Context) {
        let active = self.wallpaper.enabled && !self.wallpaper.image_path.is_empty();
        self.theme
            .set_wallpaper(active, self.wallpaper.surface_alpha as f32);
        self.theme.apply(ctx);
    }

    pub fn set_theme_mode(&mut self, ctx: &Context, mode: ThemeMode) {
        self.theme.set_mode(mode);
        self.apply_theme(ctx);
        let value = if mode == ThemeMode::Dark {
            "dark"
        } else {
            "light"
        };
        if let Err(error) = save_theme_preference(&self.data_dir, value) {
            self.set_status(format!("保存主题失败：{error}"));
        }
    }

    pub fn toggle_theme(&mut self, ctx: &Context) {
        let next = if self.theme.is_dark() {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        self.set_theme_mode(ctx, next);
    }

    pub fn reload_wallpaper_textures(&mut self, ctx: &Context) {
        if self.wallpaper.image_path.is_empty() {
            self.wallpaper_texture = None;
            self.wallpaper_blur_texture = None;
            self.wallpaper_texture_key.clear();
            self.wallpaper_load_failed = false;
            return;
        }
        let key = format!(
            "{}:{}:{}",
            self.wallpaper.image_path, self.wallpaper.version, self.wallpaper.blur
        );
        if self.wallpaper_texture_key == key && self.wallpaper_texture.is_some() {
            return;
        }
        self.wallpaper_texture = None;
        self.wallpaper_blur_texture = None;
        self.wallpaper_texture_key = key.clone();
        self.wallpaper_load_failed = false;
        let Ok(path) = resolve_wallpaper_asset_path(&self.data_dir, &self.wallpaper.image_path)
        else {
            self.wallpaper_load_failed = true;
            return;
        };
        let decoded = match decode_scaled_rgba(
            &path,
            WALLPAPER_MAX_DIMENSION,
            image::imageops::FilterType::CatmullRom,
        ) {
            Ok(decoded) => decoded,
            Err(_) => {
                self.wallpaper_load_failed = true;
                return;
            }
        };
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [decoded.width as usize, decoded.height as usize],
            &decoded.rgba,
        );
        let handle = ctx.load_texture(
            format!("wallpaper:{key}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        self.wallpaper_texture = Some(handle);
        if self.wallpaper.blur {
            if let Ok(blurred) = blur_decoded(&decoded) {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [blurred.width as usize, blurred.height as usize],
                    &blurred.rgba,
                );
                let handle = ctx.load_texture(
                    format!("wallpaper-blur:{key}"),
                    image,
                    egui::TextureOptions::LINEAR,
                );
                self.wallpaper_blur_texture = Some(handle);
            }
        }
    }

    pub fn reload_profile_avatar(&mut self, ctx: &Context) {
        if self.profile.image_path.is_empty() {
            self.profile_avatar_texture = None;
            self.profile_avatar_key.clear();
            return;
        }
        let Ok(path) = resolve_profile_asset_path(&self.data_dir, &self.profile.image_path) else {
            self.profile_avatar_texture = None;
            self.profile_avatar_key.clear();
            return;
        };
        let mtime = std::fs::metadata(&path)
            .ok()
            .and_then(|metadata| metadata.modified().ok())
            .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let key = format!("{}:{mtime}", self.profile.image_path);
        if self.profile_avatar_key == key && self.profile_avatar_texture.is_some() {
            return;
        }
        self.profile_avatar_texture = None;
        self.profile_avatar_key = key.clone();
        let Ok(decoded) = decode_scaled_rgba(
            &path,
            AVATAR_MAX_DIMENSION,
            image::imageops::FilterType::CatmullRom,
        ) else {
            return;
        };
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [decoded.width as usize, decoded.height as usize],
            &decoded.rgba,
        );
        let handle = ctx.load_texture(format!("avatar:{key}"), image, egui::TextureOptions::LINEAR);
        self.profile_avatar_texture = Some(handle);
    }

    pub fn draw_wallpaper_background(&self, ui: &Ui, full: Rect) {
        if !self.theme.has_wallpaper {
            widgets::set_backdrop(None);
            return;
        }
        let painter = ui.painter();
        painter.rect_filled(full, 0.0, self.theme.tokens.background_base.to_color32());
        let mut image_rect = full;
        let mut uv_rect = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        if let Some(handle) = self.wallpaper_texture.as_ref() {
            let size = handle.resolution_vec2();
            match self.wallpaper.fit.as_str() {
                "contain" => {
                    let scale = (full.width() / size.x.max(1.0))
                        .min(full.height() / size.y.max(1.0))
                        .max(0.01);
                    image_rect = Rect::from_center_size(full.center(), size * scale);
                }
                "auto" => {
                    image_rect = Rect::from_center_size(full.center(), size);
                }
                _ => {
                    uv_rect = cover_uv(size, full.size());
                }
            }
            painter.image(handle.id(), image_rect, uv_rect, Color32::WHITE);
        }
        if self.wallpaper.dim > 0.0 {
            let alpha = (self.wallpaper.dim.clamp(0.0, 1.0) * 255.0).round() as u8;
            painter.rect_filled(full, 0.0, Color32::from_black_alpha(alpha));
        }
        if self.wallpaper.blur {
            if let Some(blur_handle) = self.wallpaper_blur_texture.as_ref() {
                let factor = (1.0 - self.wallpaper.dim.clamp(0.0, 1.0)) as f32;
                let tint_value = (factor * 255.0).round() as u8;
                let base = self.theme.tokens.background_base.to_color32();
                let base = Color32::from_rgb(
                    (base.r() as f32 * factor).round() as u8,
                    (base.g() as f32 * factor).round() as u8,
                    (base.b() as f32 * factor).round() as u8,
                );
                widgets::set_backdrop(Some(widgets::Backdrop {
                    texture: blur_handle.id(),
                    image_rect,
                    uv_rect,
                    tint: Color32::from_rgb(tint_value, tint_value, tint_value),
                    base,
                }));
            } else {
                widgets::set_backdrop(None);
            }
        } else {
            widgets::set_backdrop(None);
        }
    }

    pub(crate) fn save_wallpaper_now(&mut self, ctx: &Context) {
        match save_wallpaper(&self.data_dir, self.wallpaper.clone()) {
            Ok(saved) => {
                self.wallpaper = saved;
                self.apply_theme(ctx);
                self.reload_wallpaper_textures(ctx);
            }
            Err(error) => self.set_status(format!("保存壁纸设置失败：{error}")),
        }
    }

    pub(crate) fn mutate_wallpaper(
        &mut self,
        ctx: &Context,
        mutate: impl FnOnce(&mut WallpaperConfig),
    ) {
        mutate(&mut self.wallpaper);
        self.wallpaper = normalize_wallpaper_config(self.wallpaper.clone());
        self.apply_theme(ctx);
        self.reload_wallpaper_textures(ctx);
    }

    pub fn select_wallpaper_now(&mut self, ctx: &Context) {
        let Some(path) =
            comfy_platform::pick_file("选择一张壁纸图片", &["png", "jpg", "jpeg", "webp", "gif"])
        else {
            return;
        };
        match select_wallpaper_image(&self.data_dir, &path) {
            Ok(saved) => {
                self.wallpaper = saved;
                self.apply_theme(ctx);
                self.reload_wallpaper_textures(ctx);
                self.set_status("壁纸已更新");
            }
            Err(error) => self.set_status(format!("选择壁纸失败: {error}")),
        }
    }

    pub fn clear_wallpaper_now(&mut self, ctx: &Context) {
        match clear_wallpaper_image(&self.data_dir) {
            Ok(saved) => {
                self.wallpaper = saved;
                self.apply_theme(ctx);
                self.reload_wallpaper_textures(ctx);
                self.set_status("壁纸已移除");
            }
            Err(error) => self.set_status(format!("移除失败: {error}")),
        }
    }

    pub fn reset_wallpaper_appearance_now(&mut self, ctx: &Context) {
        self.wallpaper.fit = DEFAULT_WALLPAPER_FIT.to_owned();
        self.wallpaper.dim = DEFAULT_WALLPAPER_DIM;
        self.wallpaper.surface_alpha = DEFAULT_WALLPAPER_SURFACE_ALPHA;
        self.wallpaper.blur = false;
        self.wallpaper = normalize_wallpaper_config(self.wallpaper.clone());
        self.apply_theme(ctx);
        self.reload_wallpaper_textures(ctx);
        self.save_wallpaper_now(ctx);
        self.set_status("已恢复默认壁纸外观");
    }

    pub fn sync_profile_goal_draft(&mut self) {
        self.profile_goal_draft = self.profile.daily_goal.to_string();
    }

    pub fn save_profile_now(&mut self, _ctx: &Context) {
        match save_user_profile(&self.data_dir, self.profile.clone()) {
            Ok(saved) => {
                self.profile = saved.clone();
                self.profile_saved = saved;
                self.sync_profile_goal_draft();
                self.set_status("个人资料已保存");
            }
            Err(error) => self.set_status(format!("保存失败: {error}")),
        }
    }

    pub fn reset_profile_draft(&mut self) {
        self.profile = self.profile_saved.clone();
        self.sync_profile_goal_draft();
    }

    pub fn select_profile_image_now(&mut self, ctx: &Context) {
        let Some(path) = comfy_platform::pick_file(
            "选择一张新的头像图片",
            &["png", "jpg", "jpeg", "webp", "gif"],
        ) else {
            return;
        };
        match select_user_profile_image(&self.data_dir, &path) {
            Ok(saved) => {
                self.profile = saved.clone();
                self.profile_saved = saved;
                self.sync_profile_goal_draft();
                self.reload_profile_avatar(ctx);
                self.set_status("个人图片已更新");
            }
            Err(error) => self.set_status(format!("上传失败: {error}")),
        }
    }

    pub fn clear_profile_image_now(&mut self, ctx: &Context) {
        match clear_user_profile_image(&self.data_dir) {
            Ok(saved) => {
                self.profile = saved.clone();
                self.profile_saved = saved;
                self.sync_profile_goal_draft();
                self.reload_profile_avatar(ctx);
                self.set_status("个人图片已清除");
            }
            Err(error) => self.set_status(format!("清除失败: {error}")),
        }
    }

    pub fn copy_profile_website(&mut self, ctx: &Context) {
        let website = self.profile.website.trim().to_owned();
        if website.is_empty() {
            return;
        }
        ctx.copy_text(website);
        self.set_status("链接已复制");
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn appearance_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        primary: bool,
        enabled: bool,
        id: &str,
        theme: &Theme,
    ) -> bool {
        let response = ui.interact(
            rect,
            Id::unique(("appearance-btn", id)),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        if enabled && response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let painter = ui.painter().clone();
        let (bg, fg, border) = if !enabled {
            (
                theme.secondary().gamma_multiply(0.55),
                theme.muted_fg().gamma_multiply(0.7),
                theme.tokens.input.to_color32().gamma_multiply(0.5),
            )
        } else if primary {
            (
                if response.hovered() {
                    theme.primary().gamma_multiply(0.92)
                } else {
                    theme.primary()
                },
                theme.primary_fg(),
                theme.primary(),
            )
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
        enabled && response.clicked()
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn appearance_toggle(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        on: bool,
        enabled: bool,
        id: &str,
        theme: &Theme,
    ) -> bool {
        let response = ui.interact(
            rect,
            Id::unique(("appearance-toggle", id)),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        if enabled && response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let painter = ui.painter().clone();
        let track = if !enabled {
            theme.muted().gamma_multiply(0.55)
        } else if on {
            theme.primary()
        } else {
            theme.muted()
        };
        widgets::fill_rounded(&painter, rect, rect.height() / 2.0, track);
        let knob_radius = rect.height() / 2.0 - 3.0;
        let knob_x = if on {
            rect.right() - rect.height() / 2.0
        } else {
            rect.left() + rect.height() / 2.0
        };
        let knob = if !enabled {
            theme.muted_fg().gamma_multiply(0.6)
        } else if on {
            theme.primary_fg()
        } else {
            theme.muted_fg()
        };
        painter.circle_filled(egui::pos2(knob_x, rect.center().y), knob_radius, knob);
        enabled && response.clicked()
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn appearance_slider(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        value: &mut f64,
        min: f64,
        max: f64,
        step: f64,
        enabled: bool,
        id: &str,
        theme: &Theme,
    ) -> (bool, bool) {
        let response = ui.interact(
            rect,
            Id::unique(("appearance-slider", id)),
            if enabled {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            },
        );
        if enabled && response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let painter = ui.painter().with_clip_rect(rect);
        let track_h = 6.0;
        let track = Rect::from_min_size(
            egui::pos2(rect.left() + 8.0, rect.center().y - track_h / 2.0),
            Vec2::new((rect.width() - 16.0).max(1.0), track_h),
        );
        widgets::fill_rounded(
            &painter,
            track,
            3.0,
            if enabled {
                theme.muted()
            } else {
                theme.muted().gamma_multiply(0.5)
            },
        );
        let ratio = ((*value - min) / (max - min)).clamp(0.0, 1.0) as f32;
        let thumb_x = track.left() + track.width() * ratio;
        let fill = Rect::from_min_max(track.min, egui::pos2(thumb_x, track.bottom()));
        widgets::fill_rounded(
            &painter,
            fill,
            3.0,
            if enabled {
                theme.primary()
            } else {
                theme.muted_fg()
            },
        );
        let thumb_center = egui::pos2(thumb_x, track.center().y);
        painter.circle_filled(
            thumb_center,
            8.0,
            if enabled {
                theme.background()
            } else {
                theme.muted()
            },
        );
        painter.circle_stroke(
            thumb_center,
            8.0,
            Stroke::new(
                2.0,
                if enabled {
                    theme.primary()
                } else {
                    theme.muted_fg()
                },
            ),
        );
        let mut changed = false;
        if enabled && (response.dragged() || response.clicked()) {
            if let Some(pointer) = ctx.input(|input| input.pointer.interact_pos()) {
                let ratio =
                    ((pointer.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0) as f64;
                let raw = min + ratio * (max - min);
                let stepped = ((raw / step).round() * step).clamp(min, max);
                if (stepped - *value).abs() > 1e-9 {
                    *value = stepped;
                    changed = true;
                }
            }
        }
        let finished = response.drag_stopped() || response.clicked();
        (changed, finished)
    }

    pub(crate) fn draw_settings_appearance(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        card: Rect,
        theme: &Theme,
    ) {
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
            "主题、背景壁纸与个人资料；写入 settings.json 与 data/ui-state.json，与 Go 版兼容。",
            fonts::regular(11.5),
            theme.muted_fg(),
        );

        let gap = 24.0;
        let col_w = ((right - x - gap) / 2.0).max(200.0);
        let left_right = x + col_w;
        let right_left = left_right + gap;
        let mid = right_left;

        // Top strip: theme (left half) + always-on-top (right half)
        let top_y = card.top() + 94.0;
        Self::paint_row_header(
            &painter,
            x,
            top_y,
            "界面主题",
            "当前为深色 / 浅色模式，切换后立即生效并持久化",
            theme,
        );
        let dark_active = self.theme.is_dark();
        let dark_rect = Rect::from_min_size(
            egui::pos2(left_right - 152.0, top_y - 15.0),
            Vec2::new(72.0, 30.0),
        );
        let light_rect = Rect::from_min_size(
            egui::pos2(left_right - 72.0, top_y - 15.0),
            Vec2::new(72.0, 30.0),
        );
        if self.appearance_button(
            ctx,
            ui,
            dark_rect,
            "深色",
            dark_active,
            true,
            "theme-dark",
            theme,
        ) && !dark_active
        {
            self.set_theme_mode(ctx, ThemeMode::Dark);
        }
        if self.appearance_button(
            ctx,
            ui,
            light_rect,
            "浅色",
            !dark_active,
            true,
            "theme-light",
            theme,
        ) && dark_active
        {
            self.set_theme_mode(ctx, ThemeMode::Light);
        }

        Self::paint_row_header(
            &painter,
            mid,
            top_y,
            "窗口置顶",
            "保持窗口在其他程序之上（写入 settings.json 的 alwaysOnTop）",
            theme,
        );
        let toggle_rect = Rect::from_min_size(
            egui::pos2(right - 46.0, top_y - 12.0),
            Vec2::new(46.0, 24.0),
        );
        if self.appearance_toggle(
            ctx,
            ui,
            toggle_rect,
            self.always_on_top,
            true,
            "always-on-top",
            theme,
        ) {
            self.always_on_top = !self.always_on_top;
            let on = self.always_on_top;
            match comfy_core::settings::update_settings(&self.data_dir, |settings| {
                settings.always_on_top = on
            }) {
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
        painter.line_segment(
            [egui::pos2(x, top_y + 44.0), egui::pos2(right, top_y + 44.0)],
            Stroke::new(1.0, theme.border()),
        );

        let col_top = top_y + 64.0;
        self.draw_appearance_profile(ctx, ui, x, left_right, col_top, card.bottom(), theme);
        self.draw_appearance_wallpaper(ctx, ui, right_left, right, col_top, card.bottom(), theme);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_appearance_profile(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        left: f32,
        right: f32,
        top: f32,
        card_bottom: f32,
        theme: &Theme,
    ) {
        let painter = ui.painter().with_clip_rect(Rect::from_min_max(
            egui::pos2(left, top - 24.0),
            egui::pos2(right, card_bottom),
        ));
        painter.text(
            egui::pos2(left, top),
            Align2::LEFT_CENTER,
            "个人资料",
            fonts::bold(13.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left, top + 20.0),
            Align2::LEFT_CENTER,
            "个人中心展示的昵称、简介与头像；写入 settings.json 的 userProfile。",
            fonts::regular(11.0),
            theme.muted_fg(),
        );

        let mut y = top + 48.0;
        let avatar_rect = Rect::from_min_size(egui::pos2(left, y), Vec2::splat(64.0));
        widgets::fill_rounded(&painter, avatar_rect, 14.0, theme.muted());
        let avatar_tex = self.profile_avatar_texture.clone();
        if let Some(handle) = avatar_tex {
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
                fonts::bold(22.0),
                theme.fg(),
            );
        }
        widgets::stroke_rounded(&painter, avatar_rect, 14.0, theme.border(), 1.0);

        let field_left = left + 80.0;
        let field_w = right - field_left;
        painter.text(
            egui::pos2(field_left, y + 2.0),
            Align2::LEFT_CENTER,
            "昵称",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let name_rect =
            Rect::from_min_size(egui::pos2(field_left, y + 14.0), Vec2::new(field_w, 32.0));
        appearance_input(
            ui,
            name_rect,
            &mut self.profile.display_name,
            "例如：秋玖 / Studio Q",
            "profile-name",
            theme,
            Some(24),
        );
        let select_avatar_rect =
            Rect::from_min_size(egui::pos2(field_left, y + 52.0), Vec2::new(88.0, 26.0));
        if self.appearance_button(
            ctx,
            ui,
            select_avatar_rect,
            if self.profile.image_path.is_empty() {
                "选择头像"
            } else {
                "更换头像"
            },
            false,
            true,
            "profile-avatar-select",
            theme,
        ) {
            self.select_profile_image_now(ctx);
        }
        let clear_avatar_rect = Rect::from_min_size(
            egui::pos2(select_avatar_rect.right() + 8.0, y + 52.0),
            Vec2::new(80.0, 26.0),
        );
        if self.appearance_button(
            ctx,
            ui,
            clear_avatar_rect,
            "清除图片",
            false,
            !self.profile.image_path.is_empty(),
            "profile-avatar-clear",
            theme,
        ) {
            self.clear_profile_image_now(ctx);
        }
        y += 84.0;

        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "一句话简介",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let headline_rect =
            Rect::from_min_size(egui::pos2(left, y + 12.0), Vec2::new(right - left, 32.0));
        appearance_input(
            ui,
            headline_rect,
            &mut self.profile.headline,
            "写一句你希望首页看到的话",
            "profile-headline",
            theme,
            Some(60),
        );
        y += 54.0;

        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "个人说明",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let bio_rect =
            Rect::from_min_size(egui::pos2(left, y + 12.0), Vec2::new(right - left, 64.0));
        appearance_multiline(
            ui,
            bio_rect,
            &mut self.profile.bio,
            "写一点你的工作流偏好、创作方向，或者你希望这套图库怎么服务你。",
            "profile-bio",
            theme,
            Some(180),
        );
        y += 86.0;

        let location_w = ((right - left) * 0.62).max(120.0);
        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "所在地",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let location_rect =
            Rect::from_min_size(egui::pos2(left, y + 12.0), Vec2::new(location_w, 32.0));
        appearance_input(
            ui,
            location_rect,
            &mut self.profile.location,
            "例如：上海 / Remote",
            "profile-location",
            theme,
            Some(24),
        );
        let goal_left = left + location_w + 16.0;
        painter.text(
            egui::pos2(goal_left, y),
            Align2::LEFT_CENTER,
            "每日目标",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let goal_rect = Rect::from_min_size(egui::pos2(goal_left, y + 12.0), Vec2::new(84.0, 32.0));
        if appearance_input(
            ui,
            goal_rect,
            &mut self.profile_goal_draft,
            "12",
            "profile-goal",
            theme,
            Some(3),
        ) {
            let parsed = self.profile_goal_draft.trim().parse::<i64>().unwrap_or(0);
            self.profile.daily_goal = parsed.clamp(0, 999);
        }
        y += 54.0;

        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "主页 / 链接",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let website_rect = Rect::from_min_size(
            egui::pos2(left, y + 12.0),
            Vec2::new((right - left - 70.0).max(80.0), 32.0),
        );
        appearance_input(
            ui,
            website_rect,
            &mut self.profile.website,
            "https://example.com 或社媒主页",
            "profile-website",
            theme,
            Some(120),
        );
        let copy_rect =
            Rect::from_min_size(egui::pos2(right - 62.0, y + 12.0), Vec2::new(62.0, 32.0));
        if self.appearance_button(
            ctx,
            ui,
            copy_rect,
            "复制",
            false,
            !self.profile.website.trim().is_empty(),
            "profile-copy-website",
            theme,
        ) {
            self.copy_profile_website(ctx);
        }
        y += 54.0;

        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "默认进入页",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let start_rect = Rect::from_min_size(egui::pos2(left, y + 12.0), Vec2::new(180.0, 32.0));
        if self.appearance_button(
            ctx,
            ui,
            start_rect,
            start_page_label(&self.profile.preferred_start_page),
            false,
            true,
            "profile-start-page",
            theme,
        ) {
            self.profile.preferred_start_page =
                next_start_page(&self.profile.preferred_start_page).to_owned();
        }
        painter.text(
            egui::pos2(start_rect.right() + 12.0, y + 28.0),
            Align2::LEFT_CENTER,
            "点击切换默认进入页",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        y += 54.0;

        let dirty = self.profile != self.profile_saved;
        let save_rect = Rect::from_min_size(egui::pos2(left, y), Vec2::new(96.0, 32.0));
        if self.appearance_button(
            ctx,
            ui,
            save_rect,
            "保存资料",
            true,
            dirty,
            "profile-save",
            theme,
        ) {
            self.save_profile_now(ctx);
        }
        let reset_rect = Rect::from_min_size(
            egui::pos2(save_rect.right() + 8.0, y),
            Vec2::new(110.0, 32.0),
        );
        if self.appearance_button(
            ctx,
            ui,
            reset_rect,
            "恢复上次保存",
            false,
            dirty,
            "profile-reset",
            theme,
        ) {
            self.reset_profile_draft();
        }
        painter.text(
            egui::pos2(reset_rect.right() + 12.0, y + 16.0),
            Align2::LEFT_CENTER,
            if dirty {
                "你有未保存的修改。"
            } else {
                "资料已与本地配置同步。"
            },
            fonts::regular(10.5),
            theme.muted_fg(),
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_appearance_wallpaper(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        left: f32,
        right: f32,
        top: f32,
        card_bottom: f32,
        theme: &Theme,
    ) {
        let painter = ui.painter().with_clip_rect(Rect::from_min_max(
            egui::pos2(left, top - 24.0),
            egui::pos2(right, card_bottom),
        ));
        painter.text(
            egui::pos2(left, top),
            Align2::LEFT_CENTER,
            "背景壁纸",
            fonts::bold(13.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left, top + 20.0),
            Align2::LEFT_CENTER,
            "给整个界面铺一张底图，侧栏、卡片和浮层会半透明地透出它。",
            fonts::regular(11.0),
            theme.muted_fg(),
        );

        let has_image = !self.wallpaper.image_path.is_empty();
        let content_top = top + 48.0;
        let preview_rect =
            Rect::from_min_size(egui::pos2(left, content_top), Vec2::new(256.0, 160.0));
        widgets::fill_rounded(&painter, preview_rect, 14.0, theme.muted());
        let wallpaper_tex = self.wallpaper_texture.clone();
        if let Some(handle) = wallpaper_tex {
            let uv = cover_uv(handle.resolution_vec2(), preview_rect.size());
            let image_painter = ui.painter().with_clip_rect(preview_rect);
            image_painter.image(handle.id(), preview_rect, uv, Color32::WHITE);
            if !self.wallpaper.enabled {
                image_painter.rect_filled(preview_rect, 0.0, Color32::from_black_alpha(120));
                image_painter.text(
                    preview_rect.center(),
                    Align2::CENTER_CENTER,
                    "已停用，点下方开关启用",
                    fonts::regular(11.0),
                    Color32::from_white_alpha(230),
                );
            }
        } else {
            self.paint_icon(
                ctx,
                &painter,
                "ImageIcon",
                Rect::from_center_size(
                    egui::pos2(preview_rect.center().x, preview_rect.center().y - 14.0),
                    Vec2::splat(24.0),
                ),
                theme.muted_fg(),
            );
            painter.text(
                egui::pos2(preview_rect.center().x, preview_rect.center().y + 14.0),
                Align2::CENTER_CENTER,
                if self.wallpaper_load_failed {
                    "图片读取失败，请重新选择"
                } else {
                    "还没有设置壁纸"
                },
                fonts::regular(11.5),
                theme.muted_fg(),
            );
        }
        widgets::stroke_rounded(&painter, preview_rect, 14.0, theme.border(), 1.0);

        let side_left = preview_rect.right() + 16.0;
        let side_w = (right - side_left).max(120.0);
        let select_rect = Rect::from_min_size(
            egui::pos2(side_left, content_top + 4.0),
            Vec2::new(side_w, 34.0),
        );
        if self.appearance_button(
            ctx,
            ui,
            select_rect,
            if has_image {
                "更换壁纸"
            } else {
                "选择壁纸图片"
            },
            true,
            true,
            "wallpaper-select",
            theme,
        ) {
            self.select_wallpaper_now(ctx);
        }
        let clear_rect = Rect::from_min_size(
            egui::pos2(side_left, content_top + 46.0),
            Vec2::new(side_w, 34.0),
        );
        if self.appearance_button(
            ctx,
            ui,
            clear_rect,
            "移除壁纸",
            false,
            has_image,
            "wallpaper-clear",
            theme,
        ) {
            self.clear_wallpaper_now(ctx);
        }
        let note = widgets::wrapped(
            &painter,
            "图片会复制到应用数据目录（data/wallpaper），原图移动或删除都不影响显示。",
            fonts::regular(10.5),
            theme.muted_fg(),
            side_w,
            4,
        );
        painter.galley(
            egui::pos2(side_left, content_top + 94.0),
            note,
            theme.muted_fg(),
        );

        let mut y = content_top + 174.0;
        Self::paint_row_header(
            &painter,
            left,
            y,
            "启用壁纸",
            "关闭后立即恢复不透明界面，图片仍保留。",
            theme,
        );
        let enable_rect =
            Rect::from_min_size(egui::pos2(right - 46.0, y - 12.0), Vec2::new(46.0, 24.0));
        if self.appearance_toggle(
            ctx,
            ui,
            enable_rect,
            self.wallpaper.enabled,
            has_image,
            "wallpaper-enabled",
            theme,
        ) {
            self.mutate_wallpaper(ctx, |config| config.enabled = !config.enabled);
            self.save_wallpaper_now(ctx);
        }
        y += 46.0;

        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "填充方式",
            fonts::bold(12.5),
            theme.fg(),
        );
        painter.text(
            egui::pos2(right, y),
            Align2::RIGHT_CENTER,
            fit_label(&self.wallpaper.fit),
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let seg_rect =
            Rect::from_min_size(egui::pos2(left, y + 18.0), Vec2::new(right - left, 30.0));
        let seg_gap = 4.0;
        let seg_w = (seg_rect.width() - seg_gap * 2.0) / 3.0;
        for (index, (value, label)) in [("cover", "铺满"), ("contain", "完整"), ("auto", "原始")]
            .into_iter()
            .enumerate()
        {
            let rect = Rect::from_min_size(
                egui::pos2(
                    seg_rect.left() + index as f32 * (seg_w + seg_gap),
                    seg_rect.top(),
                ),
                Vec2::new(seg_w, seg_rect.height()),
            );
            let active = self.wallpaper.fit == value;
            let response = ui.interact(
                rect,
                Id::unique(("wallpaper-fit", value)),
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
                widgets::fill_rounded(&painter, rect, 8.0, bg);
            }
            widgets::stroke_rounded(
                &painter,
                rect,
                8.0,
                if active && has_image {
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
                if active {
                    fonts::bold(11.0)
                } else {
                    fonts::regular(11.0)
                },
                if !has_image {
                    theme.muted_fg().gamma_multiply(0.7)
                } else if active {
                    theme.fg()
                } else {
                    theme.muted_fg()
                },
            );
            if has_image && response.clicked() && !active {
                self.mutate_wallpaper(ctx, |config| config.fit = value.to_owned());
                self.save_wallpaper_now(ctx);
            }
        }
        y += 56.0;

        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "压暗",
            fonts::bold(12.5),
            theme.fg(),
        );
        painter.text(
            egui::pos2(right, y),
            Align2::RIGHT_CENTER,
            format!("{}%", (self.wallpaper.dim * 100.0).round() as i64),
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let dim_rect =
            Rect::from_min_size(egui::pos2(left, y + 14.0), Vec2::new(right - left, 26.0));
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
            "wallpaper-dim",
            theme,
        );
        if changed {
            self.mutate_wallpaper(ctx, |config| config.dim = dim);
        }
        if finished {
            self.save_wallpaper_now(ctx);
        }
        y += 46.0;

        painter.text(
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "面板不透明度",
            fonts::bold(12.5),
            theme.fg(),
        );
        painter.text(
            egui::pos2(right, y),
            Align2::RIGHT_CENTER,
            format!("{}%", (self.wallpaper.surface_alpha * 100.0).round() as i64),
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let surface_rect =
            Rect::from_min_size(egui::pos2(left, y + 14.0), Vec2::new(right - left, 26.0));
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
            "wallpaper-surface",
            theme,
        );
        if changed {
            self.mutate_wallpaper(ctx, |config| config.surface_alpha = surface);
        }
        if finished {
            self.save_wallpaper_now(ctx);
        }
        painter.text(
            egui::pos2(left, y + 46.0),
            Align2::LEFT_CENTER,
            "调低面板会更透、壁纸更明显；调高则界面更实。",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        y += 66.0;

        Self::paint_row_header(
            &painter,
            left,
            y,
            "面板毛玻璃",
            "给侧栏与浮层加一层背景模糊。",
            theme,
        );
        let blur_rect =
            Rect::from_min_size(egui::pos2(right - 46.0, y - 12.0), Vec2::new(46.0, 24.0));
        if self.appearance_toggle(
            ctx,
            ui,
            blur_rect,
            self.wallpaper.blur,
            has_image,
            "wallpaper-blur",
            theme,
        ) {
            self.mutate_wallpaper(ctx, |config| config.blur = !config.blur);
            self.save_wallpaper_now(ctx);
        }
        y += 46.0;

        let reset_rect = Rect::from_min_size(egui::pos2(left, y), Vec2::new(140.0, 32.0));
        if self.appearance_button(
            ctx,
            ui,
            reset_rect,
            "恢复默认外观",
            false,
            has_image,
            "wallpaper-reset",
            theme,
        ) {
            self.reset_wallpaper_appearance_now(ctx);
        }
    }
}
