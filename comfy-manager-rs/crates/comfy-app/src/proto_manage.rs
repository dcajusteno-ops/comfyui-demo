use std::collections::HashSet;

use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::library::{
    add_custom_root, delete_favorite_group, load_custom_roots, load_favorite_groups,
    set_image_favorite_groups, update_custom_root, update_favorite_group,
};
use comfy_ui::fonts;
use comfy_ui::icons_data::ICONS;
use comfy_ui::widgets;

use crate::proto_settings::create_favorite_group;
use crate::{GateScreen, Modal, PrototypeApp};

impl PrototypeApp {
    pub(crate) fn open_favorite_groups_modal(&mut self, rel_path: &str, name: &str) {
        let groups = load_favorite_groups(&self.data_dir);
        let selected: HashSet<String> = groups
            .iter()
            .filter(|group| group.paths.iter().any(|path| path == rel_path))
            .map(|group| group.id.clone())
            .collect();
        self.modal = Some(Modal::FavoriteGroups {
            image_rel: rel_path.to_owned(),
            image_name: name.to_owned(),
            new_name: String::new(),
            editing_id: None,
            editing_name: String::new(),
            selected,
            delete_id: None,
            error: None,
            select_scroll: 0.0,
            list_scroll: 0.0,
        });
    }

    pub(crate) fn open_custom_root_editor(&mut self, editing_id: Option<String>) {
        if let Some(id) = editing_id {
            if let Some(root) = self.custom_roots.iter().find(|root| root.id == id) {
                self.modal = Some(Modal::CustomRootEditor {
                    editing_id: Some(id),
                    name: root.name.clone(),
                    path: root.path.clone(),
                    icon: root.icon.clone(),
                    icon_scroll: 0.0,
                    error: None,
                });
                return;
            }
        }
        self.modal = Some(Modal::CustomRootEditor {
            editing_id: None,
            name: String::new(),
            path: String::new(),
            icon: "FolderSymlink".to_owned(),
            icon_scroll: 0.0,
            error: None,
        });
    }

    pub(crate) fn save_custom_root_editor(
        &mut self,
        editing_id: Option<String>,
        name: &str,
        path: &str,
        icon: &str,
    ) -> Result<(), String> {
        if let Some(id) = editing_id {
            update_custom_root(&self.data_dir, &id, name, icon)
                .map_err(|error| error.to_string())?;
            self.custom_roots = load_custom_roots(&self.data_dir);
            self.health = None;
            self.set_status("目录设置已更新");
            return Ok(());
        }
        let Some(root_dir) = self.root_dir.clone() else {
            return Err("请先绑定 output 目录".to_owned());
        };
        if path.trim().is_empty() {
            return Err("请先选择一个文件夹".to_owned());
        }
        let root = add_custom_root(&self.data_dir, &root_dir, path, name, icon)
            .map_err(|error| error.to_string())?;
        self.custom_roots = load_custom_roots(&self.data_dir);
        self.start_scan();
        self.health = None;
        self.set_status(format!("已添加自定义目录：{}", root.name));
        Ok(())
    }

    pub(crate) fn save_favorite_groups_assignments(
        &mut self,
        ctx: &Context,
        image_rel: &str,
        selected: &HashSet<String>,
    ) -> Result<(), String> {
        let mut ids: Vec<String> = selected.iter().cloned().collect();
        ids.sort();
        set_image_favorite_groups(&self.data_dir, image_rel, &ids)
            .map_err(|error| error.to_string())?;
        self.favorites = load_favorite_groups(&self.data_dir);
        if self.gate == GateScreen::Gallery {
            self.refresh_page(ctx);
        }
        self.set_status("收藏分组已更新");
        Ok(())
    }

