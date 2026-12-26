use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::launcher::{
    add_launcher_tool, decode_icon_data_url, delete_launcher_tool, extract_icon,
    load_launcher_tools, run_launcher_tool, update_launcher_tool, LauncherTool,
};
use comfy_core::settings::update_settings;
use comfy_core::utility_menu::UtilityMenuState;
use comfy_ui::fonts;
use comfy_ui::icons_data::{lookup as lookup_icon, ICONS};
use comfy_ui::theme::Theme;
use comfy_ui::widgets;

use crate::proto_settings::SettingsSection;
use crate::{GateScreen, Modal, PrototypeApp};

#[derive(Clone, Copy, PartialEq, Eq)]
enum LauncherButtonKind {
    Primary,
    Outline,
    Ghost,
    Danger,
}

pub(crate) struct UtilityEntry {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
}

pub(crate) const UTILITY_ENTRIES: &[UtilityEntry] = &[
    UtilityEntry {
        id: "settings",
        label: "设置",
        description: "打开设置中心",
        icon: "Settings2",
    },
    UtilityEntry {
        id: "trash",
        label: "回收站管理",
        description: "查看已删除图片",
        icon: "Trash2",
    },
    UtilityEntry {
        id: "documentation",
        label: "使用文档",
        description: "查看内置说明文档",
        icon: "BookOpen",
    },
    UtilityEntry {
        id: "statistics",
        label: "数据视界",
        description: "查看图像统计面板",
        icon: "BarChart3",
    },
    UtilityEntry {
        id: "launcher",
        label: "外部工具",
        description: "打开外部工具入口",
        icon: "TerminalSquare",
    },
    UtilityEntry {
        id: "prompt-assistant",
        label: "提示词提示器",
        description: "搜索词库并拼装 Prompt",
        icon: "Search",
    },
    UtilityEntry {
        id: "prompt-templates",
        label: "提示词模板",
        description: "管理常用提示词模板",
        icon: "Bookmark",
    },
    UtilityEntry {
        id: "auto-rules",
        label: "自动规则引擎",
        description: "执行自动规则处理",
        icon: "Workflow",
    },
    UtilityEntry {
        id: "compact-window",
        label: "右下角小窗",
        description: "将主界面切换为桌面角落小窗",
        icon: "Minimize2",
    },
    UtilityEntry {
        id: "always-on-top",
        label: "置顶窗口",
        description: "切换窗口置顶状态",
        icon: "PinOff",
    },
    UtilityEntry {
        id: "open-output",
        label: "打开当前 output",
        description: "打开当前绑定的输出目录",
        icon: "FolderOpen",
    },
    UtilityEntry {
        id: "switch-output",
        label: "切换 output 位置",
        description: "重新绑定 ComfyUI output",
        icon: "Link",
    },
    UtilityEntry {
        id: "custom-roots",
        label: "管理自定义目录",
        description: "维护自定义目录与显示顺序",
        icon: "FolderSymlink",
    },
];

pub(crate) struct UtilityMenuRow {
    pub id: String,
    pub label: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    pub locked: bool,
    pub visible: bool,
}

pub(crate) fn utility_menu_rows(state: &UtilityMenuState) -> Vec<UtilityMenuRow> {
    let normalized = comfy_core::utility_menu::normalize_utility_menu_state(state);
    let mut rows: Vec<(i32, UtilityMenuRow)> = Vec::new();
    for item in normalized.items {
        let Some(entry) = UTILITY_ENTRIES.iter().find(|entry| entry.id == item.id) else {
            continue;
        };
        let locked = entry.id == "settings";
        rows.push((
            item.order,
            UtilityMenuRow {
                id: entry.id.to_owned(),
                label: entry.label,
                description: entry.description,
                icon: entry.icon,
                locked,
                visible: if locked { true } else { item.visible },
            },
        ));
    }
    rows.sort_by(|left, right| {
        let left_locked = left.1.locked;
        let right_locked = right.1.locked;
        right_locked
            .cmp(&left_locked)
            .then_with(|| left.0.cmp(&right.0))
            .then_with(|| left.1.id.cmp(&right.1.id))
    });
    rows.into_iter().map(|(_, row)| row).collect()
}

pub(crate) fn default_launcher_modal(tools: Vec<LauncherTool>) -> Modal {
    Modal::Launcher {
        tools,
        editing_id: None,
        name: String::new(),
        path: String::new(),
        args: String::new(),
        icon: String::new(),
        show_form: false,
        list_scroll: 0.0,
        icon_scroll: 0.0,
        error: None,
        pending_delete: None,
    }
}

fn icon_cache_key(icon: &str) -> String {
    let mut hasher = DefaultHasher::new();
    icon.hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

fn launcher_error_text(error: &str) -> String {
    if error.contains("tool file not found") {
        "目标文件不存在".to_owned()
    } else if error.contains("tool path is empty") {
        "工具路径为空".to_owned()
    } else if error.contains("tool not found") {
        "工具不存在".to_owned()
    } else {
        error.to_owned()
    }
}

fn launcher_input(
    ui: &mut Ui,
    rect: Rect,
    value: &mut String,
    placeholder: &str,
    id: &str,
    mono: bool,
    theme: &Theme,
) -> bool {
    let frame = egui::Frame::NONE
        .fill(theme.background())
        .stroke(Stroke::new(1.0, theme.tokens.input.to_color32()))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(9, 6));
    let font = if mono {
        fonts::mono(11.5)
    } else {
        fonts::regular(12.5)
    };
    let response = widgets::put_fitted(
        ui,
        rect,
        egui::TextEdit::singleline(value)
            .id(Id::unique(("launcher-input", id)))
            .frame(frame)
            .desired_width(f32::INFINITY)
            .font(font)
            .text_color(theme.fg())
            .hint_text(egui::RichText::new(placeholder).color(theme.muted_fg())),
    );
    response.changed()
}

