use egui::{Align2, Color32, Context, Id, Rect, Sense, Ui, Vec2};

use comfy_core::auto_rules::{
    create_auto_rule, update_auto_rule, AutoRuleAction, AutoRuleCondition,
};
use comfy_core::library::{delete_favorite_group, load_favorite_groups};
use comfy_core::prompt_extra::{
    add_custom_prompt_entry, add_prompt_template, delete_custom_prompt_entry,
    delete_prompt_template, load_prompt_assistant_state, load_prompt_templates,
    update_prompt_template,
};
use comfy_core::trash::{delete_image, empty_trash};
use comfy_core::types::PromptLibraryEntry;
use comfy_ui::fonts;
use comfy_ui::widgets;

use crate::proto_rules::{
    action_label, build_rule_from_editor, cycle_option, field_label, match_mode_label,
    operator_label, RuleEditorInput,
};
use crate::proto_settings::create_favorite_group;
use crate::{GateScreen, Modal, PrototypeApp};
use comfy_core::auto_rules::{AUTO_RULE_ACTION_TYPES, AUTO_RULE_FIELDS, AUTO_RULE_OPERATORS};

impl PrototypeApp {
    pub fn reload_prompt_rows(&mut self) {
        let rows = comfy_core::library::load_prompt_display_rows(&self.data_dir);
        if rows.is_empty() && !self.prompt_real {
            return;
        }
        self.apply_prompt_display_rows(rows);
        self.sync_prompt_state_with_rows();
    }

