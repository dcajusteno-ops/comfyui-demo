use std::collections::HashSet;

use egui::{Align2, Color32, Context, Id, Rect, Sense, Ui, Vec2};

use comfy_core::health::cleanup_tag_references;
use comfy_core::library::{
    batch_delete_tags, batch_update_tag_category, create_tag, delete_tag, load_image_tags,
    load_tags, update_tag,
};
use comfy_core::types::Tag;
use comfy_ui::fonts;
use comfy_ui::widgets;

use crate::proto_common::parse_tag_color;
use crate::{Modal, PrototypeApp};

const COLOR_PALETTE: [&str; 8] = [
    "#3b82f6", "#10b981", "#f59e0b", "#ef4444", "#8b5cf6", "#ec4899", "#06b6d4", "#84cc16",
];

pub(crate) fn default_tag_manager_modal() -> Modal {
    Modal::TagManager {
        editing_id: None,
        name: String::new(),
        category: String::new(),
        color: "#3b82f6".to_owned(),
        batch_mode: false,
        selected: HashSet::new(),
        batch_categorizing: false,
        batch_category: String::new(),
        tag_scroll: 0.0,
        error: None,
    }
}

pub(crate) fn tag_edit_modal(tag: &Tag) -> Modal {
    Modal::TagManager {
        editing_id: Some(tag.id.clone()),
        name: tag.name.clone(),
        category: if tag.category == "default" || tag.category == "未分组" {
            String::new()
        } else {
            tag.category.clone()
        },
        color: if tag.color.trim().is_empty() {
            "#3b82f6".to_owned()
        } else {
            tag.color.clone()
        },
        batch_mode: false,
        selected: HashSet::new(),
        batch_categorizing: false,
        batch_category: String::new(),
        tag_scroll: 0.0,
        error: None,
    }
}

pub(crate) fn tag_manager_batch_modal(selected: HashSet<String>) -> Modal {
    Modal::TagManager {
        editing_id: None,
        name: String::new(),
        category: String::new(),
        color: "#3b82f6".to_owned(),
        batch_mode: true,
        selected,
        batch_categorizing: false,
        batch_category: String::new(),
        tag_scroll: 0.0,
        error: None,
    }
}

fn tag_input(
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
        .corner_radius(9.0)
        .inner_margin(egui::Margin::symmetric(10, 8));
    let response = widgets::put_fitted(
        ui,
        rect,
        egui::TextEdit::singleline(value)
            .id(Id::unique(("tag-input", id)))
            .frame(frame)
            .desired_width(f32::INFINITY)
            .font(fonts::regular(12.5))
            .text_color(theme.fg())
            .hint_text(egui::RichText::new(placeholder).color(theme.muted_fg())),
    );
    response.changed()
}

impl PrototypeApp {
    #[allow(clippy::too_many_arguments)]
    fn tag_button(
        &self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        primary: bool,
        danger: bool,
        enabled: bool,
        id: &str,
    ) -> bool {
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        let response = if enabled {
            let response = ui.interact(rect, Id::unique(("tag-btn", id)), Sense::click());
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
        } else if danger {
            (
                if hovered {
                    Color32::from_rgb(185, 28, 28)
                } else {
                    Color32::from_rgb(220, 38, 38)
                },
                Color32::from_rgb(254, 226, 226),
                None,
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
                    theme.background()
                },
                theme.fg(),
                Some(theme.tokens.input.to_color32()),
            )
        };
        widgets::fill_rounded(&painter, rect, 10.0, fill);
        if let Some(border) = border {
            widgets::stroke_rounded(&painter, rect, 10.0, border, 1.0);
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

    fn reload_tags_after_change(&mut self, ctx: &Context) {
        self.tags = load_tags(&self.data_dir);
        self.image_tags = load_image_tags(&self.data_dir);
        self.refresh_page(ctx);
    }

    pub(crate) fn submit_tag_change(
        &mut self,
        ctx: &Context,
        editing_id: Option<&str>,
        name: &str,
        category: &str,
        color: &str,
    ) -> Result<(), String> {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return Err("标签名称不能为空".to_owned());
        }
        let result = if let Some(id) = editing_id {
            let category = if category.trim().is_empty() {
                "未分组"
            } else {
                category.trim()
            };
            update_tag(
                &self.data_dir,
                id,
                Some(trimmed_name),
                Some(color),
                Some(category),
            )
            .map(|_| ())
        } else {
            create_tag(&self.data_dir, trimmed_name, color, category).map(|_| ())
        };
        match result {
            Ok(()) => {
                self.reload_tags_after_change(ctx);
                self.set_status(if editing_id.is_some() {
                    format!("已更新标签：{trimmed_name}")
                } else {
                    format!("已创建标签：{trimmed_name}")
                });
                Ok(())
            }
            Err(error) => Err(error.to_string()),
        }
    }

