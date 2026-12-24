use std::collections::HashSet;

use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::shortcuts::{
    default_shortcut_settings, duplicate_accelerators, format_shortcut_label,
    normalize_accelerator, normalize_shortcut_settings, save_shortcut_settings, shortcut_action,
    validate_shortcut_bindings, ShortcutSettings, SHORTCUT_ACTIONS,
};
use comfy_core::utility_menu::{
    default_utility_menu_state, save_utility_menu_settings, UtilityMenuItem,
};
use comfy_platform::hotkeys::{HotkeyManager, HotkeySpec};
use comfy_ui::fonts;
use comfy_ui::theme::Theme;
use comfy_ui::widgets;

use crate::proto_launcher::utility_menu_rows;
use crate::proto_settings::SettingsSection;
use crate::{GateScreen, PrototypeApp};

fn shortcut_key_token(key: egui::Key) -> Option<&'static str> {
    use egui::Key;
    Some(match key {
        Key::A => "A",
        Key::B => "B",
        Key::C => "C",
        Key::D => "D",
        Key::E => "E",
        Key::F => "F",
        Key::G => "G",
        Key::H => "H",
        Key::I => "I",
        Key::J => "J",
        Key::K => "K",
        Key::L => "L",
        Key::M => "M",
        Key::N => "N",
        Key::O => "O",
        Key::P => "P",
        Key::Q => "Q",
        Key::R => "R",
        Key::S => "S",
        Key::T => "T",
        Key::U => "U",
        Key::V => "V",
        Key::W => "W",
        Key::X => "X",
        Key::Y => "Y",
        Key::Z => "Z",
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        Key::F1 => "F1",
        Key::F2 => "F2",
        Key::F3 => "F3",
        Key::F4 => "F4",
        Key::F5 => "F5",
        Key::F6 => "F6",
        Key::F7 => "F7",
        Key::F8 => "F8",
        Key::F9 => "F9",
        Key::F10 => "F10",
        Key::F11 => "F11",
        Key::F12 => "F12",
        Key::Space => "Space",
        Key::Enter => "Enter",
        Key::Escape => "Escape",
        Key::Tab => "Tab",
        Key::Delete => "Delete",
        Key::Backspace => "Backspace",
        Key::Insert => "Insert",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "PageUp",
        Key::PageDown => "PageDown",
        Key::ArrowUp => "Up",
        Key::ArrowDown => "Down",
        Key::ArrowLeft => "Left",
        Key::ArrowRight => "Right",
        _ => return None,
    })
}

fn draw_badge(
    painter: &egui::Painter,
    left: f32,
    center_y: f32,
    text: &str,
    theme: &Theme,
    outline: bool,
    muted: bool,
) -> f32 {
    let width = 20.0 + text.chars().count() as f32 * 10.5;
    let rect = Rect::from_min_size(egui::pos2(left, center_y - 10.0), Vec2::new(width, 20.0));
    if outline {
        widgets::stroke_rounded(painter, rect, 10.0, theme.border(), 1.0);
    } else {
        widgets::fill_rounded(painter, rect, 10.0, theme.secondary());
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        fonts::regular(10.5),
        if muted { theme.muted_fg() } else { theme.fg() },
    );
    width
}