    pub(crate) fn draw_favorite_groups_modal(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        full: Rect,
        modal: Modal,
    ) {
        let Modal::FavoriteGroups {
            image_rel,
            image_name,
            mut new_name,
            mut editing_id,
            mut editing_name,
            mut selected,
            mut delete_id,
            mut error,
            mut select_scroll,
            mut list_scroll,
        } = modal
        else {
            return;
        };
        let theme = self.theme.clone();
        ui.interact(
            full,
            egui::Id::unique("manage-modal-backdrop"),
            Sense::click(),
        );
        let anim_t = self.modal_anim_t;
        let painter = ui.painter().with_clip_rect(full);
        painter.rect_filled(full, 0.0, Color32::from_black_alpha((150.0 * anim_t) as u8));
        let card = Rect::from_center_size(full.center(), Vec2::new(560.0, 660.0))
            .translate(Vec2::new(0.0, (1.0 - anim_t) * 12.0));
        widgets::soft_shadow(&painter, card, 18.0, 0.5);
        widgets::fill_glass_rounded_dim(&painter, card, 10.0, theme.card(), 150.0 / 255.0);
        widgets::stroke_rounded(&painter, card, 10.0, theme.border(), 1.0);
        let x = card.left() + 22.0;
        let right = card.right() - 22.0;
        let inner_w = right - x;

        let heart_rect =
            Rect::from_center_size(egui::pos2(x + 9.0, card.top() + 30.0), Vec2::splat(18.0));
        self.paint_icon(
            ctx,
            &painter,
            "Heart",
            heart_rect,
            Color32::from_rgb(248, 113, 113),
        );
        painter.text(
            egui::pos2(x + 24.0, card.top() + 30.0),
            Align2::LEFT_CENTER,
            "收藏夹分组",
            fonts::bold(16.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(x, card.top() + 56.0),
            Align2::LEFT_CENTER,
            "创建收藏分组，或把图片放进你常用的收藏夹分类里。",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let close_rect = Rect::from_min_size(
            egui::pos2(right - 30.0, card.top() + 14.0),
            Vec2::splat(30.0),
        );
        let mut close = self.icon_button(ctx, ui, close_rect, "X", "fav-modal-close");
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if close {
            self.modal = None;
            return;
        }

        let groups = self.favorites.clone();

        // Current image + group selection
        let current_rect =
            Rect::from_min_size(egui::pos2(x, card.top() + 78.0), Vec2::new(inner_w, 206.0));
        widgets::fill_rounded(&painter, current_rect, 10.0, theme.secondary());
        widgets::stroke_rounded(
            &painter,
            current_rect,
            10.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        painter.text(
            egui::pos2(x + 12.0, current_rect.top() + 18.0),
            Align2::LEFT_CENTER,
            "当前图片",
            fonts::bold(12.5),
            theme.fg(),
        );
        let name_galley = widgets::single_line(
            &painter,
            &image_name,
            fonts::regular(11.0),
            theme.muted_fg(),
            inner_w - 24.0,
        );
        painter.galley(
            egui::pos2(x + 12.0, current_rect.top() + 32.0),
            name_galley,
            theme.muted_fg(),
        );
        painter.text(
            egui::pos2(x + 12.0, current_rect.top() + 58.0),
            Align2::LEFT_CENTER,
            "选择分组",
            fonts::bold(10.5),
            theme.muted_fg(),
        );
        let select_rect = Rect::from_min_size(
            egui::pos2(x + 12.0, current_rect.top() + 70.0),
            Vec2::new(inner_w - 24.0, 124.0),
        );
        widgets::fill_rounded(&painter, select_rect, 8.0, theme.background());
        widgets::stroke_rounded(
            &painter,
            select_rect,
            8.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        let select_row_h = 34.0;
        let select_content_h = 8.0 + groups.len() as f32 * select_row_h;
        let select_max_scroll = (select_content_h - select_rect.height()).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if select_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    select_scroll = (select_scroll - delta).clamp(0.0, select_max_scroll);
                }
            }
        }
        select_scroll = select_scroll.clamp(0.0, select_max_scroll);
        let select_painter = ui.painter().with_clip_rect(select_rect);
        if groups.is_empty() {
            select_painter.text(
                select_rect.center(),
                Align2::CENTER_CENTER,
                "还没有收藏分组",
                fonts::regular(11.5),
                theme.muted_fg(),
            );
        }
        for (index, group) in groups.iter().enumerate() {
            let row_rect = Rect::from_min_size(
                egui::pos2(
                    select_rect.left() + 6.0,
                    select_rect.top() + 4.0 + index as f32 * select_row_h - select_scroll,
                ),
                Vec2::new(select_rect.width() - 12.0, select_row_h - 4.0),
            );
            if row_rect.top() < select_rect.top() - 0.5
                || row_rect.bottom() > select_rect.bottom() + 0.5
            {
                continue;
            }
            let response = ui.interact(
                row_rect,
                Id::unique(("fav-select-row", &group.id)),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                widgets::fill_rounded(&select_painter, row_rect, 6.0, theme.accent());
            }
            let checked = selected.contains(&group.id);
            let name_galley = widgets::single_line(
                &select_painter,
                &group.name,
                fonts::regular(12.0),
                theme.fg(),
                row_rect.width() - 90.0,
            );
            select_painter.galley(
                egui::pos2(row_rect.left() + 8.0, row_rect.center().y - 7.0),
                name_galley,
                theme.fg(),
            );
            select_painter.text(
                egui::pos2(row_rect.right() - 30.0, row_rect.center().y),
                Align2::RIGHT_CENTER,
                format!("{} 张", group.paths.len()),
                fonts::regular(10.5),
                theme.muted_fg(),
            );
            let check_rect = Rect::from_center_size(
                egui::pos2(row_rect.right() - 14.0, row_rect.center().y),
                Vec2::splat(16.0),
            );
            if checked {
                widgets::fill_rounded(&select_painter, check_rect, 4.0, theme.primary());
                self.paint_icon(
                    ctx,
                    &select_painter,
                    "Check",
                    Rect::from_center_size(check_rect.center(), Vec2::splat(11.0)),
                    theme.primary_fg(),
                );
            } else {
                widgets::fill_rounded(&select_painter, check_rect, 4.0, theme.background());
                widgets::stroke_rounded(
                    &select_painter,
                    check_rect,
                    4.0,
                    theme.control_border(),
                    1.0,
                );
            }
            if response.clicked() {
                if !selected.remove(&group.id) {
                    selected.insert(group.id.clone());
                }
                error = None;
            }
        }

        // New group
        let new_rect =
            Rect::from_min_size(egui::pos2(x, card.top() + 296.0), Vec2::new(inner_w, 76.0));
        widgets::fill_rounded(&painter, new_rect, 10.0, theme.secondary());
        widgets::stroke_rounded(
            &painter,
            new_rect,
            10.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        painter.text(
            egui::pos2(x + 12.0, new_rect.top() + 16.0),
            Align2::LEFT_CENTER,
            "新建分组",
            fonts::bold(12.5),
            theme.fg(),
        );
        let new_input_rect = Rect::from_min_size(
            egui::pos2(x + 12.0, new_rect.top() + 30.0),
            Vec2::new(inner_w - 24.0 - 76.0, 34.0),
        );
        self.modal_input(
            ui,
            new_input_rect,
            &mut new_name,
            "例如：待精修、成品、参考构图",
            "fav-modal-new",
        );
        let create_rect = Rect::from_min_size(
            egui::pos2(right - 12.0 - 68.0, new_rect.top() + 30.0),
            Vec2::new(68.0, 34.0),
        );
        if self.modal_button(ctx, ui, create_rect, "新建", true, false) {
            if new_name.trim().is_empty() {
                error = Some("请输入分组名称".to_owned());
            } else {
                match create_favorite_group(&self.data_dir, &new_name) {
                    Ok(group) => {
                        self.favorites = load_favorite_groups(&self.data_dir);
                        let mut assign_error = None;
                        if !image_rel.is_empty() {
                            selected.insert(group.id.clone());
                            if let Err(message) =
                                self.save_favorite_groups_assignments(ctx, &image_rel, &selected)
                            {
                                assign_error = Some(message);
                            }
                        }
                        new_name.clear();
                        error = assign_error;
                        self.set_status("收藏分组已创建");
                    }
                    Err(create_error) => {
                        error = Some(create_error.to_string());
                    }
                }
            }
        }

        // Existing groups
        painter.text(
            egui::pos2(x, card.top() + 392.0),
            Align2::LEFT_CENTER,
            format!("已有分组（{}）", groups.len()),
            fonts::bold(10.5),
            theme.muted_fg(),
        );
        let list_rect =
            Rect::from_min_size(egui::pos2(x, card.top() + 404.0), Vec2::new(inner_w, 172.0));
        widgets::fill_rounded(&painter, list_rect, 8.0, theme.secondary());
        widgets::stroke_rounded(
            &painter,
            list_rect,
            8.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        let row_heights: Vec<f32> = groups
            .iter()
            .map(|group| {
                if editing_id.as_deref() == Some(group.id.as_str())
                    || delete_id.as_deref() == Some(group.id.as_str())
                {
                    68.0
                } else {
                    44.0
                }
            })
            .collect();
        let list_content_h = 8.0 + row_heights.iter().sum::<f32>() + 4.0;
        let list_max_scroll = (list_content_h - list_rect.height()).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if list_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    list_scroll = (list_scroll - delta).clamp(0.0, list_max_scroll);
                }
            }
        }
        list_scroll = list_scroll.clamp(0.0, list_max_scroll);
        let list_painter = ui.painter().with_clip_rect(list_rect);
        if groups.is_empty() {
            list_painter.text(
                list_rect.center(),
                Align2::CENTER_CENTER,
                "还没有创建收藏分组",
                fonts::regular(11.5),
                theme.muted_fg(),
            );
        }
        let mut row_y = list_rect.top() + 4.0 - list_scroll;
        for (index, group) in groups.iter().enumerate() {
            let row_h = row_heights[index];
            let row_rect = Rect::from_min_size(
                egui::pos2(list_rect.left() + 6.0, row_y),
                Vec2::new(list_rect.width() - 12.0, row_h - 4.0),
            );
            row_y += row_h;
            if row_rect.top() < list_rect.top() - 0.5
                || row_rect.bottom() > list_rect.bottom() + 0.5
            {
                continue;
            }
            widgets::fill_rounded(&list_painter, row_rect, 8.0, theme.card());
            widgets::stroke_rounded(
                &list_painter,
                row_rect,
                8.0,
                theme.tokens.input.to_color32(),
                1.0,
            );
            let is_editing = editing_id.as_deref() == Some(group.id.as_str());
            let is_deleting = delete_id.as_deref() == Some(group.id.as_str());
            if is_editing {
                let input_rect = Rect::from_min_size(
                    egui::pos2(row_rect.left() + 10.0, row_rect.top() + 8.0),
                    Vec2::new(row_rect.width() - 20.0 - 132.0, 32.0),
                );
                self.modal_input(
                    ui,
                    input_rect,
                    &mut editing_name,
                    "输入分组名称",
                    "fav-modal-edit",
                );
                let save_rect = Rect::from_min_size(
                    egui::pos2(row_rect.right() - 128.0, row_rect.top() + 9.0),
                    Vec2::new(56.0, 30.0),
                );
                let cancel_rect = Rect::from_min_size(
                    egui::pos2(row_rect.right() - 66.0, row_rect.top() + 9.0),
                    Vec2::new(56.0, 30.0),
                );
                if self.modal_button(ctx, ui, save_rect, "保存", true, false) {
                    if editing_name.trim().is_empty() {
                        error = Some("请输入分组名称".to_owned());
                    } else {
                        match update_favorite_group(&self.data_dir, &group.id, &editing_name) {
                            Ok(_) => {
                                self.favorites = load_favorite_groups(&self.data_dir);
                                editing_id = None;
                                editing_name.clear();
                                error = None;
                                self.set_status("分组名称已更新");
                            }
                            Err(update_error) => {
                                error = Some(update_error.to_string());
                            }
                        }
                    }
                }
                if self.modal_button(ctx, ui, cancel_rect, "取消", false, false) {
                    editing_id = None;
                    editing_name.clear();
                }
            } else if is_deleting {
                painter.text(
                    egui::pos2(row_rect.left() + 10.0, row_rect.top() + 16.0),
                    Align2::LEFT_CENTER,
                    "删除后不会删除图片，只会移除这个分组本身。",
                    fonts::regular(11.0),
                    theme.muted_fg(),
                );
                let cancel_rect = Rect::from_min_size(
                    egui::pos2(row_rect.right() - 140.0, row_rect.top() + 32.0),
                    Vec2::new(56.0, 26.0),
                );
                let confirm_rect = Rect::from_min_size(
                    egui::pos2(row_rect.right() - 78.0, row_rect.top() + 32.0),
                    Vec2::new(68.0, 26.0),
                );
                if self.modal_button(ctx, ui, cancel_rect, "取消", false, false) {
                    delete_id = None;
                }
                if self.modal_button(ctx, ui, confirm_rect, "确认删除", false, true) {
                    match delete_favorite_group(&self.data_dir, &group.id) {
                        Ok(()) => {
                            self.favorites = load_favorite_groups(&self.data_dir);
                            selected.remove(&group.id);
                            delete_id = None;
                            error = None;
                            self.set_status("收藏分组已删除");
                            if self.gate == GateScreen::Gallery {
                                self.refresh_page(ctx);
                            }
                        }
                        Err(delete_error) => {
                            error = Some(delete_error.to_string());
                        }
                    }
                }
            } else {
                let name_galley = widgets::single_line(
                    &list_painter,
                    &group.name,
                    fonts::regular(12.5),
                    theme.fg(),
                    row_rect.width() - 150.0,
                );
                list_painter.galley(
                    egui::pos2(row_rect.left() + 12.0, row_rect.center().y - 8.0),
                    name_galley,
                    theme.fg(),
                );
                let count_text = format!("{} 张", group.paths.len());
                list_painter.text(
                    egui::pos2(row_rect.right() - 76.0, row_rect.center().y),
                    Align2::RIGHT_CENTER,
                    &count_text,
                    fonts::regular(10.5),
                    theme.muted_fg(),
                );
                if group.id == comfy_core::types::DEFAULT_FAVORITE_GROUP_ID {
                    list_painter.text(
                        egui::pos2(row_rect.right() - 76.0, row_rect.center().y + 14.0),
                        Align2::RIGHT_CENTER,
                        "默认",
                        fonts::regular(9.5),
                        theme.muted_fg(),
                    );
                }
                let rename_rect = Rect::from_min_size(
                    egui::pos2(row_rect.right() - 64.0, row_rect.center().y - 13.0),
                    Vec2::new(26.0, 26.0),
                );
                let delete_rect = Rect::from_min_size(
                    egui::pos2(row_rect.right() - 34.0, row_rect.center().y - 13.0),
                    Vec2::new(26.0, 26.0),
                );
                if self.settings_icon_button(ctx, ui, rename_rect, "Pencil", true, false) {
                    editing_id = Some(group.id.clone());
                    editing_name = group.name.clone();
                    delete_id = None;
                }
                let can_delete = group.id != comfy_core::types::DEFAULT_FAVORITE_GROUP_ID;
                if self.settings_icon_button(ctx, ui, delete_rect, "Trash2", can_delete, false) {
                    delete_id = Some(group.id.clone());
                    editing_id = None;
                }
            }
        }

        if let Some(message) = &error {
            painter.text(
                egui::pos2(x, card.bottom() - 76.0),
                Align2::LEFT_CENTER,
                message,
                fonts::regular(11.0),
                Color32::from_rgb(248, 113, 113),
            );
        }
        let footer_y = card.bottom() - 52.0;
        painter.line_segment(
            [
                egui::pos2(x, footer_y - 14.0),
                egui::pos2(right, footer_y - 14.0),
            ],
            Stroke::new(1.0, theme.border()),
        );
        let close_btn_rect =
            Rect::from_min_size(egui::pos2(right - 236.0, footer_y), Vec2::new(84.0, 34.0));
        let save_rect =
            Rect::from_min_size(egui::pos2(right - 144.0, footer_y), Vec2::new(144.0, 34.0));
        if self.modal_button(ctx, ui, close_btn_rect, "关闭", false, false) {
            self.modal = None;
            return;
        }
        if self.modal_button(ctx, ui, save_rect, "保存当前图片分组", true, false) {
            match self.save_favorite_groups_assignments(ctx, &image_rel, &selected) {
                Ok(()) => {
                    self.modal = None;
                    return;
                }
                Err(message) => error = Some(message),
            }
        }

        self.modal = Some(Modal::FavoriteGroups {
            image_rel,
            image_name,
            new_name,
            editing_id,
            editing_name,
            selected,
            delete_id,
            error,
            select_scroll,
            list_scroll,
        });
    }