    pub(crate) fn batch_categorize_tags(
        &mut self,
        ctx: &Context,
        ids: &[String],
        category: &str,
    ) -> Result<usize, String> {
        match batch_update_tag_category(&self.data_dir, ids, category) {
            Ok(count) => {
                self.reload_tags_after_change(ctx);
                self.set_status(format!("已更新 {count} 个标签分类"));
                Ok(count)
            }
            Err(error) => Err(error.to_string()),
        }
    }

    pub(crate) fn batch_delete_tags_now(
        &mut self,
        ctx: &Context,
        ids: &[String],
    ) -> Result<usize, String> {
        match batch_delete_tags(&self.data_dir, ids) {
            Ok(count) => {
                self.reload_tags_after_change(ctx);
                self.set_status(format!("成功删除 {count} 个标签"));
                Ok(count)
            }
            Err(error) => Err(error.to_string()),
        }
    }

    pub(crate) fn cleanup_tag_references_now(&mut self, ctx: &Context) -> Result<usize, String> {
        let (Some(root), Some(output)) = (self.root_dir.clone(), self.output_dir.clone()) else {
            return Err("尚未绑定输出目录".to_owned());
        };
        match cleanup_tag_references(
            &self.data_dir,
            &root,
            &output,
            Some(&self.app_paths.app_dir),
            &self.custom_roots,
        ) {
            Ok(count) => {
                self.image_tags = load_image_tags(&self.data_dir);
                self.refresh_page(ctx);
                if count > 0 {
                    self.set_status(format!("清理完成：移除了 {count} 个无效标签关联"));
                } else {
                    self.set_status("标签库很干净，没有发现无效关联");
                }
                Ok(count)
            }
            Err(error) => Err(error.to_string()),
        }
    }