    pub fn perform_delete(&mut self, ctx: &Context, rel_path: &str) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        match delete_image(&self.app_paths.app_dir, &self.data_dir, &root, rel_path) {
            Ok(trash_name) => {
                self.all_items.retain(|item| item.rel_path != rel_path);
                self.home_dirty = true;
                self.stats_dirty = true;
                self.metadata_details.remove(rel_path);
                self.thumbs.remove(rel_path);
                self.thumb_blurs.remove(rel_path);
                self.thumb_accents.remove(rel_path);
                self.thumb_requests.remove(rel_path);
                self.thumb_failed.remove(rel_path);
                self.metadata_requests.remove(rel_path);
                if self.gate == GateScreen::Lightbox {
                    self.lightbox_items.retain(|item| item.rel_path != rel_path);
                    if self.lightbox_items.is_empty() {
                        self.gate = self.lightbox_return;
                        self.lightbox_index = 0;
                    } else {
                        self.lightbox_index =
                            self.lightbox_index.min(self.lightbox_items.len() - 1);
                    }
                    self.preview = None;
                }
                self.refresh_page(ctx);
                self.set_status(format!("已移至回收站：{trash_name}"));
            }
            Err(error) => self.set_status(format!("移到回收站失败：{error}")),
        }
    }

    pub(crate) fn modal_input(
        &self,
        ui: &mut Ui,
        rect: Rect,
        value: &mut String,
        placeholder: &str,
        id: impl std::hash::Hash + std::fmt::Debug,
    ) {
        let theme = self.theme.clone();
        let frame = egui::Frame::NONE
            .fill(theme.background())
            .stroke(egui::Stroke::new(1.0, theme.tokens.input.to_color32()))
            .corner_radius(9.0)
            .inner_margin(egui::Margin::symmetric(10, 8));
        widgets::put_fitted(
            ui,
            rect,
            egui::TextEdit::singleline(value)
                .id(Id::unique(("modal-input", id)))
                .frame(frame)
                .desired_width(f32::INFINITY)
                .font(fonts::regular(12.5))
                .text_color(theme.fg())
                .hint_text(egui::RichText::new(placeholder).color(theme.muted_fg())),
        );
    }

    pub(crate) fn modal_multiline(
        &self,
        ui: &mut Ui,
        rect: Rect,
        value: &mut String,
        placeholder: &str,
        id: &str,
    ) {
        let theme = self.theme.clone();
        let frame = egui::Frame::NONE
            .fill(theme.background())
            .stroke(egui::Stroke::new(1.0, theme.tokens.input.to_color32()))
            .corner_radius(9.0)
            .inner_margin(egui::Margin::symmetric(10, 8));
        widgets::put_fitted(
            ui,
            rect,
            egui::TextEdit::multiline(value)
                .id(Id::unique(("modal-multiline", id)))
                .frame(frame)
                .desired_width(f32::INFINITY)
                .desired_rows(4)
                .font(fonts::regular(12.0))
                .text_color(theme.fg())
                .hint_text(egui::RichText::new(placeholder).color(theme.muted_fg())),
        );
    }

    pub(crate) fn modal_button(
        &self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        primary: bool,
        danger: bool,
    ) -> bool {
        self.modal_button_with_id(ctx, ui, rect, label, primary, danger, label)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn modal_button_with_id(
        &self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        primary: bool,
        danger: bool,
        id: impl std::hash::Hash + std::fmt::Debug,
    ) -> bool {
        self.modal_button_with_id_enabled(ctx, ui, rect, label, primary, danger, true, id)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn modal_button_with_id_enabled(
        &self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        primary: bool,
        danger: bool,
        enabled: bool,
        id: impl std::hash::Hash + std::fmt::Debug,
    ) -> bool {
        let theme = self.theme.clone();
        let response = ui.interact(
            rect,
            Id::unique(("modal-btn", id)),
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
        let painter = ui.painter().clone();
        let (bg, fg, border) = if !enabled {
            (
                theme.secondary().gamma_multiply(0.55),
                theme.muted_fg().gamma_multiply(0.7),
                theme.tokens.input.to_color32().gamma_multiply(0.5),
            )
        } else if danger {
            (
                Color32::from_rgb(168, 54, 54),
                Color32::WHITE,
                Color32::from_rgb(196, 74, 74),
            )
        } else if primary {
            (theme.primary(), theme.primary_fg(), theme.primary())
        } else {
            (
                if hovered {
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
            fonts::bold(12.0),
            fg,
        );
        enabled && response.clicked()
    }

    pub(crate) fn submit_modal(&mut self, ctx: &Context, modal: Modal) {
        match modal {
            Modal::ConfirmDelete { rel_path, .. } => {
                self.perform_delete(ctx, &rel_path);
            }
            Modal::ConfirmClearPreviewCache => {
                self.run_cache_action(ctx, 1);
            }
            Modal::ConfirmCleanEmptyFolders => {
                self.run_cache_action(ctx, 2);
            }
            Modal::ConfirmEmptyTrash => {
                match empty_trash(&self.app_paths.app_dir, &self.data_dir) {
                    Ok(removed) => self.set_status(format!("已清空回收站（{removed} 项）")),
                    Err(error) => self.set_status(format!("清空回收站失败：{error}")),
                }
                self.reload_trash();
                if self.trash_manager_open {
                    self.modal = Some(Modal::TrashManager);
                }
            }
            Modal::SaveTemplate {
                name,
                content,
                kind,
                error: _,
            } => match add_prompt_template(&self.data_dir, &name, &content, &kind, "自定义", "")
            {
                Ok(template) => {
                    self.prompt_templates = load_prompt_templates(&self.data_dir);
                    self.set_status(format!("已保存模板：{}", template.name));
                }
                Err(error) => {
                    self.modal = Some(Modal::SaveTemplate {
                        name,
                        content,
                        kind,
                        error: Some(error.to_string()),
                    });
                }
            },
            Modal::NewPromptEntry {
                en,
                zh,
                category,
                error: _,
            } => {
                let entry = PromptLibraryEntry {
                    text_en: en.clone(),
                    text_zh: zh.clone(),
                    category: category.clone(),
                    ..PromptLibraryEntry::default()
                };
                match add_custom_prompt_entry(&self.data_dir, entry) {
                    Ok(added) => {
                        self.reload_prompt_rows();
                        let preview: String = added.text_en.chars().take(24).collect();
                        self.set_status(format!("已添加词条：{preview}"));
                    }
                    Err(error) => {
                        self.modal = Some(Modal::NewPromptEntry {
                            en,
                            zh,
                            category,
                            error: Some(error.to_string()),
                        });
                    }
                }
            }
            Modal::NewFavoriteGroup { name, error: _ } => {
                match create_favorite_group(&self.data_dir, &name) {
                    Ok(group) => {
                        self.favorites = load_favorite_groups(&self.data_dir);
                        if self.gate == GateScreen::Gallery {
                            self.refresh_page(ctx);
                        }
                        self.set_status(format!("已创建分组：{}", group.name));
                    }
                    Err(error) => {
                        self.modal = Some(Modal::NewFavoriteGroup {
                            name,
                            error: Some(error.to_string()),
                        });
                    }
                }
            }
            Modal::ConfirmDeleteFavoriteGroup { id, .. } => {
                match delete_favorite_group(&self.data_dir, &id) {
                    Ok(()) => {
                        self.favorites = load_favorite_groups(&self.data_dir);
                        self.set_status("收藏分组已删除");
                        if self.gate == GateScreen::Gallery {
                            self.refresh_page(ctx);
                        }
                    }
                    Err(error) => self.set_status(format!("删除分组失败：{error}")),
                }
            }
            Modal::FavoriteGroups { .. } => {}
            Modal::CustomRootEditor { .. } => {}
            Modal::EditTemplate {
                id,
                name,
                content,
                kind,
                category,
                error: _,
            } => {
                match update_prompt_template(
                    &self.data_dir,
                    &id,
                    &name,
                    &content,
                    &kind,
                    &category,
                    "",
                ) {
                    Ok(()) => {
                        self.prompt_templates = load_prompt_templates(&self.data_dir);
                        self.set_status("模板已更新");
                    }
                    Err(error) => {
                        self.modal = Some(Modal::EditTemplate {
                            id,
                            name,
                            content,
                            kind,
                            category,
                            error: Some(error.to_string()),
                        });
                    }
                }
            }
            Modal::ConfirmDeleteTemplate { id, .. } => {
                match delete_prompt_template(&self.data_dir, &id) {
                    Ok(()) => {
                        self.prompt_templates = load_prompt_templates(&self.data_dir);
                        self.set_status("模板已删除");
                    }
                    Err(error) => self.set_status(format!("删除模板失败：{error}")),
                }
            }
            Modal::ConfirmDeletePromptEntry { id, .. } => {
                match delete_custom_prompt_entry(&self.data_dir, &id) {
                    Ok(()) => {
                        self.reload_prompt_rows();
                        self.prompt_assistant_state = load_prompt_assistant_state(&self.data_dir);
                        self.set_status("自定义提示词已删除");
                    }
                    Err(error) => self.set_status(format!("删除自定义提示词失败：{error}")),
                }
            }
            Modal::PromptToolLinks { .. } => {}
            Modal::ConfirmDeleteRule { id, .. } => {
                self.delete_rule_by_id(&id);
            }
            Modal::AutoRuleEditor {
                id,
                name,
                enabled,
                match_mode,
                field,
                operator,
                value,
                action_type,
                action_value,
                extra_conditions,
                extra_actions,
                error: _,
            } => {
                let rule = build_rule_from_editor(RuleEditorInput {
                    id: id.clone(),
                    name: name.clone(),
                    enabled,
                    match_mode: match_mode.clone(),
                    field: field.clone(),
                    operator: operator.clone(),
                    value: value.clone(),
                    action_type: action_type.clone(),
                    action_value: action_value.clone(),
                    extra_conditions: extra_conditions.clone(),
                    extra_actions: extra_actions.clone(),
                });
                let result = if id.is_some() {
                    update_auto_rule(&self.data_dir, rule)
                } else {
                    create_auto_rule(&self.data_dir, rule)
                };
                match result {
                    Ok(saved) => {
                        self.reload_auto_rules();
                        self.set_status(format!("已保存规则：{}", saved.name));
                    }
                    Err(error) => {
                        self.modal = Some(Modal::AutoRuleEditor {
                            id,
                            name,
                            enabled,
                            match_mode,
                            field,
                            operator,
                            value,
                            action_type,
                            action_value,
                            extra_conditions,
                            extra_actions,
                            error: Some(error.to_string()),
                        });
                    }
                }
            }
            Modal::BatchMove {
                target_folder,
                error: _,
                notice_until: _,
            } => {
                if target_folder.trim().is_empty() {
                    self.modal = Some(Modal::BatchMove {
                        target_folder,
                        error: Some("请输入目标文件夹".to_owned()),
                        notice_until: None,
                    });
                    return;
                }
                if let Err(message) = self.batch_move_now(ctx, &target_folder) {
                    self.modal = Some(Modal::BatchMove {
                        target_folder,
                        error: Some(message),
                        notice_until: None,
                    });
                }
            }
            Modal::BatchDelete { paths } => {
                self.batch_delete_now(ctx, &paths);
            }
            Modal::ConfirmOrganize => {
                let _ = self.organize_files_now(ctx, "month");
            }
            Modal::Export {
                target_dir,
                move_files,
                confirm_move,
                error: _,
            } => {
                if target_dir.trim().is_empty() {
                    self.modal = Some(Modal::Export {
                        target_dir,
                        move_files,
                        confirm_move,
                        error: Some("请输入目标路径".to_owned()),
                    });
                    return;
                }
                if move_files && !confirm_move {
                    self.modal = Some(Modal::Export {
                        target_dir,
                        move_files,
                        confirm_move: true,
                        error: None,
                    });
                    return;
                }
                if let Err(message) = self.export_images_now(ctx, &target_dir, move_files) {
                    self.modal = Some(Modal::Export {
                        target_dir,
                        move_files,
                        confirm_move,
                        error: Some(message),
                    });
                }
            }
            Modal::TagManager { .. } => {}
            Modal::Launcher { .. } => {}
            Modal::TrashManager => {}
            Modal::DirectoryBinding => {}
            Modal::CustomRoots => {}
        }
    }

    pub fn draw_modal(&mut self, ctx: &Context, ui: &mut Ui) {
        let is_open = self.modal.is_some();
        if is_open && !self.modal_was_open {
            self.modal_anim_start = Some(std::time::Instant::now());
        }
        self.modal_was_open = is_open;
        let Some(mut modal) = self.modal.take() else {
            return;
        };
        let anim_t = if self.capture.is_some() {
            1.0
        } else {
            self.modal_anim_start
                .map(|start| (start.elapsed().as_secs_f32() / 0.2).clamp(0.0, 1.0))
                .unwrap_or(1.0)
        };
        if anim_t < 1.0 {
            ctx.request_repaint();
        }
        self.modal_anim_t = anim_t;
        if matches!(modal, Modal::TagManager { .. }) {
            self.draw_tag_manager_modal(ctx, ui, ctx.content_rect(), modal);
            return;
        }
        if matches!(modal, Modal::Launcher { .. }) {
            self.draw_launcher_modal(ctx, ui, ctx.content_rect(), modal);
            return;
        }
        if matches!(modal, Modal::FavoriteGroups { .. }) {
            self.draw_favorite_groups_modal(ctx, ui, ctx.content_rect(), modal);
            return;
        }
        if matches!(modal, Modal::CustomRootEditor { .. }) {
            self.draw_custom_root_editor_modal(ctx, ui, ctx.content_rect(), modal);
            return;
        }
        if matches!(modal, Modal::PromptToolLinks { .. }) {
            self.draw_prompt_tool_links_modal(ctx, ui, ctx.content_rect(), modal);
            return;
        }
        if matches!(modal, Modal::TrashManager) {
            self.draw_trash_manager_modal(ctx, ui, ctx.content_rect());
            return;
        }
        if matches!(modal, Modal::DirectoryBinding) {
            self.draw_directory_binding_modal(ctx, ui, ctx.content_rect());
            return;
        }
        if matches!(modal, Modal::CustomRoots) {
            self.draw_custom_roots_modal(ctx, ui, ctx.content_rect());
            return;
        }
        let theme = self.theme.clone();
        let full = ctx.content_rect();
        ui.interact(full, egui::Id::unique("modal-backdrop"), Sense::click());
        ui.painter()
            .rect_filled(full, 0.0, Color32::from_black_alpha((150.0 * anim_t) as u8));
        let card_w = 440.0;
        let card_h = match &modal {
            Modal::ConfirmDelete { .. } => 206.0,
            Modal::ConfirmEmptyTrash => 196.0,
            Modal::TrashManager => 0.0,
            Modal::DirectoryBinding => 0.0,
            Modal::CustomRoots => 0.0,
            Modal::ConfirmClearPreviewCache => 206.0,
            Modal::ConfirmCleanEmptyFolders => 206.0,
            Modal::SaveTemplate { .. } => 276.0,
            Modal::NewPromptEntry { .. } => 386.0,
            Modal::NewFavoriteGroup { .. } => 236.0,
            Modal::ConfirmDeleteFavoriteGroup { .. } => 206.0,
            Modal::FavoriteGroups { .. } => 0.0,
            Modal::CustomRootEditor { .. } => 0.0,
            Modal::EditTemplate { .. } => 430.0,
            Modal::ConfirmDeleteTemplate { .. } => 206.0,
            Modal::ConfirmDeletePromptEntry { .. } => 206.0,
            Modal::PromptToolLinks { .. } => 0.0,
            Modal::ConfirmDeleteRule { .. } => 206.0,
            Modal::AutoRuleEditor {
                extra_conditions,
                extra_actions,
                ..
            } => (430.0 + (extra_conditions.len() + extra_actions.len()) as f32 * 42.0).min(860.0),
            Modal::BatchMove { .. } => 310.0,
            Modal::BatchDelete { .. } => 206.0,
            Modal::Export { .. } => 310.0,
            Modal::ConfirmOrganize => 206.0,
            Modal::TagManager { .. } => 620.0,
            Modal::Launcher { .. } => 620.0,
        };
        let card = Rect::from_center_size(full.center(), Vec2::new(card_w, card_h))
            .translate(Vec2::new(0.0, (1.0 - anim_t) * 12.0));
        let painter = ui.painter().with_clip_rect(full);
        widgets::dialog_shadow(&painter, card, 18.0);
        widgets::fill_glass_rounded_dim(&painter, card, 10.0, theme.card(), 150.0 / 255.0);
        widgets::stroke_rounded(&painter, card, 10.0, theme.border(), 1.0);
        let x = card.left() + 22.0;
        let right = card.right() - 22.0;

        let title = match &modal {
            Modal::ConfirmDelete { .. } => "移到回收站",
            Modal::ConfirmEmptyTrash => "清空回收站",
            Modal::TrashManager => "回收站管理",
            Modal::DirectoryBinding => "切换 output 位置",
            Modal::CustomRoots => "管理自定义目录",
            Modal::ConfirmClearPreviewCache => "清理预览缓存",
            Modal::ConfirmCleanEmptyFolders => "清理空文件夹",
            Modal::SaveTemplate { .. } => "存为模板",
            Modal::NewPromptEntry { .. } => "新建词条",
            Modal::NewFavoriteGroup { .. } => "新建收藏分组",
            Modal::ConfirmDeleteFavoriteGroup { .. } => "删除收藏分组",
            Modal::FavoriteGroups { .. } => "收藏夹分组",
            Modal::CustomRootEditor { .. } => "自定义目录",
            Modal::EditTemplate { .. } => "编辑模板",
            Modal::ConfirmDeleteTemplate { .. } => "删除模板",
            Modal::ConfirmDeletePromptEntry { .. } => "删除自定义词条",
            Modal::PromptToolLinks { .. } => "管理自定义提示词链接",
            Modal::ConfirmDeleteRule { .. } => "删除自动规则",
            Modal::AutoRuleEditor { id, .. } => {
                if id.is_some() {
                    "编辑自动规则"
                } else {
                    "新建自动规则"
                }
            }
            Modal::BatchMove { .. } => "移动图片",
            Modal::BatchDelete { .. } => "移到回收站",
            Modal::Export { .. } => "导出图片",
            Modal::ConfirmOrganize => "按日期整理文件",
            Modal::TagManager { .. } => "标签管理",
            Modal::Launcher { .. } => "外部工具启动器",
        };
        painter.text(
            egui::pos2(x, card.top() + 30.0),
            Align2::LEFT_CENTER,
            title,
            fonts::bold(16.0),
            theme.fg(),
        );

        match &mut modal {
            Modal::ConfirmDelete { name, .. } => {
                let message =
                    format!("确定将「{name}」移至回收站吗？可在 个人中心 → 回收站 恢复。");
                let galley = widgets::wrapped(
                    &painter,
                    &message,
                    fonts::regular(12.5),
                    theme.muted_fg(),
                    right - x,
                    4,
                );
                painter.galley(egui::pos2(x, card.top() + 62.0), galley, theme.muted_fg());
            }
            Modal::TrashManager => {}
            Modal::DirectoryBinding => {}
            Modal::CustomRoots => {}
            Modal::ConfirmEmptyTrash => {
                let message = "确定永久删除回收站中的全部文件吗？此操作不可撤销。";
                let galley = widgets::wrapped(
                    &painter,
                    message,
                    fonts::regular(12.5),
                    theme.muted_fg(),
                    right - x,
                    4,
                );
                painter.galley(egui::pos2(x, card.top() + 62.0), galley, theme.muted_fg());
            }
            Modal::ConfirmClearPreviewCache => {
                let message = "确定要清空预览缓存吗？下次查看时会重新生成。";
                let galley = widgets::wrapped(
                    &painter,
                    message,
                    fonts::regular(12.5),
                    theme.muted_fg(),
                    right - x,
                    4,
                );
                painter.galley(egui::pos2(x, card.top() + 62.0), galley, theme.muted_fg());
            }
            Modal::ConfirmCleanEmptyFolders => {
                let message = "确定要清理所有空文件夹吗？";
                let galley = widgets::wrapped(
                    &painter,
                    message,
                    fonts::regular(12.5),
                    theme.muted_fg(),
                    right - x,
                    4,
                );
                painter.galley(egui::pos2(x, card.top() + 62.0), galley, theme.muted_fg());
            }
            Modal::SaveTemplate {
                name,
                content,
                error,
                ..
            } => {
                painter.text(
                    egui::pos2(x, card.top() + 70.0),
                    Align2::LEFT_CENTER,
                    "模板名称",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                let input_rect = Rect::from_min_size(
                    egui::pos2(x, card.top() + 84.0),
                    Vec2::new(right - x, 34.0),
                );
                self.modal_input(ui, input_rect, name, "输入模板名称", "template-name");
                painter.text(
                    egui::pos2(x, card.top() + 140.0),
                    Align2::LEFT_CENTER,
                    "模板内容（当前编辑器）",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                let content_galley = widgets::wrapped(
                    &painter,
                    content,
                    fonts::regular(11.5),
                    theme.fg(),
                    right - x,
                    2,
                );
                painter.galley(
                    egui::pos2(x, card.top() + 156.0),
                    content_galley,
                    theme.fg(),
                );
                if let Some(message) = error {
                    painter.text(
                        egui::pos2(x, card.bottom() - 70.0),
                        Align2::LEFT_CENTER,
                        message,
                        fonts::regular(11.0),
                        Color32::from_rgb(248, 113, 113),
                    );
                }
            }
            Modal::NewPromptEntry {
                en,
                zh,
                category,
                error,
            } => {
                let mut y = card.top() + 68.0;
                let fields: [(&str, &str, &mut String, &str); 3] = [
                    ("英文提示词", "masterpiece, best quality", en, "prompt-en"),
                    ("中文翻译（可选）", "杰作，最佳画质", zh, "prompt-zh"),
                    ("分类", "我的词条", category, "prompt-cat"),
                ];
                for (label, placeholder, value, id) in fields {
                    painter.text(
                        egui::pos2(x, y),
                        Align2::LEFT_CENTER,
                        label,
                        fonts::regular(11.5),
                        theme.muted_fg(),
                    );
                    let rect =
                        Rect::from_min_size(egui::pos2(x, y + 12.0), Vec2::new(right - x, 34.0));
                    self.modal_input(ui, rect, value, placeholder, id);
                    y += 66.0;
                }
                if let Some(message) = error {
                    painter.text(
                        egui::pos2(x, card.bottom() - 68.0),
                        Align2::LEFT_CENTER,
                        message,
                        fonts::regular(11.0),
                        Color32::from_rgb(248, 113, 113),
                    );
                }
            }
            Modal::NewFavoriteGroup { name, error } => {
                painter.text(
                    egui::pos2(x, card.top() + 74.0),
                    Align2::LEFT_CENTER,
                    "分组名称",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                let input_rect = Rect::from_min_size(
                    egui::pos2(x, card.top() + 88.0),
                    Vec2::new(right - x, 34.0),
                );
                self.modal_input(ui, input_rect, name, "输入分组名称", "fav-group-name");
                if let Some(message) = error {
                    painter.text(
                        egui::pos2(x, card.bottom() - 70.0),
                        Align2::LEFT_CENTER,
                        message,
                        fonts::regular(11.0),
                        Color32::from_rgb(248, 113, 113),
                    );
                }
            }
            Modal::ConfirmDeleteFavoriteGroup { name, .. } => {
                let message = format!(
                    "确定删除收藏分组「{name}」吗？删除后不会删除图片，只会移除这个分组本身。"
                );
                let galley = widgets::wrapped(
                    &painter,
                    &message,
                    fonts::regular(12.5),
                    theme.muted_fg(),
                    right - x,
                    4,
                );
                painter.galley(egui::pos2(x, card.top() + 62.0), galley, theme.muted_fg());
            }
            Modal::FavoriteGroups { .. } => {}
            Modal::CustomRootEditor { .. } => {}
            Modal::EditTemplate {
                name,
                content,
                kind,
                category,
                error,
                ..
            } => {
                painter.text(
                    egui::pos2(x, card.top() + 68.0),
                    Align2::LEFT_CENTER,
                    "模板名称",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                let name_rect = Rect::from_min_size(
                    egui::pos2(x, card.top() + 80.0),
                    Vec2::new(right - x, 34.0),
                );
                self.modal_input(ui, name_rect, name, "输入模板名称", "edit-template-name");
                painter.text(
                    egui::pos2(x, card.top() + 126.0),
                    Align2::LEFT_CENTER,
                    "模板内容",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                let content_rect = Rect::from_min_size(
                    egui::pos2(x, card.top() + 138.0),
                    Vec2::new(right - x, 110.0),
                );
                self.modal_multiline(
                    ui,
                    content_rect,
                    content,
                    "输入提示词内容",
                    "edit-template-content",
                );
                painter.text(
                    egui::pos2(x, card.top() + 264.0),
                    Align2::LEFT_CENTER,
                    "类型",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                let kind_rect =
                    Rect::from_min_size(egui::pos2(x, card.top() + 276.0), Vec2::new(100.0, 32.0));
                let kind_label = match kind.as_str() {
                    "negative" => "反向",
                    "other" => "其他",
                    _ => "正向",
                };
                if self.modal_button(ctx, ui, kind_rect, kind_label, false, false) {
                    *kind = match kind.as_str() {
                        "positive" => "negative".to_owned(),
                        "negative" => "other".to_owned(),
                        _ => "positive".to_owned(),
                    };
                }
                painter.text(
                    egui::pos2(x + 116.0, card.top() + 264.0),
                    Align2::LEFT_CENTER,
                    "分类",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                let category_rect = Rect::from_min_size(
                    egui::pos2(x + 116.0, card.top() + 276.0),
                    Vec2::new((right - x - 116.0).max(80.0), 32.0),
                );
                self.modal_input(
                    ui,
                    category_rect,
                    category,
                    "例如：人物、画风",
                    "edit-template-category",
                );
                if let Some(message) = error {
                    painter.text(
                        egui::pos2(x, card.bottom() - 70.0),
                        Align2::LEFT_CENTER,
                        message,
                        fonts::regular(11.0),
                        Color32::from_rgb(248, 113, 113),
                    );
                }
            }
            Modal::ConfirmDeleteTemplate { name, .. } => {
                let message = format!("确定删除模板「{name}」吗？");
                let galley = widgets::wrapped(
                    &painter,
                    &message,
                    fonts::regular(12.5),
                    theme.muted_fg(),
                    right - x,
                    4,
                );
                painter.galley(egui::pos2(x, card.top() + 62.0), galley, theme.muted_fg());
            }
            Modal::ConfirmDeletePromptEntry { label, .. } => {
                let message = format!("确定删除自定义提示词「{label}」吗？此操作不可撤销。");
                let galley = widgets::wrapped(
                    &painter,
                    &message,
                    fonts::regular(12.5),
                    theme.muted_fg(),
                    right - x,
                    4,
                );
                painter.galley(egui::pos2(x, card.top() + 62.0), galley, theme.muted_fg());
            }
            Modal::PromptToolLinks { .. } => {}
            Modal::ConfirmDeleteRule { name, .. } => {
                let message =
                    format!("确定删除规则「{name}」吗？已执行的标签、收藏或移动结果不会撤销。");
                let galley = widgets::wrapped(
                    &painter,
                    &message,
                    fonts::regular(12.5),
                    theme.muted_fg(),
                    right - x,
                    4,
                );
                painter.galley(egui::pos2(x, card.top() + 62.0), galley, theme.muted_fg());
            }
            Modal::AutoRuleEditor {
                name,
                enabled,
                match_mode,
                field,
                operator,
                value,
                action_type,
                action_value,
                extra_conditions,
                extra_actions,
                error,
                ..
            } => {
                painter.text(
                    egui::pos2(x, card.top() + 62.0),
                    Align2::LEFT_CENTER,
                    "规则名称",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                let name_rect = Rect::from_min_size(
                    egui::pos2(x, card.top() + 74.0),
                    Vec2::new(right - x, 34.0),
                );
                self.modal_input(ui, name_rect, name, "例如：Pony 自动打标签", "rule-name");

                let enabled_rect =
                    Rect::from_min_size(egui::pos2(x, card.top() + 126.0), Vec2::new(92.0, 32.0));
                if self.modal_button(
                    ctx,
                    ui,
                    enabled_rect,
                    if *enabled { "已启用" } else { "已停用" },
                    *enabled,
                    false,
                ) {
                    *enabled = !*enabled;
                }
                let mode_rect = Rect::from_min_size(
                    egui::pos2(x + 100.0, card.top() + 126.0),
                    Vec2::new(132.0, 32.0),
                );
                if self.modal_button(
                    ctx,
                    ui,
                    mode_rect,
                    match_mode_label(match_mode),
                    false,
                    false,
                ) {
                    *match_mode = if match_mode == "any" {
                        "all".to_owned()
                    } else {
                        "any".to_owned()
                    };
                }

                painter.text(
                    egui::pos2(x, card.top() + 180.0),
                    Align2::LEFT_CENTER,
                    "条件",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                let mut row_y = card.top() + 192.0;
                let field_rect = Rect::from_min_size(egui::pos2(x, row_y), Vec2::new(96.0, 34.0));
                if self.modal_button(ctx, ui, field_rect, field_label(field), false, false) {
                    *field = cycle_option(AUTO_RULE_FIELDS, field);
                }
                let op_rect =
                    Rect::from_min_size(egui::pos2(x + 104.0, row_y), Vec2::new(88.0, 34.0));
                if self.modal_button(ctx, ui, op_rect, operator_label(operator), false, false) {
                    *operator = cycle_option(AUTO_RULE_OPERATORS, operator);
                }
                let value_rect = Rect::from_min_size(
                    egui::pos2(x + 200.0, row_y),
                    Vec2::new(right - x - 200.0, 34.0),
                );
                self.modal_input(ui, value_rect, value, "匹配值，例如 pony", "rule-value");
                row_y += 42.0;
                let mut remove_condition: Option<usize> = None;
                for (index, condition) in extra_conditions.iter_mut().enumerate() {
                    let field_rect =
                        Rect::from_min_size(egui::pos2(x, row_y), Vec2::new(96.0, 34.0));
                    if self.modal_button_with_id(
                        ctx,
                        ui,
                        field_rect,
                        field_label(&condition.field),
                        false,
                        false,
                        ("rule-extra-field", index),
                    ) {
                        condition.field = cycle_option(AUTO_RULE_FIELDS, &condition.field);
                    }
                    let op_rect =
                        Rect::from_min_size(egui::pos2(x + 104.0, row_y), Vec2::new(88.0, 34.0));
                    if self.modal_button_with_id(
                        ctx,
                        ui,
                        op_rect,
                        operator_label(&condition.operator),
                        false,
                        false,
                        ("rule-extra-op", index),
                    ) {
                        condition.operator = cycle_option(AUTO_RULE_OPERATORS, &condition.operator);
                    }
                    let value_rect = Rect::from_min_size(
                        egui::pos2(x + 200.0, row_y),
                        Vec2::new(right - x - 200.0 - 48.0, 34.0),
                    );
                    self.modal_input(
                        ui,
                        value_rect,
                        &mut condition.value,
                        "匹配值",
                        ("rule-extra-value", index),
                    );
                    let remove_rect = Rect::from_min_size(
                        egui::pos2(right - 42.0, row_y + 3.0),
                        Vec2::new(42.0, 28.0),
                    );
                    if self.modal_button_with_id(
                        ctx,
                        ui,
                        remove_rect,
                        "删除",
                        false,
                        true,
                        ("rule-remove-condition", index),
                    ) {
                        remove_condition = Some(index);
                    }
                    row_y += 42.0;
                }
                let add_condition_rect =
                    Rect::from_min_size(egui::pos2(x, row_y), Vec2::new(96.0, 28.0));
                let add_condition =
                    self.modal_button(ctx, ui, add_condition_rect, "添加条件", false, false);
                row_y += 40.0;

                painter.text(
                    egui::pos2(x, row_y),
                    Align2::LEFT_CENTER,
                    "动作",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                row_y += 12.0;
                let action_rect = Rect::from_min_size(egui::pos2(x, row_y), Vec2::new(132.0, 34.0));
                if self.modal_button(
                    ctx,
                    ui,
                    action_rect,
                    action_label(action_type),
                    false,
                    false,
                ) {
                    *action_type = cycle_option(AUTO_RULE_ACTION_TYPES, action_type);
                }
                let action_value_rect = Rect::from_min_size(
                    egui::pos2(x + 140.0, row_y),
                    Vec2::new(right - x - 140.0, 34.0),
                );
                self.modal_input(
                    ui,
                    action_value_rect,
                    action_value,
                    "标签名 / 分组名 / 目标文件夹",
                    "rule-action-value",
                );
                row_y += 42.0;
                let mut remove_action: Option<usize> = None;
                for (index, action) in extra_actions.iter_mut().enumerate() {
                    let action_rect =
                        Rect::from_min_size(egui::pos2(x, row_y), Vec2::new(132.0, 34.0));
                    if self.modal_button_with_id(
                        ctx,
                        ui,
                        action_rect,
                        action_label(&action.action_type),
                        false,
                        false,
                        ("rule-extra-action", index),
                    ) {
                        action.action_type =
                            cycle_option(AUTO_RULE_ACTION_TYPES, &action.action_type);
                    }
                    let action_value_rect = Rect::from_min_size(
                        egui::pos2(x + 140.0, row_y),
                        Vec2::new(right - x - 140.0 - 48.0, 34.0),
                    );
                    self.modal_input(
                        ui,
                        action_value_rect,
                        &mut action.value,
                        "标签名 / 分组名 / 目标文件夹",
                        ("rule-extra-action-value", index),
                    );
                    let remove_rect = Rect::from_min_size(
                        egui::pos2(right - 42.0, row_y + 3.0),
                        Vec2::new(42.0, 28.0),
                    );
                    if self.modal_button_with_id(
                        ctx,
                        ui,
                        remove_rect,
                        "删除",
                        false,
                        true,
                        ("rule-remove-action", index),
                    ) {
                        remove_action = Some(index);
                    }
                    row_y += 42.0;
                }
                let add_action_rect =
                    Rect::from_min_size(egui::pos2(x, row_y), Vec2::new(96.0, 28.0));
                let add_action =
                    self.modal_button(ctx, ui, add_action_rect, "添加动作", false, false);
                if add_condition {
                    extra_conditions.push(AutoRuleCondition {
                        field: AUTO_RULE_FIELDS[0].to_owned(),
                        operator: AUTO_RULE_OPERATORS[0].to_owned(),
                        value: String::new(),
                    });
                }
                if let Some(index) = remove_condition {
                    if index < extra_conditions.len() {
                        extra_conditions.remove(index);
                    }
                }
                if add_action {
                    extra_actions.push(AutoRuleAction {
                        action_type: AUTO_RULE_ACTION_TYPES[0].to_owned(),
                        value: String::new(),
                    });
                }
                if let Some(index) = remove_action {
                    if index < extra_actions.len() {
                        extra_actions.remove(index);
                    }
                }
                if let Some(message) = error {
                    painter.text(
                        egui::pos2(x, card.bottom() - 70.0),
                        Align2::LEFT_CENTER,
                        message,
                        fonts::regular(11.0),
                        Color32::from_rgb(248, 113, 113),
                    );
                }
            }
            Modal::BatchMove {
                target_folder,
                error,
                notice_until,
            } => {
                let count = self.selected_paths.len();
                painter.text(
                    egui::pos2(x, card.top() + 64.0),
                    Align2::LEFT_CENTER,
                    format!("将选中的 {count} 张图片移动到新的位置"),
                    fonts::regular(12.5),
                    theme.muted_fg(),
                );
                painter.text(
                    egui::pos2(x, card.top() + 96.0),
                    Align2::LEFT_CENTER,
                    "目标文件夹路径",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                let input_rect = Rect::from_min_size(
                    egui::pos2(x, card.top() + 110.0),
                    Vec2::new(right - x, 36.0),
                );
                self.modal_input(
                    ui,
                    input_rect,
                    target_folder,
                    "例如: 2026-01/精选集",
                    "batch-move-target",
                );
                let now = ctx.input(|input| input.time);
                if let Some(until) = *notice_until {
                    if now >= until {
                        *notice_until = None;
                        if error.as_deref() == Some("检测到非法字符，已自动移除") {
                            *error = None;
                        }
                    }
                }
                if target_folder
                    .chars()
                    .any(|ch| matches!(ch, '<' | '>' | '"' | '|' | '?' | '*'))
                {
                    target_folder.retain(|ch| !matches!(ch, '<' | '>' | '"' | '|' | '?' | '*'));
                    *error = Some("检测到非法字符，已自动移除".to_owned());
                    *notice_until = Some(now + 2.0);
                }
                if let Some(message) = error {
                    painter.text(
                        egui::pos2(x, card.top() + 158.0),
                        Align2::LEFT_CENTER,
                        message,
                        fonts::regular(11.0),
                        Color32::from_rgb(248, 113, 113),
                    );
                }
                let info_rect = Rect::from_min_size(
                    egui::pos2(x, card.top() + 174.0),
                    Vec2::new(right - x, 62.0),
                );
                widgets::fill_rounded(&painter, info_rect, 8.0, theme.secondary());
                widgets::stroke_rounded(&painter, info_rect, 8.0, theme.border(), 1.0);
                let info_text = "支持相对路径（如 new_folder）或绝对路径（如 H:\\Backup）。\n不支持字符: < > \" | ? *";
                let info_galley = widgets::wrapped(
                    &painter,
                    info_text,
                    fonts::regular(10.5),
                    theme.muted_fg(),
                    info_rect.width() - 20.0,
                    3,
                );
                painter.galley(
                    egui::pos2(info_rect.left() + 10.0, info_rect.top() + 8.0),
                    info_galley,
                    theme.muted_fg(),
                );
            }
            Modal::BatchDelete { paths } => {
                let message = format!(
                    "确定将选中的 {} 张图片移至回收站吗？可在 个人中心 → 回收站 恢复。",
                    paths.len()
                );
                let galley = widgets::wrapped(
                    &painter,
                    &message,
                    fonts::regular(12.5),
                    theme.muted_fg(),
                    right - x,
                    4,
                );
                painter.galley(egui::pos2(x, card.top() + 62.0), galley, theme.muted_fg());
            }
            Modal::Export {
                target_dir,
                move_files,
                confirm_move,
                error,
            } => {
                let count = self.selected_paths.len();
                painter.text(
                    egui::pos2(x, card.top() + 64.0),
                    Align2::LEFT_CENTER,
                    format!("将选中的 {count} 张图片导出到指定文件夹。"),
                    fonts::regular(12.5),
                    theme.muted_fg(),
                );
                painter.text(
                    egui::pos2(x, card.top() + 100.0),
                    Align2::LEFT_CENTER,
                    "目标路径",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
                let input_rect = Rect::from_min_size(
                    egui::pos2(x, card.top() + 114.0),
                    Vec2::new(right - x, 36.0),
                );
                self.modal_input(
                    ui,
                    input_rect,
                    target_dir,
                    "例如：D:/图片/导出",
                    "export-target",
                );
                let checkbox_rect =
                    Rect::from_min_size(egui::pos2(x, card.top() + 166.0), Vec2::splat(18.0));
                let checkbox_response = ui.interact(
                    checkbox_rect,
                    Id::unique("export-move-checkbox"),
                    Sense::click(),
                );
                if checkbox_response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if *move_files {
                    widgets::fill_rounded(&painter, checkbox_rect, 4.0, theme.primary());
                    self.paint_icon(
                        ctx,
                        &painter,
                        "Check",
                        Rect::from_center_size(checkbox_rect.center(), Vec2::splat(12.0)),
                        theme.primary_fg(),
                    );
                } else {
                    widgets::fill_rounded(&painter, checkbox_rect, 4.0, theme.background());
                    widgets::stroke_rounded(
                        &painter,
                        checkbox_rect,
                        4.0,
                        theme.tokens.input.to_color32(),
                        1.0,
                    );
                }
                painter.text(
                    egui::pos2(x + 26.0, checkbox_rect.center().y),
                    Align2::LEFT_CENTER,
                    "移动文件而不是复制",
                    fonts::regular(12.0),
                    theme.fg(),
                );
                if checkbox_response.clicked() {
                    *move_files = !*move_files;
                    *confirm_move = false;
                }
                if *move_files {
                    let warning = if *confirm_move {
                        "再次点击「确认导出」继续，移动后原文件将被删除。"
                    } else {
                        "移动模式会从原目录删除文件，此操作不可撤销。"
                    };
                    painter.text(
                        egui::pos2(x, card.top() + 202.0),
                        Align2::LEFT_CENTER,
                        warning,
                        fonts::regular(11.0),
                        Color32::from_rgb(245, 158, 11),
                    );
                }
                if let Some(message) = error {
                    painter.text(
                        egui::pos2(x, card.top() + 230.0),
                        Align2::LEFT_CENTER,
                        message,
                        fonts::regular(11.0),
                        Color32::from_rgb(248, 113, 113),
                    );
                }
            }
            Modal::ConfirmOrganize => {
                let message =
                    "确定要按日期自动整理文件吗？这将把散落在根目录的图片移动到年/月子文件夹中。";
                let galley = widgets::wrapped(
                    &painter,
                    message,
                    fonts::regular(12.5),
                    theme.muted_fg(),
                    right - x,
                    4,
                );
                painter.galley(egui::pos2(x, card.top() + 62.0), galley, theme.muted_fg());
            }
            Modal::TagManager { .. } => {}
            Modal::Launcher { .. } => {}
        }

        let (confirm_label, primary, danger) = match &modal {
            Modal::ConfirmDelete { .. } => ("移到回收站", false, true),
            Modal::ConfirmEmptyTrash => ("清空", false, true),
            Modal::TrashManager => ("关闭", false, false),
            Modal::DirectoryBinding => ("关闭", false, false),
            Modal::CustomRoots => ("关闭", false, false),
            Modal::ConfirmClearPreviewCache => ("确认清理", false, true),
            Modal::ConfirmCleanEmptyFolders => ("确认清理", false, true),
            Modal::SaveTemplate { .. } => ("保存", true, false),
            Modal::NewPromptEntry { .. } => ("添加", true, false),
            Modal::NewFavoriteGroup { .. } => ("创建", true, false),
            Modal::ConfirmDeleteFavoriteGroup { .. } => ("删除", false, true),
            Modal::FavoriteGroups { .. } => ("关闭", false, false),
            Modal::CustomRootEditor { .. } => ("保存", true, false),
            Modal::EditTemplate { .. } => ("保存", true, false),
            Modal::ConfirmDeleteTemplate { .. } => ("删除", false, true),
            Modal::ConfirmDeletePromptEntry { .. } => ("删除", false, true),
            Modal::PromptToolLinks { .. } => ("关闭", false, false),
            Modal::ConfirmDeleteRule { .. } => ("删除", false, true),
            Modal::AutoRuleEditor { .. } => ("保存", true, false),
            Modal::BatchMove { .. } => ("确认移动", true, false),
            Modal::BatchDelete { .. } => ("移到回收站", false, true),
            Modal::Export {
                move_files,
                confirm_move,
                ..
            } => {
                if *move_files && *confirm_move {
                    ("确认导出", true, false)
                } else {
                    ("开始导出", true, false)
                }
            }
            Modal::ConfirmOrganize => ("开始整理", true, false),
            Modal::TagManager { .. } => ("关闭", false, false),
            Modal::Launcher { .. } => ("关闭", false, false),
        };
        let button_y = card.bottom() - 52.0;
        let cancel_rect =
            Rect::from_min_size(egui::pos2(right - 196.0, button_y), Vec2::new(84.0, 34.0));
        let confirm_rect =
            Rect::from_min_size(egui::pos2(right - 104.0, button_y), Vec2::new(104.0, 34.0));
        let confirm_enabled = match &modal {
            Modal::BatchMove {
                target_folder,
                error,
                ..
            } => !target_folder.trim().is_empty() && error.is_none(),
            _ => true,
        };
        let cancel_clicked = self.modal_button(ctx, ui, cancel_rect, "取消", false, false);
        let confirm_clicked = self.modal_button_with_id_enabled(
            ctx,
            ui,
            confirm_rect,
            confirm_label,
            primary,
            danger,
            confirm_enabled,
            confirm_label,
        );
        let escape = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        if escape || cancel_clicked {
            self.modal = None;
            return;
        }
        if confirm_clicked {
            self.submit_modal(ctx, modal);
            return;
        }
        self.modal = Some(modal);
    }
}
