use egui::{Align2, Color32, Context, Id, Rect, Sense, Ui, Vec2};

use comfy_core::library::load_favorite_groups;
use comfy_core::prompt_extra::{
    add_custom_prompt_entry, add_prompt_template, load_prompt_templates,
};
use comfy_core::trash::{delete_image, empty_trash};
use comfy_core::types::PromptLibraryEntry;
use comfy_ui::fonts;
use comfy_ui::widgets;

use crate::proto_settings::create_favorite_group;
use crate::{GateScreen, Modal, PrototypeApp};

impl PrototypeApp {
    pub fn reload_prompt_rows(&mut self) {
        let mut entries =
            comfy_core::library::load_prompt_library(&self.data_dir).unwrap_or_default();
        entries.extend(comfy_core::library::load_custom_prompt_entries(
            &self.data_dir,
        ));
        entries.retain(|entry| !entry.text_en.is_empty() || !entry.text_zh.is_empty());
        if entries.is_empty() {
            return;
        }
        self.apply_prompt_library(entries);
    }

    pub fn perform_delete(&mut self, ctx: &Context, rel_path: &str) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        match delete_image(&self.app_paths.app_dir, &self.data_dir, &root, rel_path) {
            Ok(trash_name) => {
                self.all_items.retain(|item| item.rel_path != rel_path);
                self.metadata_details.remove(rel_path);
                self.thumbs.remove(rel_path);
                self.thumb_requests.remove(rel_path);
                self.thumb_failed.remove(rel_path);
                self.metadata_requests.remove(rel_path);
                if self.gate == GateScreen::Lightbox {
                    self.lightbox_items.retain(|item| item.rel_path != rel_path);
                    if self.lightbox_items.is_empty() {
                        self.gate = GateScreen::Gallery;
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

    fn modal_input(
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
        ui.put(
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

    fn modal_button(
        &self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        primary: bool,
        danger: bool,
    ) -> bool {
        let theme = self.theme.clone();
        let response = ui.interact(rect, Id::unique(("modal-btn", label)), Sense::click());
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
            fonts::bold(12.0),
            fg,
        );
        response.clicked()
    }

    pub(crate) fn submit_modal(&mut self, ctx: &Context, modal: Modal) {
        match modal {
            Modal::ConfirmDelete { rel_path, .. } => {
                self.perform_delete(ctx, &rel_path);
            }
            Modal::ConfirmEmptyTrash => {
                match empty_trash(&self.app_paths.app_dir, &self.data_dir) {
                    Ok(removed) => self.set_status(format!("已清空回收站（{removed} 项）")),
                    Err(error) => self.set_status(format!("清空回收站失败：{error}")),
                }
                self.reload_trash();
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
        }
    }

    pub fn draw_modal(&mut self, ctx: &Context, ui: &mut Ui) {
        let Some(mut modal) = self.modal.take() else {
            return;
        };
        let theme = self.theme.clone();
        let full = ui.max_rect();
        ui.painter()
            .rect_filled(full, 0.0, Color32::from_black_alpha(150));
        let card_w = 440.0;
        let card_h = match &modal {
            Modal::ConfirmDelete { .. } => 206.0,
            Modal::ConfirmEmptyTrash => 196.0,
            Modal::SaveTemplate { .. } => 276.0,
            Modal::NewPromptEntry { .. } => 386.0,
            Modal::NewFavoriteGroup { .. } => 236.0,
        };
        let card = Rect::from_center_size(full.center(), Vec2::new(card_w, card_h));
        let painter = ui.painter().with_clip_rect(full);
        widgets::soft_shadow(&painter, card, 18.0, 0.5);
        widgets::fill_rounded(&painter, card, 16.0, theme.card());
        widgets::stroke_rounded(&painter, card, 16.0, theme.border(), 1.0);
        let x = card.left() + 22.0;
        let right = card.right() - 22.0;

        let title = match &modal {
            Modal::ConfirmDelete { .. } => "移到回收站",
            Modal::ConfirmEmptyTrash => "清空回收站",
            Modal::SaveTemplate { .. } => "存为模板",
            Modal::NewPromptEntry { .. } => "新建词条",
            Modal::NewFavoriteGroup { .. } => "新建收藏分组",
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
        }

        let (confirm_label, primary, danger) = match &modal {
            Modal::ConfirmDelete { .. } => ("移到回收站", false, true),
            Modal::ConfirmEmptyTrash => ("清空", false, true),
            Modal::SaveTemplate { .. } => ("保存", true, false),
            Modal::NewPromptEntry { .. } => ("添加", true, false),
            Modal::NewFavoriteGroup { .. } => ("创建", true, false),
        };
        let button_y = card.bottom() - 52.0;
        let cancel_rect =
            Rect::from_min_size(egui::pos2(right - 196.0, button_y), Vec2::new(84.0, 34.0));
        let confirm_rect =
            Rect::from_min_size(egui::pos2(right - 104.0, button_y), Vec2::new(104.0, 34.0));
        let cancel_clicked = self.modal_button(ctx, ui, cancel_rect, "取消", false, false);
        let confirm_clicked =
            self.modal_button(ctx, ui, confirm_rect, confirm_label, primary, danger);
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