    pub(crate) fn draw_custom_root_editor_modal(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        full: Rect,
        modal: Modal,
    ) {
        let Modal::CustomRootEditor {
            editing_id,
            mut name,
            mut path,
            mut icon,
            mut icon_scroll,
            mut error,
        } = modal
        else {
            return;
        };
        let theme = self.theme.clone();
        ui.interact(
            full,
            egui::Id::unique("manage-modal-backdrop"),
            Sense::click(),
        );
        let anim_t = self.modal_anim_t;
        let painter = ui.painter().with_clip_rect(full);
        painter.rect_filled(full, 0.0, Color32::from_black_alpha((150.0 * anim_t) as u8));
        let card = Rect::from_center_size(full.center(), Vec2::new(560.0, 560.0))
            .translate(Vec2::new(0.0, (1.0 - anim_t) * 12.0));
        widgets::soft_shadow(&painter, card, 18.0, 0.5);
        widgets::fill_glass_rounded_dim(&painter, card, 10.0, theme.card(), 150.0 / 255.0);
        widgets::stroke_rounded(&painter, card, 10.0, theme.border(), 1.0);
        let x = card.left() + 22.0;
        let right = card.right() - 22.0;
        let inner_w = right - x;
        let is_edit = editing_id.is_some();
        painter.text(
            egui::pos2(x, card.top() + 30.0),
            Align2::LEFT_CENTER,
            if is_edit {
                "编辑自定义目录"
            } else {
                "添加自定义目录"
            },
            fonts::bold(16.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(x, card.top() + 56.0),
            Align2::LEFT_CENTER,
            if is_edit {
                "设置显示名称与图标；目录路径保持不变。"
            } else {
                "选择 ComfyUI 工作根目录内的文件夹，并设置显示名称与图标。"
            },
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let close_rect = Rect::from_min_size(
            egui::pos2(right - 30.0, card.top() + 14.0),
            Vec2::splat(30.0),
        );
        let mut close = self.icon_button(ctx, ui, close_rect, "X", "root-modal-close");
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if close {
            self.modal = if self.custom_roots_manager_open {
                Some(Modal::CustomRoots)
            } else {
                None
            };
            return;
        }

        // Path row
        painter.text(
            egui::pos2(x, card.top() + 86.0),
            Align2::LEFT_CENTER,
            "目录路径",
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        let path_box =
            Rect::from_min_size(egui::pos2(x, card.top() + 98.0), Vec2::new(inner_w, 36.0));
        widgets::fill_rounded(&painter, path_box, 8.0, theme.background());
        widgets::stroke_rounded(
            &painter,
            path_box,
            8.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        if is_edit {
            let path_galley = widgets::single_line(
                &painter,
                &path,
                fonts::regular(12.0),
                theme.fg(),
                inner_w - 20.0,
            );
            painter.galley(
                egui::pos2(path_box.left() + 10.0, path_box.center().y - 8.0),
                path_galley,
                theme.fg(),
            );
        } else {
            let pick_rect = Rect::from_min_size(
                egui::pos2(path_box.right() - 104.0, path_box.top() + 4.0),
                Vec2::new(98.0, 28.0),
            );
            if self.modal_button(ctx, ui, pick_rect, "选择文件夹", false, false) {
                if let Some(picked) = comfy_platform::pick_folder("选择自定义根目录") {
                    if let Some(root_dir) = self.root_dir.clone() {
                        if let Some(rel) = comfy_core::paths::relative_to_root(&root_dir, &picked) {
                            path = rel;
                            if name.trim().is_empty() {
                                let cleaned = path.trim_end_matches(['/', '\\']);
                                if let Some(base) = cleaned.rsplit(['/', '\\']).next() {
                                    if !base.is_empty() {
                                        name = base.to_owned();
                                    }
                                }
                            }
                            error = None;
                        } else {
                            error = Some("所选文件夹必须位于当前 ComfyUI 工作根目录内".to_owned());
                        }
                    } else {
                        error = Some("请先绑定 output 目录".to_owned());
                    }
                }
            }
            let display_path = if path.trim().is_empty() {
                "点击选择文件夹"
            } else {
                path.as_str()
            };
            let path_galley = widgets::single_line(
                &painter,
                display_path,
                fonts::regular(11.5),
                if path.trim().is_empty() {
                    theme.muted_fg()
                } else {
                    theme.fg()
                },
                inner_w - 124.0,
            );
            painter.galley(
                egui::pos2(path_box.left() + 10.0, path_box.center().y - 8.0),
                path_galley,
                theme.fg(),
            );
        }

        // Name row
        painter.text(
            egui::pos2(x, card.top() + 150.0),
            Align2::LEFT_CENTER,
            "显示名称",
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        let name_rect =
            Rect::from_min_size(egui::pos2(x, card.top() + 162.0), Vec2::new(inner_w, 34.0));
        self.modal_input(
            ui,
            name_rect,
            &mut name,
            "留空则使用文件夹名",
            "root-modal-name",
        );

        // Icon picker
        painter.text(
            egui::pos2(x, card.top() + 216.0),
            Align2::LEFT_CENTER,
            format!("图标（{}）", ICONS.len()),
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        let picker_rect =
            Rect::from_min_size(egui::pos2(x, card.top() + 228.0), Vec2::new(inner_w, 242.0));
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
        let max_scroll = (content_h - picker_rect.height()).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if picker_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    icon_scroll = (icon_scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        icon_scroll = icon_scroll.clamp(0.0, max_scroll);
        let picker_painter = ui.painter().with_clip_rect(picker_rect);
        let first_row = ((icon_scroll - pad) / (cell_h + cell_gap)).floor().max(0.0) as usize;
        let last_row = (((icon_scroll + picker_rect.height() - pad) / (cell_h + cell_gap)).ceil()
            as usize)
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
                        picker_rect.top() + pad + row as f32 * (cell_h + cell_gap) - icon_scroll,
                    ),
                    Vec2::new(cell_w, cell_h),
                );
                let hit_rect = cell.intersect(picker_rect);
                if hit_rect.width() < 4.0 || hit_rect.height() < 4.0 {
                    continue;
                }
                let response = ui.interact(
                    hit_rect,
                    Id::unique(("root-icon-pick", def.name)),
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
            error = None;
        }
        if max_scroll > 0.0 {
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
                + (track.height() - thumb_h) * (icon_scroll / max_scroll).clamp(0.0, 1.0);
            let thumb =
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(3.0, thumb_h));
            widgets::fill_rounded(
                &picker_painter,
                thumb,
                1.5,
                theme.muted_fg().gamma_multiply(0.55),
            );
        }

        if let Some(message) = &error {
            painter.text(
                egui::pos2(x, card.bottom() - 78.0),
                Align2::LEFT_CENTER,
                message,
                fonts::regular(11.0),
                Color32::from_rgb(248, 113, 113),
            );
        }
        let footer_y = card.bottom() - 52.0;
        painter.line_segment(
            [
                egui::pos2(x, footer_y - 14.0),
                egui::pos2(right, footer_y - 14.0),
            ],
            Stroke::new(1.0, theme.border()),
        );
        let cancel_rect =
            Rect::from_min_size(egui::pos2(right - 196.0, footer_y), Vec2::new(84.0, 34.0));
        let save_rect =
            Rect::from_min_size(egui::pos2(right - 104.0, footer_y), Vec2::new(104.0, 34.0));
        if self.modal_button(ctx, ui, cancel_rect, "取消", false, false) {
            self.modal = if self.custom_roots_manager_open {
                Some(Modal::CustomRoots)
            } else {
                None
            };
            return;
        }
        if self.modal_button(
            ctx,
            ui,
            save_rect,
            if is_edit {
                "保存修改"
            } else {
                "添加目录"
            },
            true,
            false,
        ) {
            match self.save_custom_root_editor(editing_id.clone(), &name, &path, &icon) {
                Ok(()) => {
                    self.modal = if self.custom_roots_manager_open {
                        Some(Modal::CustomRoots)
                    } else {
                        None
                    };
                    return;
                }
                Err(message) => error = Some(message),
            }
        }

        self.modal = Some(Modal::CustomRootEditor {
            editing_id,
            name,
            path,
            icon,
            icon_scroll,
            error,
        });
    }
}