impl PrototypeApp {
    #[allow(clippy::too_many_arguments)]
    fn shortcut_button(
        &self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        primary: bool,
        enabled: bool,
        id: &str,
    ) -> bool {
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        let response = if enabled {
            let response = ui.interact(rect, Id::unique(("shortcut-btn", id)), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            Some(response)
        } else {
            None
        };
        let hovered = response
            .as_ref()
            .map(|response| response.hovered())
            .unwrap_or(false);
        let (fill, fg, border) = if !enabled {
            (
                theme.secondary(),
                theme.muted_fg().gamma_multiply(0.6),
                Some(theme.tokens.input.to_color32()),
            )
        } else if primary {
            (
                if hovered {
                    theme.primary().gamma_multiply(0.92)
                } else {
                    theme.primary()
                },
                theme.primary_fg(),
                None,
            )
        } else {
            (
                if hovered {
                    theme.accent()
                } else {
                    theme.secondary()
                },
                theme.fg(),
                Some(theme.tokens.input.to_color32()),
            )
        };
        widgets::fill_rounded(&painter, rect, 9.0, fill);
        if let Some(border) = border {
            widgets::stroke_rounded(&painter, rect, 9.0, border, 1.0);
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            fonts::bold(11.5),
            fg,
        );
        response.map(|response| response.clicked()).unwrap_or(false)
    }

    fn shortcut_icon_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        icon: &str,
        enabled: bool,
        id: &str,
    ) -> bool {
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        let response = if enabled {
            let response = ui.interact(rect, Id::unique(("shortcut-icon-btn", id)), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            Some(response)
        } else {
            None
        };
        let hovered = response
            .as_ref()
            .map(|response| response.hovered())
            .unwrap_or(false);
        widgets::fill_rounded(
            &painter,
            rect,
            8.0,
            if !enabled {
                theme.secondary()
            } else if hovered {
                theme.accent()
            } else {
                theme.background()
            },
        );
        widgets::stroke_rounded(&painter, rect, 8.0, theme.tokens.input.to_color32(), 1.0);
        let color = if !enabled {
            theme.muted_fg().gamma_multiply(0.5)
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
        response.map(|response| response.clicked()).unwrap_or(false)
    }

    pub(crate) fn draw_settings_toolmenu(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        card: Rect,
        theme: &Theme,
    ) {
        if self.toolmenu_draft.items.is_empty() {
            self.toolmenu_draft = default_utility_menu_state();
        }
        let painter = ui.painter().with_clip_rect(card);
        let x = card.left() + 24.0;
        let right = card.right() - 24.0;
        let header =
            Rect::from_min_size(egui::pos2(x, card.top() + 20.0), Vec2::new(right - x, 76.0));
        widgets::fill_rounded(&painter, header, 12.0, theme.background());
        widgets::stroke_rounded(&painter, header, 12.0, theme.tokens.input.to_color32(), 1.0);
        painter.text(
            egui::pos2(header.left() + 16.0, header.top() + 26.0),
            Align2::LEFT_CENTER,
            "工具菜单顺序与显示",
            fonts::bold(14.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(header.left() + 16.0, header.top() + 50.0),
            Align2::LEFT_CENTER,
            "设置按钮固定保留，其余项可调整显示状态和排列顺序。",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let save_rect = Rect::from_min_size(
            egui::pos2(header.right() - 16.0 - 148.0, header.center().y - 16.0),
            Vec2::new(148.0, 32.0),
        );
        if self.shortcut_button(
            ctx,
            ui,
            save_rect,
            "保存工具菜单设置",
            true,
            true,
            "toolmenu-save",
        ) {
            match save_utility_menu_settings(&self.data_dir, &self.toolmenu_draft) {
                Ok(saved) => {
                    self.utility_menu = saved.clone();
                    self.toolmenu_draft = saved;
                    self.set_status("工具菜单设置已保存");
                }
                Err(error) => {
                    self.set_status(format!("保存工具菜单设置失败：{error}"));
                }
            }
        }

        let list_rect = Rect::from_min_max(
            egui::pos2(x, header.bottom() + 16.0),
            egui::pos2(right, card.bottom() - 20.0),
        );
        widgets::fill_rounded(&painter, list_rect, 12.0, theme.background());
        widgets::stroke_rounded(
            &painter,
            list_rect,
            12.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        let rows = utility_menu_rows(&self.toolmenu_draft);
        let row_h = 64.0;
        let content_h = rows.len() as f32 * row_h;
        let max_scroll = (content_h - list_rect.height()).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if list_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.toolmenu_scroll = (self.toolmenu_scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        self.toolmenu_scroll = self.toolmenu_scroll.clamp(0.0, max_scroll);
        let list_painter = ui.painter().with_clip_rect(list_rect);
        let mut move_request: Option<(String, i32)> = None;
        let mut toggle_request: Option<String> = None;
        for (index, row) in rows.iter().enumerate() {
            let row_rect = Rect::from_min_size(
                egui::pos2(
                    list_rect.left() + 1.0,
                    list_rect.top() + index as f32 * row_h - self.toolmenu_scroll,
                ),
                Vec2::new(list_rect.width() - 2.0, row_h),
            );
            if row_rect.bottom() < list_rect.top() - 2.0
                || row_rect.top() > list_rect.bottom() + 2.0
            {
                continue;
            }
            if index > 0 {
                list_painter.line_segment(
                    [
                        egui::pos2(row_rect.left() + 16.0, row_rect.top()),
                        egui::pos2(row_rect.right() - 16.0, row_rect.top()),
                    ],
                    Stroke::new(1.0, theme.border()),
                );
            }
            let label_galley =
                list_painter.layout_no_wrap(row.label.to_owned(), fonts::bold(13.0), theme.fg());
            let label_w = label_galley.size().x;
            list_painter.galley(
                egui::pos2(row_rect.left() + 16.0, row_rect.top() + 12.0),
                label_galley,
                theme.fg(),
            );
            let mut badge_x = row_rect.left() + 16.0 + label_w + 8.0;
            if row.locked {
                badge_x += draw_badge(
                    &list_painter,
                    badge_x,
                    row_rect.top() + 20.0,
                    "固定",
                    theme,
                    false,
                    false,
                ) + 6.0;
            }
            draw_badge(
                &list_painter,
                badge_x,
                row_rect.top() + 20.0,
                if row.visible {
                    "显示中"
                } else {
                    "已隐藏"
                },
                theme,
                true,
                !row.visible,
            );
            list_painter.text(
                egui::pos2(row_rect.left() + 16.0, row_rect.top() + 43.0),
                Align2::LEFT_CENTER,
                row.description,
                fonts::regular(11.5),
                theme.muted_fg(),
            );

            let center_y = row_rect.center().y;
            let up_rect = Rect::from_center_size(
                egui::pos2(
                    row_rect.right() - 16.0 - 32.0 - 8.0 - 32.0 - 8.0 - 84.0,
                    center_y,
                ),
                Vec2::splat(32.0),
            );
            let down_rect = Rect::from_center_size(
                egui::pos2(up_rect.center().x + 40.0, center_y),
                Vec2::splat(32.0),
            );
            let visibility_rect = Rect::from_min_size(
                egui::pos2(down_rect.right() + 8.0, center_y - 16.0),
                Vec2::new(84.0, 32.0),
            );
            let up_enabled = !row.locked && index > 0;
            let down_enabled = !row.locked && index + 1 < rows.len();
            if self.shortcut_icon_button(
                ctx,
                ui,
                up_rect,
                "ChevronUp",
                up_enabled,
                &format!("toolmenu-up-{}", row.id),
            ) {
                move_request = Some((row.id.clone(), -1));
            }
            if self.shortcut_icon_button(
                ctx,
                ui,
                down_rect,
                "ChevronDown",
                down_enabled,
                &format!("toolmenu-down-{}", row.id),
            ) {
                move_request = Some((row.id.clone(), 1));
            }
            if self.shortcut_button(
                ctx,
                ui,
                visibility_rect,
                if row.visible { "隐藏" } else { "显示" },
                false,
                !row.locked,
                &format!("toolmenu-vis-{}", row.id),
            ) {
                toggle_request = Some(row.id.clone());
            }
        }
        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(list_rect.right() - 6.0, list_rect.top() + 6.0),
                Vec2::new(3.0, list_rect.height() - 12.0),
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
                content_h,
                24.0,
            );
            let thumb_y = track.top()
                + (track.height() - thumb_h) * (self.toolmenu_scroll / max_scroll).clamp(0.0, 1.0);
            let thumb =
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(3.0, thumb_h));
            widgets::fill_rounded(
                &list_painter,
                thumb,
                1.5,
                theme.muted_fg().gamma_multiply(0.55),
            );
        }
        if let Some((id, delta)) = move_request {
            self.move_toolmenu_item(&id, delta);
        }
        if let Some(id) = toggle_request {
            if id != "settings" {
                if let Some(item) = self
                    .toolmenu_draft
                    .items
                    .iter_mut()
                    .find(|item| item.id == id)
                {
                    item.visible = !item.visible;
                }
            }
        }
    }

    pub(crate) fn move_toolmenu_item(&mut self, id: &str, delta: i32) {
        let rows = utility_menu_rows(&self.toolmenu_draft);
        let Some(index) = rows.iter().position(|row| row.id == id) else {
            return;
        };
        if rows[index].locked {
            return;
        }
        let target = index as i32 + delta;
        if target < 0 || target >= rows.len() as i32 {
            return;
        }
        let target = target as usize;
        if rows[target].locked {
            return;
        }
        let mut order: Vec<(String, bool)> = rows
            .iter()
            .map(|row| (row.id.clone(), row.visible))
            .collect();
        order.swap(index, target);
        self.toolmenu_draft.items = order
            .into_iter()
            .enumerate()
            .map(|(position, (id, visible))| UtilityMenuItem {
                id,
                visible,
                order: position as i32 + 1,
            })
            .collect();
    }

    pub(crate) fn draw_settings_shortcuts(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        card: Rect,
        theme: &Theme,
    ) {
        self.process_shortcut_capture(ctx);
        let painter = ui.painter().with_clip_rect(card);
        let x = card.left() + 24.0;
        let right = card.right() - 24.0;
        let header =
            Rect::from_min_size(egui::pos2(x, card.top() + 20.0), Vec2::new(right - x, 76.0));
        widgets::fill_rounded(&painter, header, 12.0, theme.background());
        widgets::stroke_rounded(&painter, header, 12.0, theme.tokens.input.to_color32(), 1.0);
        painter.text(
            egui::pos2(header.left() + 16.0, header.top() + 26.0),
            Align2::LEFT_CENTER,
            "启用全局快捷键",
            fonts::bold(14.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(header.left() + 16.0, header.top() + 50.0),
            Align2::LEFT_CENTER,
            "程序运行期间，快捷键可用于切换视图或执行快速操作。",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let toggle_rect = Rect::from_min_size(
            egui::pos2(header.right() - 16.0 - 46.0, header.center().y - 12.0),
            Vec2::new(46.0, 24.0),
        );
        if self.settings_toggle(ctx, ui, toggle_rect, self.shortcut_draft_enabled) {
            self.shortcut_draft_enabled = !self.shortcut_draft_enabled;
            self.shortcut_error = None;
        }

        let duplicates: HashSet<String> = duplicate_accelerators(&self.shortcut_draft_bindings);
        let mut banner_y = header.bottom() + 12.0;
        if !duplicates.is_empty() {
            let banner = Rect::from_min_size(egui::pos2(x, banner_y), Vec2::new(right - x, 34.0));
            widgets::fill_rounded(
                &painter,
                banner,
                10.0,
                Color32::from_rgba_unmultiplied(220, 38, 38, 18),
            );
            widgets::stroke_rounded(
                &painter,
                banner,
                10.0,
                Color32::from_rgba_unmultiplied(220, 38, 38, 90),
                1.0,
            );
            painter.text(
                egui::pos2(banner.left() + 14.0, banner.center().y),
                Align2::LEFT_CENTER,
                "存在重复快捷键，请先处理后再保存。",
                fonts::regular(11.5),
                Color32::from_rgb(248, 113, 113),
            );
            banner_y += 42.0;
        }
        if let Some(error) = &self.shortcut_error {
            let banner = Rect::from_min_size(egui::pos2(x, banner_y), Vec2::new(right - x, 34.0));
            widgets::fill_rounded(
                &painter,
                banner,
                10.0,
                Color32::from_rgba_unmultiplied(220, 38, 38, 18),
            );
            widgets::stroke_rounded(
                &painter,
                banner,
                10.0,
                Color32::from_rgba_unmultiplied(220, 38, 38, 90),
                1.0,
            );
            let galley = widgets::single_line(
                &painter,
                error,
                fonts::regular(11.5),
                Color32::from_rgb(248, 113, 113),
                banner.width() - 28.0,
            );
            painter.galley(
                egui::pos2(
                    banner.left() + 14.0,
                    banner.center().y - galley.size().y / 2.0,
                ),
                galley,
                Color32::from_rgb(248, 113, 113),
            );
            banner_y += 42.0;
        }

        let list_rect = Rect::from_min_max(
            egui::pos2(x, banner_y),
            egui::pos2(right, card.bottom() - 64.0),
        );
        widgets::fill_rounded(&painter, list_rect, 12.0, theme.background());
        widgets::stroke_rounded(
            &painter,
            list_rect,
            12.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        let row_h = 86.0;
        let content_h = SHORTCUT_ACTIONS.len() as f32 * row_h;
        let max_scroll = (content_h - list_rect.height()).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if list_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.shortcut_scroll = (self.shortcut_scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        self.shortcut_scroll = self.shortcut_scroll.clamp(0.0, max_scroll);
        let list_painter = ui.painter().with_clip_rect(list_rect);
        let mut capture_request: Option<String> = None;
        let mut reset_request: Option<String> = None;
        let mut clear_request: Option<String> = None;
        for (index, action) in SHORTCUT_ACTIONS.iter().enumerate() {
            let row_rect = Rect::from_min_size(
                egui::pos2(
                    list_rect.left() + 1.0,
                    list_rect.top() + index as f32 * row_h - self.shortcut_scroll,
                ),
                Vec2::new(list_rect.width() - 2.0, row_h),
            );
            if row_rect.bottom() < list_rect.top() - 2.0
                || row_rect.top() > list_rect.bottom() + 2.0
            {
                continue;
            }
            if index > 0 {
                list_painter.line_segment(
                    [
                        egui::pos2(row_rect.left() + 16.0, row_rect.top()),
                        egui::pos2(row_rect.right() - 16.0, row_rect.top()),
                    ],
                    Stroke::new(1.0, theme.border()),
                );
            }
            let binding = self
                .shortcut_draft_bindings
                .iter()
                .find(|binding| binding.action == action.id);
            let accelerator = binding
                .map(|binding| normalize_accelerator(&binding.accelerator))
                .unwrap_or_else(|| normalize_accelerator(action.default_accelerator));
            let is_duplicate = !accelerator.is_empty() && duplicates.contains(&accelerator);
            let is_capturing = self.shortcut_capturing.as_deref() == Some(action.id);
            let label_galley =
                list_painter.layout_no_wrap(action.label.to_owned(), fonts::bold(13.0), theme.fg());
            let label_w = label_galley.size().x;
            list_painter.galley(
                egui::pos2(row_rect.left() + 16.0, row_rect.top() + 12.0),
                label_galley,
                theme.fg(),
            );
            if is_duplicate {
                draw_badge(
                    &list_painter,
                    row_rect.left() + 16.0 + label_w + 8.0,
                    row_rect.top() + 20.0,
                    "重复",
                    theme,
                    false,
                    false,
                );
            }
            list_painter.text(
                egui::pos2(row_rect.left() + 16.0, row_rect.top() + 38.0),
                Align2::LEFT_CENTER,
                action.description,
                fonts::regular(11.5),
                theme.muted_fg(),
            );
            list_painter.text(
                egui::pos2(row_rect.left() + 16.0, row_rect.top() + 60.0),
                Align2::LEFT_CENTER,
                format!("默认：{}", action.default_accelerator),
                fonts::regular(10.5),
                theme.muted_fg().gamma_multiply(0.85),
            );

            let center_y = row_rect.center().y;
            let clear_rect = Rect::from_center_size(
                egui::pos2(row_rect.right() - 16.0 - 15.0, center_y),
                Vec2::splat(30.0),
            );
            let reset_rect = Rect::from_center_size(
                egui::pos2(clear_rect.center().x - 38.0, center_y),
                Vec2::splat(30.0),
            );
            let record_rect = Rect::from_min_size(
                egui::pos2(reset_rect.left() - 8.0 - 84.0, center_y - 17.0),
                Vec2::new(84.0, 34.0),
            );
            let key_rect = Rect::from_min_size(
                egui::pos2(record_rect.left() - 8.0 - 160.0, center_y - 19.0),
                Vec2::new(160.0, 38.0),
            );
            widgets::fill_rounded(&list_painter, key_rect, 9.0, theme.background());
            widgets::stroke_rounded(
                &list_painter,
                key_rect,
                9.0,
                if is_duplicate {
                    Color32::from_rgb(220, 38, 38)
                } else {
                    theme.tokens.input.to_color32()
                },
                1.0,
            );
            let key_text = if is_capturing {
                "请按下组合键...".to_owned()
            } else {
                format_shortcut_label(&accelerator)
            };
            list_painter.text(
                key_rect.center(),
                Align2::CENTER_CENTER,
                key_text,
                fonts::regular(12.0),
                if is_duplicate {
                    Color32::from_rgb(248, 113, 113)
                } else if accelerator.is_empty() && !is_capturing {
                    theme.muted_fg()
                } else {
                    theme.fg()
                },
            );
            if self.shortcut_button(
                ctx,
                ui,
                record_rect,
                if is_capturing {
                    "取消录制"
                } else {
                    "录制"
                },
                is_capturing,
                true,
                &format!("shortcut-record-{}", action.id),
            ) {
                capture_request = Some(action.id.to_owned());
            }
            if self.shortcut_icon_button(
                ctx,
                ui,
                reset_rect,
                "RotateCcw",
                true,
                &format!("shortcut-reset-{}", action.id),
            ) {
                reset_request = Some(action.id.to_owned());
            }
            if self.shortcut_icon_button(
                ctx,
                ui,
                clear_rect,
                "X",
                true,
                &format!("shortcut-clear-{}", action.id),
            ) {
                clear_request = Some(action.id.to_owned());
            }
        }
        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(list_rect.right() - 6.0, list_rect.top() + 6.0),
                Vec2::new(3.0, list_rect.height() - 12.0),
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
                content_h,
                24.0,
            );
            let thumb_y = track.top()
                + (track.height() - thumb_h) * (self.shortcut_scroll / max_scroll).clamp(0.0, 1.0);
            let thumb =
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(3.0, thumb_h));
            widgets::fill_rounded(
                &list_painter,
                thumb,
                1.5,
                theme.muted_fg().gamma_multiply(0.55),
            );
        }
        if let Some(action_id) = capture_request {
            if self.shortcut_capturing.as_deref() == Some(action_id.as_str()) {
                self.shortcut_capturing = None;
            } else {
                self.shortcut_capturing = Some(action_id);
            }
            self.shortcut_error = None;
        }
        if let Some(action_id) = reset_request {
            if let Some(action) = shortcut_action(&action_id) {
                if let Some(binding) = self
                    .shortcut_draft_bindings
                    .iter_mut()
                    .find(|binding| binding.action == action_id)
                {
                    binding.accelerator = normalize_accelerator(action.default_accelerator);
                }
            }
            if self.shortcut_capturing.as_deref() == Some(action_id.as_str()) {
                self.shortcut_capturing = None;
            }
            self.shortcut_error = None;
        }
        if let Some(action_id) = clear_request {
            if let Some(binding) = self
                .shortcut_draft_bindings
                .iter_mut()
                .find(|binding| binding.action == action_id)
            {
                binding.accelerator.clear();
            }
            if self.shortcut_capturing.as_deref() == Some(action_id.as_str()) {
                self.shortcut_capturing = None;
            }
            self.shortcut_error = None;
        }

        let footer_y = card.bottom() - 50.0;
        let reset_all_rect = Rect::from_min_size(egui::pos2(x, footer_y), Vec2::new(124.0, 34.0));
        if self.shortcut_button(
            ctx,
            ui,
            reset_all_rect,
            "恢复全部默认",
            false,
            true,
            "shortcut-reset-all",
        ) {
            let defaults = default_shortcut_settings();
            self.shortcut_draft_enabled = defaults.enabled;
            self.shortcut_draft_bindings = defaults.bindings;
            self.shortcut_capturing = None;
            self.shortcut_error = None;
        }
        let save_rect =
            Rect::from_min_size(egui::pos2(right - 148.0, footer_y), Vec2::new(148.0, 34.0));
        let can_save = duplicates.is_empty() && self.shortcut_capturing.is_none();
        if self.shortcut_button(
            ctx,
            ui,
            save_rect,
            "保存快捷键设置",
            true,
            can_save,
            "shortcut-save",
        ) {
            if let Err(error) = self.save_shortcut_settings_now(ctx) {
                self.shortcut_error = Some(error.clone());
                self.set_status(format!("保存快捷键设置失败：{error}"));
            }
        }
    }

    fn process_shortcut_capture(&mut self, ctx: &Context) {
        let Some(action_id) = self.shortcut_capturing.clone() else {
            return;
        };
        let events = ctx.input(|input| input.events.clone());
        for event in events {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            if key == egui::Key::Escape
                && !modifiers.ctrl
                && !modifiers.alt
                && !modifiers.shift
                && !modifiers.mac_cmd
                && !modifiers.command
            {
                self.shortcut_capturing = None;
                return;
            }
            let Some(token) = shortcut_key_token(key) else {
                continue;
            };
            let mut parts: Vec<&str> = Vec::new();
            if modifiers.ctrl || modifiers.command {
                parts.push("Ctrl");
            }
            if modifiers.alt {
                parts.push("Alt");
            }
            if modifiers.shift {
                parts.push("Shift");
            }
            parts.push(token);
            let accelerator = normalize_accelerator(&parts.join("+"));
            if let Some(binding) = self
                .shortcut_draft_bindings
                .iter_mut()
                .find(|binding| binding.action == action_id)
            {
                binding.accelerator = accelerator;
            }
            self.shortcut_capturing = None;
            self.shortcut_error = None;
            return;
        }
    }

    pub(crate) fn reset_shortcut_draft(&mut self) {
        self.shortcut_draft_enabled = self.shortcut_settings.enabled;
        self.shortcut_draft_bindings = self.shortcut_settings.bindings.clone();
        self.shortcut_capturing = None;
        self.shortcut_error = None;
    }

    pub(crate) fn reset_toolmenu_draft(&mut self) {
        self.toolmenu_draft = self.utility_menu.clone();
        self.toolmenu_scroll = 0.0;
    }

    pub(crate) fn save_shortcut_settings_now(&mut self, _ctx: &Context) -> Result<(), String> {
        let input = ShortcutSettings {
            enabled: self.shortcut_draft_enabled,
            bindings: self.shortcut_draft_bindings.clone(),
        };
        let normalized = normalize_shortcut_settings(&input);
        validate_shortcut_bindings(&normalized).map_err(|error| error.to_string())?;
        if let Some(manager) = &self.hotkey_manager {
            let specs: Vec<HotkeySpec> = if normalized.enabled {
                normalized
                    .bindings
                    .iter()
                    .filter_map(|binding| {
                        let accelerator = normalize_accelerator(&binding.accelerator);
                        if accelerator.is_empty() {
                            return None;
                        }
                        let label = shortcut_action(&binding.action)
                            .map(|action| action.label.to_owned())
                            .unwrap_or_else(|| binding.action.clone());
                        Some(HotkeySpec {
                            action: binding.action.clone(),
                            label,
                            accelerator,
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            };
            manager.apply(&specs)?;
        }
        let saved = save_shortcut_settings(&self.data_dir, &normalized)
            .map_err(|error| error.to_string())?;
        self.shortcut_settings = saved.clone();
        self.shortcut_draft_enabled = saved.enabled;
        self.shortcut_draft_bindings = saved.bindings.clone();
        self.shortcut_capturing = None;
        self.shortcut_error = None;
        self.set_status("快捷键设置已保存");
        Ok(())
    }

    pub(crate) fn apply_shortcuts_on_startup(&mut self) {
        let manager = HotkeyManager::new();
        let specs: Vec<HotkeySpec> = if self.shortcut_settings.enabled {
            self.shortcut_settings
                .bindings
                .iter()
                .filter_map(|binding| {
                    let accelerator = normalize_accelerator(&binding.accelerator);
                    if accelerator.is_empty() {
                        return None;
                    }
                    let label = shortcut_action(&binding.action)
                        .map(|action| action.label.to_owned())
                        .unwrap_or_else(|| binding.action.clone());
                    Some(HotkeySpec {
                        action: binding.action.clone(),
                        label,
                        accelerator,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        if let Err(error) = manager.apply(&specs) {
            if std::env::var_os("COMFY_DIAG").is_some() {
                eprintln!("[diag] hotkey apply failed: {error}");
            }
            self.shortcut_error = Some(error.clone());
            self.set_status(format!("快捷键注册失败：{error}"));
        }
        self.hotkey_manager = Some(manager);
    }

    pub(crate) fn poll_hotkeys(&mut self, ctx: &Context) {
        if self.shortcut_capturing.is_some() {
            if self.gate != GateScreen::Settings
                || self.settings_section != SettingsSection::Shortcuts
            {
                self.shortcut_capturing = None;
            } else {
                return;
            }
        }
        let mut actions: Vec<String> = Vec::new();
        if let Some(manager) = &self.hotkey_manager {
            while let Some(action) = manager.try_recv_action() {
                actions.push(action);
            }
        }
        for action in actions {
            self.handle_shortcut_action(ctx, &action);
        }
    }

    pub(crate) fn handle_shortcut_action(&mut self, ctx: &Context, action: &str) {
        match action {
            "switch_dashboard" => {
                self.gate = GateScreen::Home;
                self.home_dirty = true;
            }
            "switch_gallery" => {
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
            "switch_favorites" => {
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
            "switch_documentation" => {
                self.gate = GateScreen::Documentation;
                self.doc_scroll = 0.0;
            }
            "refresh_images" => {
                self.start_scan();
                self.set_status("正在刷新图库…");
                ctx.request_repaint();
            }
            "toggle_sidebar" => {
                self.sidebar_collapsed = !self.sidebar_collapsed;
            }
            "toggle_selection_mode" => {
                self.toggle_selection_mode();
            }
            "switch_auto_rules" => {
                self.gate = GateScreen::AutoRules;
                self.auto_rules = comfy_core::auto_rules::load_auto_rules_store(&self.data_dir);
            }
            "switch_date_workbench" => {
                self.gate = GateScreen::DateWorkbench;
                self.date_scroll = 0.0;
            }
            _ => {}
        }
    }
}