impl PrototypeApp {
    pub(crate) fn open_launcher_modal(&mut self) {
        let tools = load_launcher_tools(&self.data_dir);
        self.launcher_icon_textures.clear();
        self.modal = Some(default_launcher_modal(tools));
    }

    fn launcher_icon_texture(&mut self, ctx: &Context, icon: &str) -> Option<egui::TextureHandle> {
        if !icon.starts_with("data:image/") {
            return None;
        }
        let key = icon_cache_key(icon);
        if let Some(handle) = self.launcher_icon_textures.get(&key) {
            return Some(handle.clone());
        }
        let bytes = decode_icon_data_url(icon)?;
        let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
        let (width, height) = image.dimensions();
        let color = egui::ColorImage::from_rgba_unmultiplied(
            [width as usize, height as usize],
            image.as_raw(),
        );
        let handle = ctx.load_texture(
            format!("launcher-icon:{key}"),
            color,
            egui::TextureOptions::LINEAR,
        );
        self.launcher_icon_textures.insert(key, handle.clone());
        Some(handle)
    }

    fn draw_launcher_icon(
        &mut self,
        ctx: &Context,
        painter: &egui::Painter,
        rect: Rect,
        icon: &str,
        color: Color32,
    ) {
        if !icon.is_empty() && lookup_icon(icon).is_some() {
            self.paint_icon(ctx, painter, icon, rect, color);
            return;
        }
        if let Some(texture) = self.launcher_icon_texture(ctx, icon) {
            painter.image(
                texture.id(),
                rect,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            return;
        }
        self.paint_icon(ctx, painter, "TerminalSquare", rect, color);
    }

    #[allow(clippy::too_many_arguments)]
    fn launcher_button(
        &self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        kind: LauncherButtonKind,
        enabled: bool,
        id: &str,
    ) -> bool {
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        let response = if enabled {
            let response = ui.interact(rect, Id::unique(("launcher-btn", id)), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            Some(response)
        } else {
            None
        };
        let hovered = response.as_ref().map(|r| r.hovered()).unwrap_or(false);
        let (fill, fg, border) = if !enabled {
            (
                theme.secondary(),
                theme.muted_fg().gamma_multiply(0.6),
                Some(theme.tokens.input.to_color32()),
            )
        } else {
            match kind {
                LauncherButtonKind::Primary => (
                    if hovered {
                        theme.primary().gamma_multiply(0.92)
                    } else {
                        theme.primary()
                    },
                    theme.primary_fg(),
                    None,
                ),
                LauncherButtonKind::Danger => (
                    if hovered {
                        Color32::from_rgb(185, 28, 28)
                    } else {
                        Color32::from_rgb(220, 38, 38)
                    },
                    Color32::from_rgb(254, 226, 226),
                    None,
                ),
                LauncherButtonKind::Outline => (
                    if hovered {
                        theme.accent()
                    } else {
                        theme.background()
                    },
                    theme.fg(),
                    Some(theme.tokens.input.to_color32()),
                ),
                LauncherButtonKind::Ghost => (
                    if hovered {
                        theme.accent()
                    } else {
                        Color32::TRANSPARENT
                    },
                    theme.fg(),
                    None,
                ),
            }
        };
        if fill != Color32::TRANSPARENT {
            widgets::fill_rounded(&painter, rect, 8.0, fill);
        }
        if let Some(border) = border {
            widgets::stroke_rounded(&painter, rect, 8.0, border, 1.0);
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            fonts::bold(11.5),
            fg,
        );
        response.map(|r| r.clicked()).unwrap_or(false)
    }

    fn reload_launcher_tools(&mut self) -> Vec<LauncherTool> {
        load_launcher_tools(&self.data_dir)
    }

    pub(crate) fn draw_launcher_modal(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        full: Rect,
        modal: Modal,
    ) {
        let Modal::Launcher {
            mut tools,
            mut editing_id,
            mut name,
            mut path,
            mut args,
            mut icon,
            mut show_form,
            mut list_scroll,
            mut icon_scroll,
            mut error,
            mut pending_delete,
        } = modal
        else {
            return;
        };
        let theme = self.theme.clone();
        ui.interact(
            full,
            egui::Id::unique("launcher-modal-backdrop"),
            Sense::click(),
        );
        let anim_t = self.modal_anim_t;
        let painter = ui.painter().with_clip_rect(full);
        painter.rect_filled(full, 0.0, Color32::from_black_alpha((150.0 * anim_t) as u8));
        let card = Rect::from_center_size(full.center(), Vec2::new(920.0, 620.0))
            .translate(Vec2::new(0.0, (1.0 - anim_t) * 12.0));
        widgets::dialog_shadow(&painter, card, 10.0);
        widgets::fill_glass_rounded_dim(&painter, card, 10.0, theme.card(), 150.0 / 255.0);
        widgets::stroke_rounded(&painter, card, 10.0, theme.border(), 1.0);

        let left = card.left() + 22.0;
        let right = card.right() - 22.0;
        let inner_w = right - left;
        let header_icon_rect = Rect::from_center_size(
            egui::pos2(left + 10.0, card.top() + 30.0),
            Vec2::splat(18.0),
        );
        self.paint_icon(
            ctx,
            &painter,
            "TerminalSquare",
            header_icon_rect,
            theme.fg(),
        );
        painter.text(
            egui::pos2(left + 26.0, card.top() + 30.0),
            Align2::LEFT_CENTER,
            "外部工具启动器",
            fonts::bold(16.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left, card.top() + 58.0),
            Align2::LEFT_CENTER,
            "配置并启动本地程序、脚本或网页文件（如 .exe、.bat、.cmd、.html）",
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        let close_rect = Rect::from_min_size(
            egui::pos2(right - 30.0, card.top() + 14.0),
            Vec2::splat(30.0),
        );
        let mut close = self.icon_button(ctx, ui, close_rect, "X", "launcher-modal-close");
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if close {
            if pending_delete.is_some() {
                pending_delete = None;
            } else {
                self.launcher_icon_textures.clear();
                self.modal = None;
                return;
            }
        }

        let content_top = card.top() + 84.0;
        let content_bottom = card.bottom() - 20.0;
        let content_h = content_bottom - content_top;
        let form_w = 380.0;
        let gap = 16.0;
        let list_w = if show_form {
            inner_w - form_w - gap
        } else {
            inner_w
        };
        let list_panel =
            Rect::from_min_size(egui::pos2(left, content_top), Vec2::new(list_w, content_h));
        widgets::fill_rounded(&painter, list_panel, 10.0, theme.background());
        widgets::stroke_rounded(
            &painter,
            list_panel,
            10.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        let list_header_h = 40.0;
        painter.text(
            egui::pos2(
                list_panel.left() + 14.0,
                list_panel.top() + list_header_h / 2.0,
            ),
            Align2::LEFT_CENTER,
            "已配置工具",
            fonts::bold(12.0),
            theme.fg(),
        );
        painter.line_segment(
            [
                egui::pos2(list_panel.left(), list_panel.top() + list_header_h),
                egui::pos2(list_panel.right(), list_panel.top() + list_header_h),
            ],
            Stroke::new(1.0, theme.border()),
        );
        let add_rect = Rect::from_center_size(
            egui::pos2(
                list_panel.right() - 22.0,
                list_panel.top() + list_header_h / 2.0,
            ),
            Vec2::splat(28.0),
        );
        let add_response = ui.interact(add_rect, Id::unique("launcher-add"), Sense::click());
        if add_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            widgets::fill_rounded(&painter, add_rect, 8.0, theme.accent());
        }
        self.paint_icon(
            ctx,
            &painter,
            "Plus",
            Rect::from_center_size(add_rect.center(), Vec2::splat(15.0)),
            if add_response.hovered() {
                theme.fg()
            } else {
                theme.muted_fg()
            },
        );
        if add_response.clicked() {
            editing_id = None;
            name.clear();
            path.clear();
            args.clear();
            icon.clear();
            show_form = true;
            error = None;
        }

        let error_h = if error.is_some() && !show_form {
            28.0
        } else {
            0.0
        };
        let list_rect = Rect::from_min_max(
            egui::pos2(
                list_panel.left() + 1.0,
                list_panel.top() + list_header_h + 1.0,
            ),
            egui::pos2(
                list_panel.right() - 1.0,
                list_panel.bottom() - error_h - 1.0,
            ),
        );
        let row_h = 58.0;
        let row_gap = 8.0;
        let list_pad = 8.0;
        let content_list_h = if tools.is_empty() {
            0.0
        } else {
            list_pad * 2.0 + tools.len() as f32 * row_h + (tools.len() as f32 - 1.0) * row_gap
        };
        let max_list_scroll = (content_list_h - list_rect.height()).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if list_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    list_scroll = (list_scroll - delta).clamp(0.0, max_list_scroll);
                }
            }
        }
        list_scroll = list_scroll.clamp(0.0, max_list_scroll);
        let list_painter = ui.painter().with_clip_rect(list_rect);
        if tools.is_empty() {
            let empty_icon = Rect::from_center_size(
                egui::pos2(list_rect.center().x, list_rect.center().y - 18.0),
                Vec2::splat(40.0),
            );
            self.paint_icon(
                ctx,
                &list_painter,
                "TerminalSquare",
                empty_icon,
                theme.muted_fg().gamma_multiply(0.8),
            );
            list_painter.text(
                egui::pos2(list_rect.center().x, list_rect.center().y + 18.0),
                Align2::CENTER_CENTER,
                "暂无工具",
                fonts::regular(13.0),
                theme.muted_fg(),
            );
        }
        let mut run_tool: Option<LauncherTool> = None;
        let mut edit_tool: Option<LauncherTool> = None;
        let mut delete_tool: Option<LauncherTool> = None;
        for (index, tool) in tools.iter().enumerate() {
            let row_rect = Rect::from_min_size(
                egui::pos2(
                    list_rect.left() + list_pad,
                    list_rect.top() + list_pad + index as f32 * (row_h + row_gap) - list_scroll,
                ),
                Vec2::new(list_rect.width() - list_pad * 2.0, row_h),
            );
            if row_rect.bottom() < list_rect.top() - 2.0
                || row_rect.top() > list_rect.bottom() + 2.0
            {
                continue;
            }
            let row_response = ui.interact(
                row_rect,
                Id::unique(("launcher-row", tool.id.as_str())),
                Sense::click(),
            );
            let hovered = row_response.hovered();
            if hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            widgets::fill_rounded(
                &list_painter,
                row_rect,
                8.0,
                if hovered {
                    theme.accent().gamma_multiply(0.65)
                } else {
                    theme.card()
                },
            );
            widgets::stroke_rounded(
                &list_painter,
                row_rect,
                8.0,
                theme.tokens.input.to_color32(),
                1.0,
            );
            let icon_box = Rect::from_center_size(
                egui::pos2(row_rect.left() + 26.0, row_rect.center().y),
                Vec2::splat(32.0),
            );
            widgets::fill_rounded(
                &list_painter,
                icon_box,
                8.0,
                Color32::from_rgba_unmultiplied(
                    theme.primary().r(),
                    theme.primary().g(),
                    theme.primary().b(),
                    26,
                ),
            );
            self.draw_launcher_icon(
                ctx,
                &list_painter,
                Rect::from_center_size(icon_box.center(), Vec2::splat(17.0)),
                &tool.icon,
                theme.primary(),
            );
            let text_left = icon_box.right() + 10.0;
            let text_right = row_rect.right() - 104.0;
            let name_galley = widgets::single_line(
                &list_painter,
                &tool.name,
                fonts::bold(13.0),
                theme.fg(),
                (text_right - text_left).max(20.0),
            );
            list_painter.galley(
                egui::pos2(text_left, row_rect.center().y - 15.0),
                name_galley,
                theme.fg(),
            );
            let path_galley = widgets::single_line(
                &list_painter,
                &tool.path,
                fonts::regular(11.0),
                theme.muted_fg().gamma_multiply(0.85),
                (text_right - text_left).max(20.0),
            );
            list_painter.galley(
                egui::pos2(text_left, row_rect.center().y + 2.0),
                path_galley,
                theme.muted_fg(),
            );

            let action_y = row_rect.center().y;
            let play_rect = Rect::from_center_size(
                egui::pos2(row_rect.right() - 82.0, action_y),
                Vec2::splat(26.0),
            );
            let edit_rect = Rect::from_center_size(
                egui::pos2(row_rect.right() - 52.0, action_y),
                Vec2::splat(26.0),
            );
            let delete_rect = Rect::from_center_size(
                egui::pos2(row_rect.right() - 22.0, action_y),
                Vec2::splat(26.0),
            );
            let play_response = ui.interact(
                play_rect,
                Id::unique(("launcher-play", tool.id.as_str())),
                Sense::click(),
            );
            let edit_response = ui.interact(
                edit_rect,
                Id::unique(("launcher-edit", tool.id.as_str())),
                Sense::click(),
            );
            let delete_response = ui.interact(
                delete_rect,
                Id::unique(("launcher-delete", tool.id.as_str())),
                Sense::click(),
            );
            for response in [&play_response, &edit_response, &delete_response] {
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
            if play_response.hovered() {
                widgets::fill_rounded(
                    &list_painter,
                    play_rect,
                    7.0,
                    Color32::from_rgba_unmultiplied(
                        theme.primary().r(),
                        theme.primary().g(),
                        theme.primary().b(),
                        30,
                    ),
                );
            }
            if edit_response.hovered() || delete_response.hovered() {
                widgets::fill_rounded(&list_painter, edit_rect, 7.0, theme.accent());
                widgets::fill_rounded(&list_painter, delete_rect, 7.0, theme.accent());
            }
            self.paint_icon(
                ctx,
                &list_painter,
                "Play",
                Rect::from_center_size(play_rect.center(), Vec2::splat(14.0)),
                theme.primary(),
            );
            self.paint_icon(
                ctx,
                &list_painter,
                "Edit2",
                Rect::from_center_size(edit_rect.center(), Vec2::splat(13.0)),
                theme.muted_fg(),
            );
            self.paint_icon(
                ctx,
                &list_painter,
                "Trash2",
                Rect::from_center_size(delete_rect.center(), Vec2::splat(13.0)),
                Color32::from_rgb(220, 38, 38),
            );
            let action_clicked =
                play_response.clicked() || edit_response.clicked() || delete_response.clicked();
            if play_response.clicked() {
                run_tool = Some(tool.clone());
            } else if edit_response.clicked() {
                edit_tool = Some(tool.clone());
            } else if delete_response.clicked() {
                delete_tool = Some(tool.clone());
            } else if !action_clicked && row_response.double_clicked() {
                run_tool = Some(tool.clone());
            }
        }
        if max_list_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(list_rect.right() - 5.0, list_rect.top() + 4.0),
                Vec2::new(3.0, list_rect.height() - 8.0),
            );
            widgets::fill_rounded(
                &list_painter,
                track,
                1.5,
                theme.muted_fg().gamma_multiply(0.18),
            );
            let thumb_h = widgets::scrollbar_thumb_height(
                track.height(),
                list_rect.height(),
                content_list_h,
                24.0,
            );
            let thumb_y = track.top()
                + (track.height() - thumb_h) * (list_scroll / max_list_scroll).clamp(0.0, 1.0);
            let thumb =
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(3.0, thumb_h));
            widgets::fill_rounded(
                &list_painter,
                thumb,
                1.5,
                theme.muted_fg().gamma_multiply(0.55),
            );
        }
        if let Some(message) = &error {
            if !show_form {
                let error_rect = Rect::from_min_max(
                    egui::pos2(list_panel.left() + 12.0, list_panel.bottom() - error_h),
                    egui::pos2(list_panel.right() - 12.0, list_panel.bottom() - 2.0),
                );
                let galley = widgets::single_line(
                    &painter,
                    message,
                    fonts::regular(11.0),
                    Color32::from_rgb(248, 113, 113),
                    error_rect.width(),
                );
                painter.galley(
                    egui::pos2(
                        error_rect.left(),
                        error_rect.center().y - galley.size().y / 2.0,
                    ),
                    galley,
                    Color32::from_rgb(248, 113, 113),
                );
            }
        }

        if let Some(tool) = run_tool {
            match run_launcher_tool(&self.data_dir, &tool.id) {
                Ok(()) => {
                    self.set_status(format!("已启动：{}", tool.name));
                    self.launcher_icon_textures.clear();
                    self.modal = None;
                    return;
                }
                Err(err) => {
                    error = Some(format!(
                        "启动失败：{}",
                        launcher_error_text(&err.to_string())
                    ));
                }
            }
        }
        if let Some(tool) = edit_tool {
            editing_id = Some(tool.id.clone());
            name = tool.name.clone();
            path = tool.path.clone();
            args = tool.args.clone();
            icon = tool.icon.clone();
            show_form = true;
            error = None;
        }
        if let Some(tool) = delete_tool {
            pending_delete = Some((tool.id.clone(), tool.name.clone()));
        }

        if show_form {
            let form_x = list_panel.right() + gap;
            let form_rect = Rect::from_min_size(
                egui::pos2(form_x, content_top),
                Vec2::new(form_w, content_h),
            );
            painter.line_segment(
                [
                    egui::pos2(form_x - gap / 2.0, content_top),
                    egui::pos2(form_x - gap / 2.0, content_bottom),
                ],
                Stroke::new(1.0, theme.border()),
            );
            let form_title = if editing_id.is_some() {
                "编辑工具"
            } else {
                "添加新工具"
            };
            painter.text(
                egui::pos2(form_x, content_top + 12.0),
                Align2::LEFT_CENTER,
                form_title,
                fonts::bold(13.0),
                theme.fg(),
            );
            let form_close_rect = Rect::from_min_size(
                egui::pos2(form_rect.right() - 24.0, content_top + 1.0),
                Vec2::splat(22.0),
            );
            let form_close_response = ui.interact(
                form_close_rect,
                Id::unique("launcher-form-close"),
                Sense::click(),
            );
            if form_close_response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                widgets::fill_rounded(&painter, form_close_rect, 6.0, theme.accent());
            }
            self.paint_icon(
                ctx,
                &painter,
                "X",
                Rect::from_center_size(form_close_rect.center(), Vec2::splat(13.0)),
                theme.muted_fg(),
            );
            if form_close_response.clicked() {
                show_form = false;
                editing_id = None;
                error = None;
            }

            let field_left = form_x;
            let field_right = form_rect.right();
            let field_w = field_right - field_left;
            let mut y = content_top + 36.0;
            painter.text(
                egui::pos2(field_left, y),
                Align2::LEFT_CENTER,
                "名称",
                fonts::bold(11.5),
                theme.fg(),
            );
            y += 12.0;
            let name_rect =
                Rect::from_min_size(egui::pos2(field_left, y), Vec2::new(field_w, 32.0));
            launcher_input(
                ui,
                name_rect,
                &mut name,
                "例如：模型合并器",
                "name",
                false,
                &theme,
            );
            y += 54.0;
            painter.text(
                egui::pos2(field_left, y),
                Align2::LEFT_CENTER,
                "目标路径",
                fonts::bold(11.5),
                theme.fg(),
            );
            y += 12.0;
            let path_rect =
                Rect::from_min_size(egui::pos2(field_left, y), Vec2::new(field_w, 32.0));
            launcher_input(
                ui,
                path_rect,
                &mut path,
                "D:\\工具\\程序.exe 或 D:\\工具\\脚本.bat",
                "path",
                true,
                &theme,
            );
            y += 42.0;
            painter.text(
                egui::pos2(field_left, y),
                Align2::LEFT_CENTER,
                "支持 .exe、.bat、.cmd、.html、.htm 等本地文件",
                fonts::regular(10.5),
                theme.muted_fg(),
            );
            y += 20.0;
            painter.text(
                egui::pos2(field_left, y),
                Align2::LEFT_CENTER,
                "启动参数 (可选)",
                fonts::bold(11.5),
                theme.fg(),
            );
            y += 12.0;
            let args_rect =
                Rect::from_min_size(egui::pos2(field_left, y), Vec2::new(field_w, 32.0));
            launcher_input(
                ui,
                args_rect,
                &mut args,
                "例如：--listen 0.0.0.0",
                "args",
                true,
                &theme,
            );
            y += 44.0;

            painter.text(
                egui::pos2(field_left, y),
                Align2::LEFT_CENTER,
                "图标",
                fonts::bold(11.5),
                theme.fg(),
            );
            let is_exe = path.trim().to_ascii_lowercase().ends_with(".exe");
            let mut button_x = field_right;
            let default_rect =
                Rect::from_min_size(egui::pos2(button_x - 64.0, y - 12.0), Vec2::new(64.0, 24.0));
            button_x -= 68.0;
            if self.launcher_button(
                ctx,
                ui,
                default_rect,
                "使用默认",
                LauncherButtonKind::Ghost,
                true,
                "icon-default",
            ) {
                icon.clear();
            }
            if is_exe {
                let extract_rect = Rect::from_min_size(
                    egui::pos2(button_x - 88.0, y - 12.0),
                    Vec2::new(88.0, 24.0),
                );
                if self.launcher_button(
                    ctx,
                    ui,
                    extract_rect,
                    "提取程序图标",
                    LauncherButtonKind::Outline,
                    true,
                    "icon-extract",
                ) {
                    match extract_icon(&self.data_dir, path.trim()) {
                        Ok(data) => {
                            icon = data;
                            error = None;
                        }
                        Err(err) => {
                            error = Some(format!("提取图标失败：{err}"));
                        }
                    }
                }
            }
            y += 20.0;
            let preview_rect =
                Rect::from_min_size(egui::pos2(field_left, y), Vec2::new(field_w, 56.0));
            widgets::fill_rounded(&painter, preview_rect, 8.0, theme.background());
            widgets::stroke_rounded(
                &painter,
                preview_rect,
                8.0,
                theme.tokens.input.to_color32(),
                1.0,
            );
            let preview_icon_box = Rect::from_center_size(
                egui::pos2(preview_rect.left() + 28.0, preview_rect.center().y),
                Vec2::splat(36.0),
            );
            widgets::fill_rounded(&painter, preview_icon_box, 8.0, theme.card());
            widgets::stroke_rounded(
                &painter,
                preview_icon_box,
                8.0,
                theme.tokens.input.to_color32(),
                1.0,
            );
            self.draw_launcher_icon(
                ctx,
                &painter,
                Rect::from_center_size(preview_icon_box.center(), Vec2::splat(20.0)),
                &icon,
                theme.primary(),
            );
            let has_image_icon = icon.starts_with("data:image/");
            let preview_title = if has_image_icon {
                "当前使用程序图标".to_owned()
            } else if icon.is_empty() {
                "当前使用默认图标".to_owned()
            } else {
                icon.clone()
            };
            painter.text(
                egui::pos2(
                    preview_icon_box.right() + 10.0,
                    preview_rect.center().y - 8.0,
                ),
                Align2::LEFT_CENTER,
                preview_title,
                fonts::bold(11.5),
                theme.fg(),
            );
            painter.text(
                egui::pos2(
                    preview_icon_box.right() + 10.0,
                    preview_rect.center().y + 9.0,
                ),
                Align2::LEFT_CENTER,
                "也可以在下方直接选择项目内置图标",
                fonts::regular(10.5),
                theme.muted_fg(),
            );
            y += 64.0;
            painter.text(
                egui::pos2(field_left, y),
                Align2::LEFT_CENTER,
                format!("内置图标（{}）", ICONS.len()),
                fonts::bold(10.5),
                theme.muted_fg(),
            );
            y += 12.0;
            let picker_rect = Rect::from_min_size(
                egui::pos2(field_left, y),
                Vec2::new(field_w, (content_bottom - 48.0 - y).max(80.0)),
            );
            widgets::fill_rounded(&painter, picker_rect, 8.0, theme.background());
            widgets::stroke_rounded(
                &painter,
                picker_rect,
                8.0,
                theme.tokens.input.to_color32(),
                1.0,
            );
            let cols = 7usize;
            let pad = 8.0;
            let cell_gap = 4.0;
            let cell_w = ((picker_rect.width() - pad * 2.0 - cell_gap * (cols as f32 - 1.0))
                / cols as f32)
                .max(20.0);
            let cell_h = 34.0;
            let rows = ICONS.len().div_ceil(cols);
            let content_h = pad * 2.0 + rows as f32 * cell_h + (rows as f32 - 1.0) * cell_gap;
            let max_icon_scroll = (content_h - picker_rect.height()).max(0.0);
            if let Some(pointer) = ctx.pointer_hover_pos() {
                if picker_rect.contains(pointer) {
                    let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                    if delta.abs() > 0.0 {
                        icon_scroll = (icon_scroll - delta).clamp(0.0, max_icon_scroll);
                    }
                }
            }
            icon_scroll = icon_scroll.clamp(0.0, max_icon_scroll);
            let picker_painter = ui.painter().with_clip_rect(picker_rect);
            let first_row = ((icon_scroll - pad) / (cell_h + cell_gap)).floor().max(0.0) as usize;
            let last_row = (((icon_scroll + picker_rect.height() - pad) / (cell_h + cell_gap))
                .ceil() as usize)
                .min(rows);
            let mut picked_icon: Option<String> = None;
            for row in first_row..last_row {
                for col in 0..cols {
                    let index = row * cols + col;
                    let Some(def) = ICONS.get(index) else {
                        continue;
                    };
                    let cell = Rect::from_min_size(
                        egui::pos2(
                            picker_rect.left() + pad + col as f32 * (cell_w + cell_gap),
                            picker_rect.top() + pad + row as f32 * (cell_h + cell_gap)
                                - icon_scroll,
                        ),
                        Vec2::new(cell_w, cell_h),
                    );
                    let response = ui.interact(
                        cell,
                        Id::unique(("launcher-icon-pick", def.name)),
                        Sense::click(),
                    );
                    if response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let selected = icon == def.name;
                    if selected {
                        widgets::fill_rounded(&picker_painter, cell, 6.0, theme.primary());
                    } else if response.hovered() {
                        widgets::fill_rounded(&picker_painter, cell, 6.0, theme.accent());
                    }
                    self.paint_icon(
                        ctx,
                        &picker_painter,
                        def.name,
                        Rect::from_center_size(cell.center(), Vec2::splat(16.0)),
                        if selected {
                            theme.primary_fg()
                        } else {
                            theme.muted_fg()
                        },
                    );
                    if response.clicked() {
                        picked_icon = Some(def.name.to_owned());
                    }
                }
            }
            if let Some(picked) = picked_icon {
                icon = picked;
            }
            if max_icon_scroll > 0.0 {
                let track = Rect::from_min_size(
                    egui::pos2(picker_rect.right() - 5.0, picker_rect.top() + 4.0),
                    Vec2::new(3.0, picker_rect.height() - 8.0),
                );
                widgets::fill_rounded(
                    &picker_painter,
                    track,
                    1.5,
                    theme.muted_fg().gamma_multiply(0.18),
                );
                let thumb_h = widgets::scrollbar_thumb_height(
                    track.height(),
                    picker_rect.height(),
                    content_h,
                    20.0,
                );
                let thumb_y = track.top()
                    + (track.height() - thumb_h) * (icon_scroll / max_icon_scroll).clamp(0.0, 1.0);
                let thumb =
                    Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(3.0, thumb_h));
                widgets::fill_rounded(
                    &picker_painter,
                    thumb,
                    1.5,
                    theme.muted_fg().gamma_multiply(0.55),
                );
            }

            let footer_line_y = content_bottom - 42.0;
            painter.line_segment(
                [
                    egui::pos2(form_x, footer_line_y),
                    egui::pos2(form_rect.right(), footer_line_y),
                ],
                Stroke::new(1.0, theme.border()),
            );
            let save_rect = Rect::from_min_size(
                egui::pos2(form_rect.right() - 78.0, content_bottom - 32.0),
                Vec2::new(78.0, 30.0),
            );
            let cancel_rect = Rect::from_min_size(
                egui::pos2(save_rect.left() - 68.0, content_bottom - 32.0),
                Vec2::new(60.0, 30.0),
            );
            if let Some(message) = &error {
                let max_w = (cancel_rect.left() - form_x - 8.0).max(20.0);
                let galley = widgets::single_line(
                    &painter,
                    message,
                    fonts::regular(11.0),
                    Color32::from_rgb(248, 113, 113),
                    max_w,
                );
                painter.galley(
                    egui::pos2(form_x, content_bottom - 17.0 - galley.size().y / 2.0),
                    galley,
                    Color32::from_rgb(248, 113, 113),
                );
            }
            let mut save_clicked = self.launcher_button(
                ctx,
                ui,
                save_rect,
                "保存",
                LauncherButtonKind::Primary,
                true,
                "form-save",
            );
            if ctx.input(|input| input.key_pressed(egui::Key::Enter)) {
                save_clicked = true;
            }
            if self.launcher_button(
                ctx,
                ui,
                cancel_rect,
                "取消",
                LauncherButtonKind::Ghost,
                true,
                "form-cancel",
            ) {
                show_form = false;
                editing_id = None;
                error = None;
            }
            if save_clicked {
                let trimmed_name = name.trim();
                let trimmed_path = path.trim();
                if trimmed_name.is_empty() || trimmed_path.is_empty() {
                    error = Some("名称和路径不能为空".to_owned());
                } else {
                    let tool = LauncherTool {
                        id: editing_id.clone().unwrap_or_default(),
                        name: trimmed_name.to_owned(),
                        path: trimmed_path.to_owned(),
                        icon: icon.clone(),
                        args: args.trim().to_owned(),
                    };
                    let result = if let Some(id) = &editing_id {
                        update_launcher_tool(&self.data_dir, id, &tool).map(|_| "工具已更新")
                    } else {
                        add_launcher_tool(&self.data_dir, tool).map(|_| "工具已添加")
                    };
                    match result {
                        Ok(message) => {
                            tools = self.reload_launcher_tools();
                            self.set_status(message);
                            editing_id = None;
                            name.clear();
                            path.clear();
                            args.clear();
                            icon.clear();
                            show_form = false;
                            error = None;
                            icon_scroll = 0.0;
                        }
                        Err(err) => {
                            error = Some(format!("保存失败：{err}"));
                        }
                    }
                }
            }
        }

        if let Some((delete_id, delete_name)) = pending_delete.clone() {
            let mut cancel_clicked = false;
            let mut delete_clicked = false;
            egui::Area::new(Id::unique("launcher-confirm-overlay"))
                .order(egui::Order::Foreground)
                .fade_in(false)
                .fixed_pos(full.min)
                .show(ctx, |ui| {
                    let (area_rect, _) = ui.allocate_exact_size(full.size(), Sense::click());
                    let painter = ui.painter().with_clip_rect(area_rect);
                    let confirm_card =
                        Rect::from_center_size(area_rect.center(), Vec2::new(440.0, 206.0));
                    widgets::dialog_shadow(&painter, confirm_card, 16.0);
                    widgets::fill_glass_rounded_dim(
                        &painter,
                        confirm_card,
                        16.0,
                        theme.card(),
                        150.0 / 255.0,
                    );
                    widgets::stroke_rounded(&painter, confirm_card, 16.0, theme.border(), 1.0);
                    let cx = confirm_card.left() + 22.0;
                    let cright = confirm_card.right() - 22.0;
                    painter.text(
                        egui::pos2(cx, confirm_card.top() + 30.0),
                        Align2::LEFT_CENTER,
                        "确认删除工具",
                        fonts::bold(16.0),
                        theme.fg(),
                    );
                    let message = format!(
                        "确定要删除“{delete_name}”吗？这只会移除启动器里的配置，不会删除原始文件。"
                    );
                    let galley = widgets::wrapped(
                        &painter,
                        &message,
                        fonts::regular(12.5),
                        theme.muted_fg(),
                        cright - cx,
                        4,
                    );
                    painter.galley(
                        egui::pos2(cx, confirm_card.top() + 62.0),
                        galley,
                        theme.muted_fg(),
                    );
                    let delete_rect = Rect::from_min_size(
                        egui::pos2(cright - 72.0, confirm_card.bottom() - 46.0),
                        Vec2::new(72.0, 30.0),
                    );
                    let cancel_rect = Rect::from_min_size(
                        egui::pos2(delete_rect.left() - 68.0, confirm_card.bottom() - 46.0),
                        Vec2::new(60.0, 30.0),
                    );
                    cancel_clicked = self.launcher_button(
                        ctx,
                        ui,
                        cancel_rect,
                        "取消",
                        LauncherButtonKind::Outline,
                        true,
                        "confirm-cancel",
                    );
                    delete_clicked = self.launcher_button(
                        ctx,
                        ui,
                        delete_rect,
                        "删除",
                        LauncherButtonKind::Danger,
                        true,
                        "confirm-delete",
                    );
                });
            if cancel_clicked {
                pending_delete = None;
            }
            if delete_clicked {
                match delete_launcher_tool(&self.data_dir, &delete_id) {
                    Ok(()) => {
                        tools = self.reload_launcher_tools();
                        if editing_id.as_deref() == Some(delete_id.as_str()) {
                            editing_id = None;
                            name.clear();
                            path.clear();
                            args.clear();
                            icon.clear();
                            show_form = false;
                        }
                        self.set_status("工具已删除");
                        error = None;
                    }
                    Err(err) => {
                        error = Some(format!("删除失败：{err}"));
                    }
                }
                pending_delete = None;
            }
        }

        self.modal = Some(Modal::Launcher {
            tools,
            editing_id,
            name,
            path,
            args,
            icon,
            show_form,
            list_scroll,
            icon_scroll,
            error,
            pending_delete,
        });
    }

    pub(crate) fn draw_utility_menu(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        sidebar_rect: Rect,
        button_rect: Rect,
    ) {
        let theme = self.theme.clone();
        let rows: Vec<UtilityMenuRow> = utility_menu_rows(&self.utility_menu)
            .into_iter()
            .filter(|row| row.visible)
            .collect();
        let item_h = 34.0;
        let item_gap = 4.0;
        let pad = 8.0;
        let width = 224.0;
        let height =
            pad * 2.0 + rows.len() as f32 * item_h + (rows.len() as f32 - 1.0).max(0.0) * item_gap;
        let screen = ctx.content_rect();
        let left = sidebar_rect.right() + 12.0;
        let bottom = (button_rect.bottom() - 8.0).min(screen.bottom() - 8.0);
        let top = (bottom - height).max(screen.top() + 52.0);
        let popup_rect = Rect::from_min_size(egui::pos2(left, top), Vec2::new(width, height));
        let mut action: Option<String> = None;
        let mut backdrop_clicked = false;
        egui::Area::new(Id::unique("utility-menu-backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .fade_in(false)
            .show(ctx, |ui| {
                let (_, response) = ui.allocate_exact_size(screen.size(), Sense::click());
                if response.clicked() {
                    backdrop_clicked = true;
                }
            });
        if backdrop_clicked {
            self.utility_menu_open = false;
            return;
        }
        egui::Area::new(Id::unique("utility-menu-popup"))
            .order(egui::Order::Foreground)
            .fade_in(false)
            .fixed_pos(popup_rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(popup_rect.size());
                let (rect, _) = ui.allocate_exact_size(popup_rect.size(), Sense::hover());
                let painter = ui.painter().with_clip_rect(rect);
                widgets::soft_shadow(&painter, rect, 16.0, 0.45);
                widgets::fill_glass_rounded(&painter, rect, 12.0, theme.popover());
                widgets::stroke_rounded(&painter, rect, 12.0, theme.border(), 1.0);
                for (index, entry) in rows.iter().enumerate() {
                    let row = Rect::from_min_size(
                        egui::pos2(
                            rect.left() + pad,
                            rect.top() + pad + index as f32 * (item_h + item_gap),
                        ),
                        Vec2::new(rect.width() - pad * 2.0, item_h),
                    );
                    let response = ui.interact(
                        row,
                        Id::unique(("utility-item", entry.id.as_str())),
                        Sense::click(),
                    );
                    if response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        widgets::fill_rounded(&painter, row, 8.0, theme.accent());
                    }
                    let (label, icon, icon_color) = if entry.id == "always-on-top" {
                        if self.always_on_top {
                            ("取消窗口置顶", "Pin", theme.primary())
                        } else {
                            ("置顶窗口", "PinOff", theme.muted_fg())
                        }
                    } else if entry.id == "prompt-templates" {
                        (entry.label, entry.icon, Color32::from_rgb(217, 119, 6))
                    } else {
                        (entry.label, entry.icon, theme.muted_fg())
                    };
                    self.paint_icon(
                        ctx,
                        &painter,
                        icon,
                        Rect::from_center_size(
                            egui::pos2(row.left() + 18.0, row.center().y),
                            Vec2::splat(15.0),
                        ),
                        icon_color,
                    );
                    painter.text(
                        egui::pos2(row.left() + 34.0, row.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        fonts::regular(12.5),
                        theme.fg(),
                    );
                    if response.clicked() {
                        action = Some(entry.id.clone());
                    }
                }
            });
        let pointer_clicked = ctx.input(|input| input.pointer.any_click());
        let pointer_pos = ctx.input(|input| input.pointer.interact_pos());
        if let Some(id) = action {
            self.utility_menu_open = false;
            self.run_utility_action(ctx, &id);
            return;
        }
        if pointer_clicked {
            if let Some(pos) = pointer_pos {
                if !popup_rect.contains(pos) && !button_rect.contains(pos) {
                    self.utility_menu_open = false;
                }
            }
        }
        let _ = ui;
    }

    fn run_utility_action(&mut self, ctx: &Context, id: &str) {
        match id {
            "settings" => {
                self.settings_return_gate = self.gate;
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::ToolMenu;
                self.reset_toolmenu_draft();
                self.reload_trash();
                self.health = None;
            }
            "trash" => {
                self.reload_trash();
                self.trash_manager_open = true;
                self.modal = Some(crate::Modal::TrashManager);
            }
            "documentation" => {
                self.gate = GateScreen::Documentation;
                self.doc_scroll = 0.0;
            }
            "statistics" => {
                self.gate = GateScreen::Statistics;
                self.stats_dirty = true;
            }
            "launcher" => {
                self.open_launcher_modal();
            }
            "prompt-templates" => {
                self.open_prompt_template_dialog();
            }
            "prompt-assistant" => {
                self.gate = GateScreen::Prompt;
            }
            "auto-rules" => {
                self.gate = GateScreen::AutoRules;
                self.auto_rules = comfy_core::auto_rules::load_auto_rules_store(&self.data_dir);
            }
            "compact-window" => {
                self.enter_compact_window(ctx);
            }
            "always-on-top" => {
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
            "open-output" => {
                if let Some(output) = self.output_dir.clone() {
                    if comfy_platform::open_path(&output) {
                        self.set_status(format!("已打开输出目录：{}", output.display()));
                    } else {
                        self.set_status("打开输出目录失败");
                    }
                } else {
                    self.set_status("尚未绑定输出目录");
                }
            }
            "switch-output" => {
                self.modal = Some(crate::Modal::DirectoryBinding);
            }
            "custom-roots" => {
                self.custom_roots_manager_open = true;
                self.modal = Some(crate::Modal::CustomRoots);
            }
            _ => {}
        }
    }
}