    pub(crate) fn draw_tag_manager_modal(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        full: Rect,
        modal: Modal,
    ) {
        let Modal::TagManager {
            mut editing_id,
            mut name,
            mut category,
            mut color,
            mut batch_mode,
            mut selected,
            mut batch_categorizing,
            mut batch_category,
            mut tag_scroll,
            mut error,
        } = modal
        else {
            return;
        };
        let theme = self.theme.clone();
        ui.interact(
            full,
            egui::Id::unique("tag-manager-backdrop"),
            Sense::click(),
        );
        let anim_t = self.modal_anim_t;
        let painter = ui.painter().with_clip_rect(full);
        painter.rect_filled(full, 0.0, Color32::from_black_alpha((150.0 * anim_t) as u8));
        let card_w = 500.0;
        let inner_w = card_w - 44.0;
        let tags: Vec<Tag> = self.tags.clone();
        let counts: std::collections::HashMap<String, usize> = {
            let mut map = std::collections::HashMap::new();
            for ids in self.image_tags.values() {
                for id in ids {
                    *map.entry(id.clone()).or_insert(0) += 1;
                }
            }
            map
        };
        let chip_h = 30.0;
        let chip_gap = 8.0;
        let pad = 12.0;
        let mut chip_layout: Vec<(f32, f32, f32, usize)> = Vec::new();
        let mut cx = pad;
        let mut cy = pad;
        for (index, tag) in tags.iter().enumerate() {
            let text_w = painter
                .layout_no_wrap(tag.name.clone(), fonts::regular(12.0), Color32::WHITE)
                .size()
                .x;
            let extra = if batch_mode { 38.0 } else { 56.0 };
            let w = text_w + extra;
            if cx + w > inner_w - pad && cx > pad {
                cx = pad;
                cy += chip_h + chip_gap;
            }
            chip_layout.push((cx, cy, w, index));
            cx += w + chip_gap;
        }
        let content_h = if tags.is_empty() {
            60.0
        } else {
            cy + chip_h + pad
        };
        let box_h = content_h.clamp(60.0, 150.0);
        let form_content_h = if batch_mode { 90.0 } else { 244.0 };
        let card_h = (86.0 + box_h + 16.0 + form_content_h + 24.0 + 64.0).max(360.0);
        let card = Rect::from_center_size(full.center(), Vec2::new(card_w, card_h))
            .translate(Vec2::new(0.0, (1.0 - anim_t) * 12.0));
        widgets::dialog_shadow(&painter, card, 10.0);
        widgets::fill_glass_rounded_dim(&painter, card, 10.0, theme.card(), 150.0 / 255.0);
        widgets::stroke_rounded(&painter, card, 10.0, theme.border(), 1.0);
        let x = card.left() + 22.0;
        let right = card.right() - 22.0;
        let title = if editing_id.is_some() {
            "编辑标签"
        } else if batch_mode {
            "批量管理"
        } else {
            "标签管理"
        };
        painter.text(
            egui::pos2(x, card.top() + 30.0),
            Align2::LEFT_CENTER,
            title,
            fonts::bold(16.0),
            theme.fg(),
        );
        let close_rect = Rect::from_min_size(
            egui::pos2(right - 30.0, card.top() + 14.0),
            Vec2::splat(30.0),
        );
        let mut close = self.icon_button(ctx, ui, close_rect, "X", "tag-modal-close");
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if close {
            self.modal = None;
            return;
        }

        painter.text(
            egui::pos2(x, card.top() + 64.0),
            Align2::LEFT_CENTER,
            "现有标签",
            fonts::bold(12.5),
            theme.fg(),
        );
        let batch_toggle_rect = Rect::from_min_size(
            egui::pos2(right - 76.0, card.top() + 52.0),
            Vec2::new(76.0, 24.0),
        );
        if self.tag_button(
            ctx,
            ui,
            batch_toggle_rect,
            if batch_mode {
                "退出批量"
            } else {
                "批量管理"
            },
            false,
            false,
            !batch_mode || editing_id.is_none(),
            "batch-toggle",
        ) {
            batch_mode = !batch_mode;
            selected.clear();
            batch_categorizing = false;
            batch_category.clear();
            editing_id = None;
            error = None;
        }

        // Tag chips layout
        let box_rect =
            Rect::from_min_size(egui::pos2(x, card.top() + 86.0), Vec2::new(inner_w, box_h));
        let max_tag_scroll = (content_h - box_h).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if box_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    tag_scroll = (tag_scroll - delta).clamp(0.0, max_tag_scroll);
                }
            }
        }
        tag_scroll = tag_scroll.clamp(0.0, max_tag_scroll);
        widgets::fill_rounded(&painter, box_rect, 10.0, theme.background());
        widgets::stroke_rounded(
            &painter,
            box_rect,
            10.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        let box_painter = ui.painter().with_clip_rect(box_rect);
        if tags.is_empty() {
            box_painter.text(
                egui::pos2(box_rect.left() + 14.0, box_rect.top() + 22.0),
                Align2::LEFT_CENTER,
                "暂无标签",
                fonts::regular(12.0),
                theme.muted_fg(),
            );
        }
        let mut edit_tag: Option<Tag> = None;
        let mut delete_tag_id: Option<String> = None;
        for (cx, cy, w, index) in &chip_layout {
            let tag = &tags[*index];
            let chip_rect = Rect::from_min_size(
                egui::pos2(box_rect.left() + *cx, box_rect.top() + *cy - tag_scroll),
                Vec2::new(*w, chip_h),
            );
            if chip_rect.bottom() < box_rect.top() - 2.0
                || chip_rect.top() > box_rect.bottom() + 2.0
            {
                continue;
            }
            let base = parse_tag_color(&tag.color);
            let is_selected = selected.contains(&tag.id);
            let fill = if batch_mode && !is_selected {
                Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 150)
            } else {
                base
            };
            widgets::fill_rounded(&box_painter, chip_rect, 15.0, fill);
            if batch_mode && is_selected {
                widgets::stroke_rounded(&box_painter, chip_rect, 15.0, theme.primary(), 2.0);
            }
            let name_galley = widgets::single_line(
                &box_painter,
                &tag.name,
                fonts::regular(12.0),
                Color32::WHITE,
                chip_rect.width() - if batch_mode { 34.0 } else { 52.0 },
            );
            box_painter.galley(
                egui::pos2(
                    chip_rect.left() + 10.0,
                    chip_rect.center().y - name_galley.size().y / 2.0,
                ),
                name_galley,
                Color32::WHITE,
            );
            if batch_mode {
                let check_rect = Rect::from_center_size(
                    egui::pos2(chip_rect.right() - 16.0, chip_rect.center().y),
                    Vec2::splat(14.0),
                );
                if is_selected {
                    self.paint_icon(ctx, &box_painter, "Check", check_rect, Color32::WHITE);
                }
                let response = ui.interact(
                    chip_rect,
                    Id::unique(("tag-chip-batch", tag.id.as_str())),
                    Sense::click(),
                );
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if response.clicked() {
                    if is_selected {
                        selected.remove(&tag.id);
                    } else {
                        selected.insert(tag.id.clone());
                    }
                }
            } else {
                let edit_rect = Rect::from_center_size(
                    egui::pos2(chip_rect.right() - 34.0, chip_rect.center().y),
                    Vec2::splat(18.0),
                );
                let del_rect = Rect::from_center_size(
                    egui::pos2(chip_rect.right() - 16.0, chip_rect.center().y),
                    Vec2::splat(18.0),
                );
                let edit_response = ui.interact(
                    edit_rect,
                    Id::unique(("tag-chip-edit", tag.id.as_str())),
                    Sense::click(),
                );
                let del_response = ui.interact(
                    del_rect,
                    Id::unique(("tag-chip-delete", tag.id.as_str())),
                    Sense::click(),
                );
                if edit_response.hovered() || del_response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                self.paint_icon(
                    ctx,
                    &box_painter,
                    "Pencil",
                    Rect::from_center_size(edit_rect.center(), Vec2::splat(12.0)),
                    Color32::from_white_alpha(if edit_response.hovered() { 255 } else { 190 }),
                );
                self.paint_icon(
                    ctx,
                    &box_painter,
                    "Trash2",
                    Rect::from_center_size(del_rect.center(), Vec2::splat(12.0)),
                    Color32::from_white_alpha(if del_response.hovered() { 255 } else { 190 }),
                );
                if edit_response.clicked() {
                    edit_tag = Some(tag.clone());
                }
                if del_response.clicked() {
                    delete_tag_id = Some(tag.id.clone());
                }
            }
            let _ = counts.get(&tag.id);
        }
        if let Some(tag) = edit_tag {
            editing_id = Some(tag.id.clone());
            name = tag.name.clone();
            category = if tag.category == "default" || tag.category == "未分组" {
                String::new()
            } else {
                tag.category.clone()
            };
            color = if tag.color.trim().is_empty() {
                "#3b82f6".to_owned()
            } else {
                tag.color.clone()
            };
            batch_mode = false;
            selected.clear();
            batch_categorizing = false;
            error = None;
        }
        if let Some(id) = delete_tag_id {
            match delete_tag(&self.data_dir, &id) {
                Ok(()) => {
                    if editing_id.as_deref() == Some(id.as_str()) {
                        editing_id = None;
                        name.clear();
                        category.clear();
                        color = "#3b82f6".to_owned();
                    }
                    selected.remove(&id);
                    self.reload_tags_after_change(ctx);
                    self.set_status("已删除标签");
                    error = None;
                }
                Err(err) => error = Some(err.to_string()),
            }
        }

        // Form area
        let form_top = box_rect.bottom() + 16.0;
        painter.line_segment(
            [
                egui::pos2(x, form_top - 8.0),
                egui::pos2(right, form_top - 8.0),
            ],
            egui::Stroke::new(1.0, theme.border()),
        );
        let mut submit_create = false;
        let mut submit_update = false;
        let mut cancel_edit = false;
        let mut start_batch_categorize = false;
        let mut submit_batch_category = false;
        let mut cancel_batch_category = false;
        let mut batch_delete = false;
        if batch_mode {
            if batch_categorizing {
                painter.text(
                    egui::pos2(x, form_top + 12.0),
                    Align2::LEFT_CENTER,
                    format!("批量设置分类 (选中 {} 个)", selected.len()),
                    fonts::bold(12.5),
                    theme.fg(),
                );
                let cancel_rect = Rect::from_min_size(
                    egui::pos2(right - 52.0, form_top + 2.0),
                    Vec2::new(52.0, 24.0),
                );
                if self.tag_button(
                    ctx,
                    ui,
                    cancel_rect,
                    "取消",
                    false,
                    false,
                    true,
                    "batch-cat-cancel",
                ) {
                    cancel_batch_category = true;
                }
                let confirm_rect = Rect::from_min_size(
                    egui::pos2(right - 64.0, form_top + 36.0),
                    Vec2::new(64.0, 36.0),
                );
                let input_rect = Rect::from_min_size(
                    egui::pos2(x, form_top + 36.0),
                    Vec2::new(inner_w - 72.0, 36.0),
                );
                tag_input(
                    ui,
                    input_rect,
                    &mut batch_category,
                    "输入新分类名称 (留空为未分组)",
                    "batch-category",
                    &theme,
                );
                if self.tag_button(
                    ctx,
                    ui,
                    confirm_rect,
                    "确定",
                    true,
                    false,
                    !selected.is_empty(),
                    "batch-cat-confirm",
                ) {
                    submit_batch_category = true;
                }
            } else {
                painter.text(
                    egui::pos2(x, form_top + 12.0),
                    Align2::LEFT_CENTER,
                    format!("已选择 {} 个标签", selected.len()),
                    fonts::bold(12.5),
                    theme.fg(),
                );
                painter.text(
                    egui::pos2(x, form_top + 34.0),
                    Align2::LEFT_CENTER,
                    "勾选上方标签后可批量分组或删除。",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                let group_rect =
                    Rect::from_min_size(egui::pos2(x, form_top + 56.0), Vec2::new(110.0, 34.0));
                let delete_rect = Rect::from_min_size(
                    egui::pos2(group_rect.right() + 10.0, form_top + 56.0),
                    Vec2::new(140.0, 34.0),
                );
                if self.tag_button(
                    ctx,
                    ui,
                    group_rect,
                    "批量分组",
                    true,
                    false,
                    !selected.is_empty(),
                    "batch-group",
                ) {
                    start_batch_categorize = true;
                }
                if self.tag_button(
                    ctx,
                    ui,
                    delete_rect,
                    &format!("删除选中 ({})", selected.len()),
                    false,
                    true,
                    !selected.is_empty(),
                    "batch-delete",
                ) {
                    batch_delete = true;
                }
            }
        } else {
            painter.text(
                egui::pos2(x, form_top + 12.0),
                Align2::LEFT_CENTER,
                if editing_id.is_some() {
                    "编辑标签信息"
                } else {
                    "创建新标签"
                },
                fonts::bold(12.5),
                theme.fg(),
            );
            if editing_id.is_some() {
                let cancel_rect = Rect::from_min_size(
                    egui::pos2(right - 64.0, form_top + 2.0),
                    Vec2::new(64.0, 24.0),
                );
                if self.tag_button(
                    ctx,
                    ui,
                    cancel_rect,
                    "取消编辑",
                    false,
                    false,
                    true,
                    "cancel-edit",
                ) {
                    cancel_edit = true;
                }
            }
            painter.text(
                egui::pos2(x, form_top + 36.0),
                Align2::LEFT_CENTER,
                "标签名称",
                fonts::regular(11.5),
                theme.muted_fg(),
            );
            let name_rect =
                Rect::from_min_size(egui::pos2(x, form_top + 50.0), Vec2::new(inner_w, 36.0));
            tag_input(ui, name_rect, &mut name, "输入标签名...", "name", &theme);
            painter.text(
                egui::pos2(x, form_top + 100.0),
                Align2::LEFT_CENTER,
                "分类",
                fonts::regular(11.5),
                theme.muted_fg(),
            );
            let category_rect =
                Rect::from_min_size(egui::pos2(x, form_top + 114.0), Vec2::new(inner_w, 36.0));
            tag_input(
                ui,
                category_rect,
                &mut category,
                "留空归入未分组",
                "category",
                &theme,
            );
            painter.text(
                egui::pos2(x, form_top + 164.0),
                Align2::LEFT_CENTER,
                "颜色",
                fonts::regular(11.5),
                theme.muted_fg(),
            );
            for (index, hex) in COLOR_PALETTE.iter().enumerate() {
                let center = egui::pos2(x + 16.0 + index as f32 * 36.0, form_top + 194.0);
                let rect = Rect::from_center_size(center, Vec2::splat(30.0));
                let response = ui.interact(rect, Id::unique(("tag-color", index)), Sense::click());
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let fill = parse_tag_color(hex);
                let selected_color = color.eq_ignore_ascii_case(hex);
                if selected_color {
                    painter.circle_stroke(center, 15.0, egui::Stroke::new(2.0, theme.primary()));
                }
                painter.circle_filled(center, 12.0, fill);
                if response.clicked() {
                    color = (*hex).to_owned();
                }
            }
            if let Some(message) = &error {
                painter.text(
                    egui::pos2(x, form_top + 228.0),
                    Align2::LEFT_CENTER,
                    message,
                    fonts::regular(11.0),
                    Color32::from_rgb(248, 113, 113),
                );
            }
        }

        // Footer
        let footer_line_y = card.bottom() - 64.0;
        painter.line_segment(
            [
                egui::pos2(x, footer_line_y),
                egui::pos2(right, footer_line_y),
            ],
            egui::Stroke::new(1.0, theme.border()),
        );
        let mut cleanup = false;
        if !batch_mode {
            let cleanup_rect =
                Rect::from_min_size(egui::pos2(x, card.bottom() - 50.0), Vec2::new(120.0, 32.0));
            if self.tag_button(
                ctx,
                ui,
                cleanup_rect,
                "清理无效关联",
                false,
                false,
                true,
                "cleanup",
            ) {
                cleanup = true;
            }
            let submit_rect = Rect::from_min_size(
                egui::pos2(right - 96.0, card.bottom() - 50.0),
                Vec2::new(96.0, 32.0),
            );
            let label = if editing_id.is_some() {
                "更新标签"
            } else {
                "创建标签"
            };
            if self.tag_button(
                ctx,
                ui,
                submit_rect,
                label,
                true,
                false,
                !name.trim().is_empty(),
                "submit",
            ) {
                if editing_id.is_some() {
                    submit_update = true;
                } else {
                    submit_create = true;
                }
            }
        }

        if cancel_edit {
            editing_id = None;
            name.clear();
            category.clear();
            color = "#3b82f6".to_owned();
            error = None;
        }
        if cancel_batch_category {
            batch_categorizing = false;
            batch_category.clear();
        }
        if start_batch_categorize {
            batch_categorizing = true;
            batch_category.clear();
        }
        if submit_batch_category {
            let ids: Vec<String> = selected.iter().cloned().collect();
            match self.batch_categorize_tags(ctx, &ids, &batch_category) {
                Ok(_) => {
                    selected.clear();
                    batch_mode = false;
                    batch_categorizing = false;
                    batch_category.clear();
                    error = None;
                }
                Err(err) => error = Some(err),
            }
        }
        if batch_delete {
            let ids: Vec<String> = selected.iter().cloned().collect();
            match self.batch_delete_tags_now(ctx, &ids) {
                Ok(_) => {
                    selected.clear();
                    batch_mode = false;
                    error = None;
                }
                Err(err) => error = Some(err),
            }
        }
        if submit_create || submit_update {
            let editing = editing_id.clone();
            match self.submit_tag_change(ctx, editing.as_deref(), &name, &category, &color) {
                Ok(()) => {
                    editing_id = None;
                    name.clear();
                    category.clear();
                    color = "#3b82f6".to_owned();
                    error = None;
                }
                Err(err) => error = Some(err),
            }
        }
        if cleanup {
            if let Err(err) = self.cleanup_tag_references_now(ctx) {
                error = Some(err);
            }
        }

        self.modal = Some(Modal::TagManager {
            editing_id,
            name,
            category,
            color,
            batch_mode,
            selected,
            batch_categorizing,
            batch_category,
            tag_scroll,
            error,
        });
    }
}
