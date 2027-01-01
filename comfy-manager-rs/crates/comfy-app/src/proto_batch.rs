use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::file_ops::{batch_move, export_images};
use comfy_core::library::{
    batch_add_tag, batch_favorites, batch_remove_tag, create_tag, load_favorite_groups,
    load_image_tags, load_tags,
};
use comfy_core::trash::delete_image;
use comfy_ui::fonts;
use comfy_ui::theme::Theme;
use comfy_ui::widgets;

use crate::proto_common::parse_tag_color;
use crate::{Modal, PrototypeApp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchTagMenu {
    Add,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BatchAction {
    SelectAll,
    Clear,
    AddTag,
    RemoveTag,
    Move,
    Favorite,
    Compare,
    Delete,
}

struct BatchBarItem {
    action: BatchAction,
    label: String,
    icon: Option<&'static str>,
    outline: bool,
    danger: bool,
    separator_before: bool,
    width: f32,
}

fn button_width(label: &str, icon: bool) -> f32 {
    24.0 + label.chars().count() as f32 * 12.0 + if icon { 20.0 } else { 0.0 }
}

impl PrototypeApp {
    pub fn reset_selection(&mut self) {
        self.selection_mode = false;
        self.selected_paths.clear();
        self.batch_tag_menu = None;
        self.batch_tag_scroll = 0.0;
    }

    pub fn toggle_selection_mode(&mut self) {
        self.selection_mode = !self.selection_mode;
        self.selected_paths.clear();
        self.batch_tag_menu = None;
        self.batch_tag_scroll = 0.0;
    }

    pub fn toggle_selected(&mut self, rel_path: &str) {
        if !self.selection_mode {
            return;
        }
        if !self.selected_paths.remove(rel_path) {
            self.selected_paths.insert(rel_path.to_owned());
        }
    }

    pub fn select_all_current(&mut self) {
        for item in &self.page_result.items {
            self.selected_paths.insert(item.rel_path.clone());
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected_paths.clear();
        self.batch_tag_menu = None;
        self.batch_tag_scroll = 0.0;
    }

    pub fn selected_paths_sorted(&self) -> Vec<String> {
        let mut paths: Vec<String> = self.selected_paths.iter().cloned().collect();
        paths.sort();
        paths
    }

    pub fn select_first_two(&mut self) {
        self.selection_mode = true;
        self.selected_paths.clear();
        self.batch_tag_menu = None;
        self.batch_tag_scroll = 0.0;
        for item in self.page_result.items.iter().take(2) {
            self.selected_paths.insert(item.rel_path.clone());
        }
    }

    pub fn ensure_capture_tag(&mut self) -> String {
        if let Some(tag) = self.tags.first() {
            return tag.id.clone();
        }
        if let Ok(tag) = create_tag(&self.data_dir, "批量精选", "#3b82f6", "测试") {
            self.tags = load_tags(&self.data_dir);
            self.image_tags = load_image_tags(&self.data_dir);
            return tag.id;
        }
        "t-fav".to_owned()
    }

    pub fn batch_add_tag_now(&mut self, ctx: &Context, tag_id: &str) -> Result<usize, String> {
        let paths = self.selected_paths_sorted();
        match batch_add_tag(&self.data_dir, &paths, tag_id) {
            Ok(count) => {
                self.image_tags = load_image_tags(&self.data_dir);
                self.refresh_page(ctx);
                self.set_status(format!("已为 {count} 张图片添加标签"));
                Ok(count)
            }
            Err(error) => {
                let message = error.to_string();
                self.set_status(format!("批量添加标签失败：{message}"));
                Err(message)
            }
        }
    }

    pub fn batch_remove_tag_now(&mut self, ctx: &Context, tag_id: &str) -> Result<usize, String> {
        let paths = self.selected_paths_sorted();
        match batch_remove_tag(&self.data_dir, &paths, tag_id) {
            Ok(count) => {
                self.image_tags = load_image_tags(&self.data_dir);
                self.refresh_page(ctx);
                self.set_status(format!("已为 {count} 张图片移除标签"));
                Ok(count)
            }
            Err(error) => {
                let message = error.to_string();
                self.set_status(format!("批量移除标签失败：{message}"));
                Err(message)
            }
        }
    }

    pub fn batch_favorite_now(&mut self, ctx: &Context) -> Result<usize, String> {
        let paths = self.selected_paths_sorted();
        match batch_favorites(&self.data_dir, &paths, "add") {
            Ok(count) => {
                self.favorites = load_favorite_groups(&self.data_dir);
                self.refresh_page(ctx);
                self.set_status(format!("已收藏 {count} 张图片"));
                Ok(count)
            }
            Err(error) => {
                let message = error.to_string();
                self.set_status(format!("批量收藏失败：{message}"));
                Err(message)
            }
        }
    }

    pub fn batch_move_now(&mut self, ctx: &Context, target_folder: &str) -> Result<usize, String> {
        let Some(root) = self.root_dir.clone() else {
            let message = "尚未绑定输出目录".to_owned();
            self.set_status(format!("移动失败：{message}"));
            return Err(message);
        };
        let paths = self.selected_paths_sorted();
        if paths.is_empty() {
            let message = "请先选择图片".to_owned();
            self.set_status(format!("移动失败：{message}"));
            return Err(message);
        }
        match batch_move(&root, &self.data_dir, &paths, target_folder) {
            Ok(count) => {
                self.selected_paths.clear();
                self.batch_tag_menu = None;
                self.start_scan();
                self.set_status(format!("成功移动 {count} 张图片"));
                ctx.request_repaint();
                Ok(count)
            }
            Err(error) => {
                let message = error.to_string();
                self.set_status(format!("移动失败：{message}"));
                Err(message)
            }
        }
    }

    pub fn batch_delete_now(&mut self, ctx: &Context, paths: &[String]) {
        let Some(root) = self.root_dir.clone() else {
            self.set_status("删除失败：尚未绑定输出目录");
            return;
        };
        let mut success = 0usize;
        let mut failed = 0usize;
        for rel_path in paths {
            match delete_image(&self.app_paths.app_dir, &self.data_dir, &root, rel_path) {
                Ok(_) => {
                    success += 1;
                    self.all_items.retain(|item| item.rel_path != *rel_path);
                    self.metadata_details.remove(rel_path);
                    self.thumbs.remove(rel_path);
                    self.thumb_blurs.remove(rel_path);
                    self.thumb_accents.remove(rel_path);
                    self.thumb_requests.remove(rel_path);
                    self.thumb_failed.remove(rel_path);
                    self.metadata_requests.remove(rel_path);
                    self.image_tags.remove(rel_path);
                }
                Err(_) => failed += 1,
            }
        }
        self.selected_paths.clear();
        self.selection_mode = false;
        self.batch_tag_menu = None;
        self.home_dirty = true;
        self.stats_dirty = true;
        self.refresh_page(ctx);
        if failed > 0 {
            self.set_status(format!("{failed} 张图片删除失败"));
        } else {
            self.set_status(format!("成功删除 {success} 张图片"));
        }
    }

    pub fn draw_selection_pill(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        left: f32,
        y: f32,
        theme: &Theme,
    ) {
        if !self.selection_mode {
            return;
        }
        let count = self.selected_paths.len();
        let text = if count == 0 {
            "批量模式：请点击选择图片".to_owned()
        } else {
            format!("已选 {count} 张")
        };
        let text_w = text.chars().count() as f32 * 12.0;
        let export_w = if count > 0 { 65.0 } else { 0.0 };
        let width = 24.0 + text_w + export_w;
        let rect = Rect::from_min_size(egui::pos2(left, y), Vec2::new(width, 26.0));
        if count > 0 {
            let primary = theme.primary();
            widgets::fill_rounded(
                painter,
                rect,
                13.0,
                Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 28),
            );
            widgets::stroke_rounded(
                painter,
                rect,
                13.0,
                Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 80),
                1.0,
            );
            painter.text(
                egui::pos2(rect.left() + 12.0, rect.center().y),
                Align2::LEFT_CENTER,
                &text,
                fonts::bold(11.5),
                primary,
            );
            let sep_x = rect.left() + 12.0 + text_w + 10.0;
            painter.line_segment(
                [
                    egui::pos2(sep_x, rect.center().y - 8.0),
                    egui::pos2(sep_x, rect.center().y + 8.0),
                ],
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 60),
                ),
            );
            let export_rect = Rect::from_min_max(
                egui::pos2(sep_x + 10.0, rect.top() + 2.0),
                egui::pos2(rect.right() - 6.0, rect.bottom() - 2.0),
            );
            let response = ui.interact(export_rect, Id::unique("selection-export"), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let fg = if response.hovered() {
                theme.fg()
            } else {
                primary
            };
            self.paint_icon(
                ctx,
                painter,
                "Download",
                Rect::from_center_size(
                    egui::pos2(export_rect.left() + 7.0, export_rect.center().y),
                    Vec2::splat(14.0),
                ),
                fg,
            );
            painter.text(
                egui::pos2(export_rect.left() + 20.0, export_rect.center().y),
                Align2::LEFT_CENTER,
                "导出",
                fonts::bold(11.5),
                fg,
            );
            if response.clicked() {
                self.modal = Some(Modal::Export {
                    target_dir: String::new(),
                    move_files: false,
                    confirm_move: false,
                    error: None,
                });
            }
        } else {
            widgets::fill_rounded(painter, rect, 13.0, theme.muted());
            widgets::stroke_rounded(painter, rect, 13.0, theme.border(), 1.0);
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                text,
                fonts::regular(11.5),
                theme.muted_fg(),
            );
        }
    }

    pub fn export_images_now(
        &mut self,
        ctx: &Context,
        target_dir: &str,
        move_files: bool,
    ) -> Result<usize, String> {
        let Some(root) = self.root_dir.clone() else {
            let message = "尚未绑定输出目录".to_owned();
            self.set_status(format!("导出失败: {message}"));
            return Err(message);
        };
        let paths = self.selected_paths_sorted();
        if paths.is_empty() {
            let message = "请先选择图片".to_owned();
            self.set_status(format!("导出失败: {message}"));
            return Err(message);
        }
        match export_images(&root, &paths, target_dir, move_files) {
            Ok(success) => {
                let failed = paths.len().saturating_sub(success);
                if failed > 0 {
                    self.set_status(format!("导出完成: {success} 成功, {failed} 失败"));
                } else {
                    self.set_status(format!("成功导出 {success} 张图片"));
                    self.clear_selection();
                }
                if move_files && success > 0 {
                    self.start_scan();
                }
                ctx.request_repaint();
                Ok(success)
            }
            Err(error) => {
                let message = error.to_string();
                self.set_status(format!("导出失败: {message}"));
                Err(message)
            }
        }
    }

    pub fn draw_batch_bar(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        if !self.selection_mode {
            return;
        }
        if self.selected_paths.is_empty() {
            self.batch_tag_menu = None;
        }
        let theme = self.theme.clone();
        let count = self.selected_paths.len();
        let tags = self.tags.clone();
        let delete_label = format!("删除选中 ({count})");
        let mut items = vec![
            BatchBarItem {
                action: BatchAction::SelectAll,
                label: "全选本页".to_owned(),
                icon: None,
                outline: false,
                danger: false,
                separator_before: false,
                width: button_width("全选本页", false),
            },
            BatchBarItem {
                action: BatchAction::Clear,
                label: "清空".to_owned(),
                icon: None,
                outline: false,
                danger: false,
                separator_before: false,
                width: button_width("清空", false),
            },
            BatchBarItem {
                action: BatchAction::AddTag,
                label: "添加标签".to_owned(),
                icon: Some("Tags"),
                outline: true,
                danger: false,
                separator_before: true,
                width: button_width("添加标签", true),
            },
            BatchBarItem {
                action: BatchAction::RemoveTag,
                label: "移除标签".to_owned(),
                icon: Some("Tags"),
                outline: true,
                danger: false,
                separator_before: false,
                width: button_width("移除标签", true),
            },
            BatchBarItem {
                action: BatchAction::Move,
                label: "移动到文件夹".to_owned(),
                icon: Some("FolderSymlink"),
                outline: true,
                danger: false,
                separator_before: false,
                width: button_width("移动到文件夹", true),
            },
            BatchBarItem {
                action: BatchAction::Favorite,
                label: "批量收藏".to_owned(),
                icon: Some("Heart"),
                outline: true,
                danger: false,
                separator_before: false,
                width: button_width("批量收藏", true),
            },
        ];
        if count == 2 {
            items.push(BatchBarItem {
                action: BatchAction::Compare,
                label: "A/B 对比".to_owned(),
                icon: Some("ArrowLeftRight"),
                outline: true,
                danger: false,
                separator_before: false,
                width: button_width("A/B 对比", true),
            });
        }
        items.push(BatchBarItem {
            action: BatchAction::Delete,
            label: delete_label.clone(),
            icon: None,
            outline: false,
            danger: true,
            separator_before: true,
            width: button_width(&delete_label, false),
        });

        let pad_x = 14.0;
        let gap = 10.0;
        let btn_h = 34.0;
        let content_left = area.left() + self.sidebar_width() + 8.0;
        let content_right = area.right() - 8.0;
        let avail = (content_right - content_left).max(0.0);
        let row_width = |row: &[usize]| -> f32 {
            let mut width = pad_x * 2.0;
            for (position, &index) in row.iter().enumerate() {
                let item = &items[index];
                if position > 0 {
                    width += gap;
                }
                if item.separator_before && position > 0 {
                    width += 1.0 + gap;
                }
                width += item.width;
            }
            width
        };
        let all: Vec<usize> = (0..items.len()).collect();
        let mut rows: Vec<Vec<usize>> = Vec::new();
        if row_width(&all) <= avail {
            rows.push(all);
        } else {
            let mut current: Vec<usize> = Vec::new();
            for index in 0..items.len() {
                let mut candidate = current.clone();
                candidate.push(index);
                if !current.is_empty() && row_width(&candidate) > avail {
                    rows.push(std::mem::take(&mut current));
                    candidate = vec![index];
                }
                current = candidate;
            }
            if !current.is_empty() {
                rows.push(current);
            }
        }
        let bar_w = rows
            .iter()
            .map(|row| row_width(row))
            .fold(0.0_f32, f32::max)
            .min(avail.max(1.0));
        let bar_h =
            pad_x * 2.0 + rows.len() as f32 * btn_h + rows.len().saturating_sub(1) as f32 * gap;
        let left = (content_left + (avail - bar_w) / 2.0)
            .clamp(content_left, (content_right - bar_w).max(content_left));
        let bar_rect = Rect::from_min_size(
            egui::pos2(left, area.bottom() - 32.0 - bar_h),
            Vec2::new(bar_w, bar_h),
        );
        let painter = ui.painter().with_clip_rect(area);
        widgets::soft_shadow(&painter, bar_rect, 18.0, 0.45);
        let bar_fill = if self.wallpaper.blur {
            theme.popover()
        } else {
            theme.popover_surface()
        };
        widgets::fill_glass_rounded(&painter, bar_rect, 16.0, bar_fill);
        let primary = theme.primary();
        widgets::stroke_rounded(
            &painter,
            bar_rect,
            16.0,
            Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 80),
            2.0,
        );

        let mut clicked_action: Option<BatchAction> = None;
        let mut add_tag_rect = Rect::NOTHING;
        let mut remove_tag_rect = Rect::NOTHING;
        for (row_index, row) in rows.iter().enumerate() {
            let row_top = bar_rect.top() + pad_x + row_index as f32 * (btn_h + gap);
            let mut x = bar_rect.left() + pad_x;
            for (position, &index) in row.iter().enumerate() {
                let item = &items[index];
                if position > 0 {
                    x += gap;
                }
                if item.separator_before && position > 0 {
                    painter.line_segment(
                        [
                            egui::pos2(x + 0.5, row_top + btn_h / 2.0 - 12.0),
                            egui::pos2(x + 0.5, row_top + btn_h / 2.0 + 12.0),
                        ],
                        Stroke::new(1.0, theme.border()),
                    );
                    x += 1.0 + gap;
                }
                let rect =
                    Rect::from_min_size(egui::pos2(x, row_top), Vec2::new(item.width, btn_h));
                match item.action {
                    BatchAction::AddTag => add_tag_rect = rect,
                    BatchAction::RemoveTag => remove_tag_rect = rect,
                    _ => {}
                }
                let enabled = count > 0 || item.action == BatchAction::SelectAll;
                let response = if enabled {
                    let response = ui.interact(
                        rect,
                        Id::unique(("batch-action", item.action as u8)),
                        Sense::click(),
                    );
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
                } else if item.danger {
                    (
                        if hovered {
                            Color32::from_rgb(185, 28, 28)
                        } else {
                            Color32::from_rgb(220, 38, 38)
                        },
                        Color32::from_rgb(254, 226, 226),
                        None,
                    )
                } else if item.outline {
                    (
                        if hovered {
                            theme.accent()
                        } else {
                            theme.background()
                        },
                        theme.fg(),
                        Some(theme.tokens.input.to_color32()),
                    )
                } else {
                    (
                        if hovered {
                            theme.accent()
                        } else {
                            Color32::TRANSPARENT
                        },
                        theme.fg(),
                        None,
                    )
                };
                if fill != Color32::TRANSPARENT {
                    widgets::fill_rounded(&painter, rect, 9.0, fill);
                }
                if let Some(border) = border {
                    widgets::stroke_rounded(&painter, rect, 9.0, border, 1.0);
                }
                if let Some(icon) = item.icon {
                    self.paint_icon(
                        ctx,
                        &painter,
                        icon,
                        Rect::from_center_size(
                            egui::pos2(rect.left() + 21.0, rect.center().y),
                            Vec2::splat(15.0),
                        ),
                        fg,
                    );
                    painter.text(
                        egui::pos2(rect.left() + 34.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        &item.label,
                        fonts::bold(11.5),
                        fg,
                    );
                } else {
                    painter.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        &item.label,
                        fonts::bold(11.5),
                        fg,
                    );
                }
                if response.map(|response| response.clicked()).unwrap_or(false) {
                    clicked_action = Some(item.action);
                }
                x += item.width;
            }
        }

        if let Some(action) = clicked_action {
            match action {
                BatchAction::SelectAll => self.select_all_current(),
                BatchAction::Clear => self.clear_selection(),
                BatchAction::AddTag => {
                    self.batch_tag_menu = if self.batch_tag_menu == Some(BatchTagMenu::Add) {
                        None
                    } else {
                        Some(BatchTagMenu::Add)
                    };
                    self.batch_tag_scroll = 0.0;
                }
                BatchAction::RemoveTag => {
                    self.batch_tag_menu = if self.batch_tag_menu == Some(BatchTagMenu::Remove) {
                        None
                    } else {
                        Some(BatchTagMenu::Remove)
                    };
                    self.batch_tag_scroll = 0.0;
                }
                BatchAction::Move => {
                    self.batch_tag_menu = None;
                    self.modal = Some(Modal::BatchMove {
                        target_folder: String::new(),
                        error: None,
                        notice_until: None,
                    });
                }
                BatchAction::Favorite => {
                    self.batch_tag_menu = None;
                    let _ = self.batch_favorite_now(ctx);
                }
                BatchAction::Compare => {
                    self.batch_tag_menu = None;
                    self.open_compare(ctx);
                }
                BatchAction::Delete => {
                    self.batch_tag_menu = None;
                    self.modal = Some(Modal::BatchDelete {
                        paths: self.selected_paths_sorted(),
                    });
                }
            }
        }

        if let Some(menu) = self.batch_tag_menu {
            let anchor = match menu {
                BatchTagMenu::Add => add_tag_rect,
                BatchTagMenu::Remove => remove_tag_rect,
            };
            if anchor != Rect::NOTHING {
                self.draw_batch_tag_popup(ctx, ui, anchor, menu, &tags);
            }
        }
    }

    fn draw_batch_tag_popup(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        anchor: Rect,
        menu: BatchTagMenu,
        tags: &[comfy_core::types::Tag],
    ) {
        let theme = self.theme.clone();
        let width = 200.0;
        let row_h = 32.0;
        let header_h = 36.0;
        let pad = 8.0;
        let max_content_h = 256.0 - header_h - pad;
        let content_h = if tags.is_empty() {
            36.0
        } else {
            tags.len() as f32 * row_h
        };
        let view_h = content_h.min(max_content_h);
        let height = header_h + view_h + pad;
        let screen = ctx.content_rect();
        let left = anchor.left().clamp(
            screen.left() + 8.0,
            (screen.right() - width - 8.0).max(screen.left() + 8.0),
        );
        let bottom = (anchor.top() - 12.0).max(screen.top() + height + 8.0);
        let popup_rect =
            Rect::from_min_size(egui::pos2(left, bottom - height), Vec2::new(width, height));
        let max_scroll = (content_h - view_h).max(0.0);
        let mut scroll = self.batch_tag_scroll.clamp(0.0, max_scroll);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if popup_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    scroll = (scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        let mut clicked_tag: Option<String> = None;
        egui::Area::new(Id::unique("batch-tag-popup"))
            .order(egui::Order::Foreground)
            .fade_in(false)
            .fixed_pos(popup_rect.min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(popup_rect.size(), Sense::hover());
                let painter = ui.painter().with_clip_rect(rect);
                widgets::soft_shadow(&painter, rect, 16.0, 0.45);
                widgets::fill_glass_rounded(&painter, rect, 12.0, theme.popover());
                widgets::stroke_rounded(&painter, rect, 12.0, theme.border(), 1.0);
                painter.text(
                    egui::pos2(rect.left() + 12.0, rect.top() + 18.0),
                    Align2::LEFT_CENTER,
                    "选择标签",
                    fonts::bold(11.0),
                    theme.muted_fg(),
                );
                painter.line_segment(
                    [
                        egui::pos2(rect.left() + 8.0, rect.top() + header_h - 1.0),
                        egui::pos2(rect.right() - 8.0, rect.top() + header_h - 1.0),
                    ],
                    Stroke::new(1.0, theme.border()),
                );
                let content_top = rect.top() + header_h;
                let content_bottom = rect.bottom() - pad;
                if tags.is_empty() {
                    painter.text(
                        egui::pos2(rect.center().x, content_top + 18.0),
                        Align2::CENTER_CENTER,
                        "暂无标签",
                        fonts::regular(11.5),
                        theme.muted_fg(),
                    );
                } else {
                    let content_clip = Rect::from_min_max(
                        egui::pos2(rect.left(), content_top),
                        egui::pos2(rect.right(), content_bottom),
                    );
                    let row_painter = ui.painter().with_clip_rect(content_clip);
                    for (index, tag) in tags.iter().enumerate() {
                        let row_top = content_top + index as f32 * row_h - scroll;
                        let row = Rect::from_min_size(
                            egui::pos2(rect.left() + pad, row_top),
                            Vec2::new(rect.width() - pad * 2.0, row_h),
                        );
                        if row.bottom() < content_top || row.top() > content_bottom {
                            continue;
                        }
                        let response = ui.interact(
                            row,
                            Id::unique(("batch-tag-row", tag.id.as_str())),
                            Sense::click(),
                        );
                        if response.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            widgets::fill_rounded(&row_painter, row, 8.0, theme.accent());
                        }
                        let dot = parse_tag_color(&tag.color);
                        row_painter.circle_filled(
                            egui::pos2(row.left() + 14.0, row.center().y),
                            5.0,
                            dot,
                        );
                        let name_galley = widgets::single_line(
                            &row_painter,
                            &tag.name,
                            fonts::regular(12.0),
                            theme.fg(),
                            row.width() - 40.0,
                        );
                        row_painter.galley(
                            egui::pos2(
                                row.left() + 26.0,
                                row.center().y - name_galley.size().y / 2.0,
                            ),
                            name_galley,
                            theme.fg(),
                        );
                        if response.clicked() {
                            clicked_tag = Some(tag.id.clone());
                        }
                    }
                }
            });
        self.batch_tag_scroll = scroll;
        if let Some(tag_id) = clicked_tag {
            self.batch_tag_menu = None;
            match menu {
                BatchTagMenu::Add => {
                    let _ = self.batch_add_tag_now(ctx, &tag_id);
                }
                BatchTagMenu::Remove => {
                    let _ = self.batch_remove_tag_now(ctx, &tag_id);
                }
            }
            return;
        }
        let pointer_clicked = ctx.input(|input| input.pointer.any_click());
        let pointer_pos = ctx.input(|input| input.pointer.interact_pos());
        if pointer_clicked {
            if let Some(pos) = pointer_pos {
                if !popup_rect.contains(pos) && !anchor.contains(pos) {
                    self.batch_tag_menu = None;
                }
            }
        }
        let _ = ui;
    }
}
