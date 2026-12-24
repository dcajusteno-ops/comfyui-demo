use std::hash::Hash;

use egui::{Align2, Color32, Context, Id, Rect, Sense, Ui, Vec2};

use comfy_core::prompt_extra::{
    add_prompt_template, load_prompt_templates, update_prompt_template, PromptTemplate,
};
use comfy_ui::fonts;
use comfy_ui::theme::Theme;
use comfy_ui::widgets;

use crate::proto_appearance::{appearance_input, appearance_multiline};
use crate::PrototypeApp;

const TYPE_FILTERS: [(&str, &str); 4] = [
    ("all", "全部"),
    ("positive", "正向"),
    ("negative", "反向"),
    ("other", "其他"),
];

fn type_label(kind: &str) -> &'static str {
    match kind.trim() {
        "positive" => "正向",
        "negative" => "反向",
        "other" => "其他",
        "" => "正向",
        _ => "其他",
    }
}

fn strip_type_prefix(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    for label in ["positive", "negative", "正向", "反向"] {
        let Some(head) = trimmed.get(..label.len()) else {
            continue;
        };
        if !head.eq_ignore_ascii_case(label) {
            continue;
        }
        let rest = trimmed[label.len()..].trim_start();
        if let Some(after) = rest.strip_prefix(':').or_else(|| rest.strip_prefix('：')) {
            return Some(after.trim_start());
        }
    }
    None
}

fn normalize_template_content(template: &PromptTemplate) -> String {
    let content = template.content.trim();
    if content.is_empty() || template.kind.trim() != "other" {
        return content.to_owned();
    }
    let mut lines: Vec<String> = content
        .lines()
        .map(|line| {
            strip_type_prefix(line)
                .unwrap_or(line)
                .trim_end()
                .to_owned()
        })
        .collect();
    let mut collapsed: Vec<String> = Vec::with_capacity(lines.len());
    let mut blank_run = 0usize;
    for line in lines.drain(..) {
        if line.trim().is_empty() {
            blank_run += 1;
            if blank_run > 1 {
                continue;
            }
        } else {
            blank_run = 0;
        }
        collapsed.push(line);
    }
    collapsed.join("\n").trim().to_owned()
}

fn text_width(painter: &egui::Painter, text: &str, font: egui::FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
        .x
}

#[allow(clippy::too_many_arguments)]
fn draw_chip(
    ctx: &Context,
    ui: &mut Ui,
    painter: &egui::Painter,
    rect: Rect,
    label: &str,
    active: bool,
    id: impl Hash + std::fmt::Debug,
    theme: &Theme,
) -> bool {
    let response = ui.interact(rect, Id::unique(("tpl-chip", id)), Sense::click());
    if response.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if active {
        theme.secondary()
    } else if response.hovered() {
        theme.accent()
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        widgets::fill_rounded(painter, rect, 6.0, bg);
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        fonts::regular(11.0),
        if active { theme.fg() } else { theme.muted_fg() },
    );
    response.clicked()
}

impl PrototypeApp {
    pub fn open_prompt_template_dialog(&mut self) {
        self.prompt_templates = load_prompt_templates(&self.data_dir);
        self.prompt_template_dialog_open = true;
        self.prompt_template_search.clear();
        self.prompt_template_type_filter = "all".to_owned();
        self.prompt_template_category_filter = "all".to_owned();
        self.prompt_template_form_open = false;
        self.prompt_template_form_editing = None;
        self.prompt_template_form_name.clear();
        self.prompt_template_form_content.clear();
        self.prompt_template_form_kind = "positive".to_owned();
        self.prompt_template_form_category.clear();
        self.prompt_template_form_error = None;
        self.prompt_template_scroll = 0.0;
    }

    pub fn open_prompt_template_dialog_with_content(&mut self, content: &str, kind: &str) {
        self.open_prompt_template_dialog();
        self.prompt_template_form_open = true;
        self.prompt_template_form_editing = None;
        self.prompt_template_form_name.clear();
        self.prompt_template_form_content = content.to_owned();
        self.prompt_template_form_kind = if kind.trim() == "negative" {
            "negative".to_owned()
        } else {
            "positive".to_owned()
        };
        self.prompt_template_form_category.clear();
    }

    fn open_template_create_form(&mut self) {
        self.prompt_template_form_open = true;
        self.prompt_template_form_editing = None;
        self.prompt_template_form_name.clear();
        self.prompt_template_form_content.clear();
        self.prompt_template_form_kind = "positive".to_owned();
        self.prompt_template_form_category.clear();
        self.prompt_template_form_error = None;
    }

    pub(crate) fn open_template_edit_form(&mut self, template: &PromptTemplate) {
        self.prompt_template_form_open = true;
        self.prompt_template_form_editing = Some(template.id.clone());
        self.prompt_template_form_name = template.name.clone();
        self.prompt_template_form_content = template.content.clone();
        self.prompt_template_form_kind = if template.kind.trim().is_empty() {
            "positive".to_owned()
        } else {
            template.kind.clone()
        };
        self.prompt_template_form_category = template.category.clone();
        self.prompt_template_form_error = None;
    }

    fn save_template_form(&mut self) {
        let name = self.prompt_template_form_name.trim().to_owned();
        let content = self.prompt_template_form_content.trim().to_owned();
        if name.is_empty() {
            self.prompt_template_form_error = Some("模板名称不能为空".to_owned());
            return;
        }
        if content.is_empty() {
            self.prompt_template_form_error = Some("提示词内容不能为空".to_owned());
            return;
        }
        let kind = if self.prompt_template_form_kind.trim().is_empty() {
            "positive"
        } else {
            self.prompt_template_form_kind.trim()
        };
        let category = self.prompt_template_form_category.trim().to_owned();
        let editing = self.prompt_template_form_editing.clone();
        let result = if let Some(id) = editing.as_deref() {
            update_prompt_template(&self.data_dir, id, &name, &content, kind, &category, "")
                .map(|_| true)
        } else {
            add_prompt_template(&self.data_dir, &name, &content, kind, &category, "").map(|_| false)
        };
        match result {
            Ok(was_edit) => {
                self.prompt_templates = load_prompt_templates(&self.data_dir);
                self.prompt_template_form_error = None;
                if was_edit {
                    self.prompt_template_form_open = false;
                    self.prompt_template_form_editing = None;
                    self.set_status("模板已更新");
                } else {
                    self.prompt_template_form_name.clear();
                    self.prompt_template_form_content.clear();
                    self.set_status("模板已添加");
                }
            }
            Err(error) => {
                self.prompt_template_form_error = Some(format!("保存失败：{error}"));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn tpl_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        label: &str,
        icon: Option<&str>,
        primary: bool,
        enabled: bool,
        id: impl Hash + std::fmt::Debug,
        theme: &Theme,
    ) -> bool {
        let response = ui.interact(
            rect,
            Id::unique(("tpl-btn", id)),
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
        let (bg, fg, border) = if !enabled {
            (
                theme.secondary().gamma_multiply(0.55),
                theme.muted_fg().gamma_multiply(0.7),
                theme.tokens.input.to_color32().gamma_multiply(0.5),
            )
        } else if primary {
            (
                if hovered {
                    theme.primary().gamma_multiply(0.92)
                } else {
                    theme.primary()
                },
                theme.primary_fg(),
                theme.primary(),
            )
        } else {
            (
                if hovered {
                    theme.accent()
                } else {
                    theme.background()
                },
                theme.fg(),
                theme.tokens.input.to_color32(),
            )
        };
        widgets::fill_rounded(painter, rect, 8.0, bg);
        widgets::stroke_rounded(painter, rect, 8.0, border, 1.0);
        let galley = painter.layout_no_wrap(label.to_owned(), fonts::bold(11.5), fg);
        let icon_w = if icon.is_some() { 16.0 + 6.0 } else { 0.0 };
        let content_w = galley.size().x + icon_w;
        let start_x = rect.center().x - content_w / 2.0;
        if let Some(icon) = icon {
            self.paint_icon(
                ctx,
                painter,
                icon,
                Rect::from_center_size(
                    egui::pos2(start_x + 8.0, rect.center().y),
                    Vec2::splat(14.0),
                ),
                fg,
            );
        }
        painter.galley(
            egui::pos2(start_x + icon_w, rect.center().y - galley.size().y / 2.0),
            galley,
            fg,
        );
        enabled && response.clicked()
    }

    pub fn draw_prompt_template_dialog(&mut self, ctx: &Context, ui: &mut Ui) {
        if !self.prompt_template_dialog_open {
            return;
        }
        if self.modal.is_none() && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            if self.prompt_template_form_open {
                self.prompt_template_form_open = false;
                self.prompt_template_form_error = None;
            } else {
                self.prompt_template_dialog_open = false;
            }
            return;
        }
        let theme = self.theme.clone();
        let full = ctx.content_rect();
        let dialog_w = (full.width() - 80.0).clamp(760.0, 1100.0);
        let max_h = (full.height() - 80.0).max(420.0);
        let dialog_h = (full.height() * 0.74).clamp(420.0, max_h);
        let card = Rect::from_center_size(full.center(), Vec2::new(dialog_w, dialog_h));
        let backdrop = ui.interact(full, Id::unique("prompt-template-backdrop"), Sense::click());
        if backdrop.clicked() {
            let inside = ctx
                .input(|input| input.pointer.interact_pos())
                .map(|pos| card.contains(pos))
                .unwrap_or(false);
            if !inside {
                self.prompt_template_dialog_open = false;
                return;
            }
        }
        ui.interact(card, Id::unique("prompt-template-card"), Sense::click());
        let painter = ui.painter().with_clip_rect(full);
        painter.rect_filled(full, 0.0, Color32::from_black_alpha(150));
        widgets::soft_shadow(&painter, card, 20.0, 0.55);
        widgets::fill_glass_rounded_dim(&painter, card, 16.0, theme.card(), 150.0 / 255.0);
        widgets::stroke_rounded(&painter, card, 16.0, theme.border(), 1.0);

        let pad = 24.0;
        let header_y = card.top() + pad + 10.0;
        self.paint_icon(
            ctx,
            &painter,
            "Bookmark",
            Rect::from_center_size(
                egui::pos2(card.left() + pad + 10.0, header_y),
                Vec2::splat(20.0),
            ),
            theme.fg(),
        );
        painter.text(
            egui::pos2(card.left() + pad + 28.0, header_y),
            Align2::LEFT_CENTER,
            "提示词模板库",
            fonts::bold(18.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(card.left() + pad, header_y + 24.0),
            Align2::LEFT_CENTER,
            "保存、管理和复用你的常用提示词模板",
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        let close_rect = Rect::from_min_size(
            egui::pos2(card.right() - pad - 30.0, card.top() + pad),
            Vec2::splat(30.0),
        );
        let close_response = ui.interact(
            close_rect,
            Id::unique("prompt-template-close"),
            Sense::click(),
        );
        if close_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            widgets::fill_rounded(&painter, close_rect, 8.0, theme.accent());
        }
        self.paint_icon(
            ctx,
            &painter,
            "X",
            Rect::from_center_size(close_rect.center(), Vec2::splat(16.0)),
            theme.muted_fg(),
        );
        if close_response.clicked() {
            self.prompt_template_dialog_open = false;
            return;
        }

        let body = Rect::from_min_max(
            egui::pos2(card.left() + pad, card.top() + pad + 64.0),
            egui::pos2(card.right() - pad, card.bottom() - pad),
        );
        let form_open = self.prompt_template_form_open;
        let form_w = if form_open {
            if body.width() >= 760.0 {
                480.0
            } else {
                body.width()
            }
        } else {
            0.0
        };
        let gap = if form_open && form_w < body.width() {
            16.0
        } else {
            0.0
        };
        let list_rect = Rect::from_min_max(
            body.min,
            egui::pos2(body.right() - form_w - gap, body.bottom()),
        );
        let form_rect = if form_open {
            Some(Rect::from_min_max(
                egui::pos2(list_rect.right() + gap, body.top()),
                body.max,
            ))
        } else {
            None
        };

        if list_rect.width() > 40.0 {
            self.draw_template_list(ctx, ui, &painter, list_rect, &theme);
        }
        if let Some(form_rect) = form_rect {
            self.draw_template_form(ctx, ui, &painter, form_rect, &theme);
        }
    }

    fn draw_template_list(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        theme: &Theme,
    ) {
        widgets::fill_rounded(painter, rect, 12.0, theme.background());
        widgets::stroke_rounded(painter, rect, 12.0, theme.border(), 1.0);
        let pad = 12.0;
        let inner_left = rect.left() + pad;
        let inner_right = rect.right() - pad;
        let inner_w = (inner_right - inner_left).max(40.0);
        let search_rect = Rect::from_min_size(
            egui::pos2(inner_left, rect.top() + pad),
            Vec2::new(inner_w, 32.0),
        );
        appearance_input(
            ui,
            search_rect,
            &mut self.prompt_template_search,
            "搜索模板名称或内容...",
            "prompt-template-search",
            theme,
            None,
        );

        let mut filter_y = search_rect.bottom() + 8.0;
        let mut next_type_filter = self.prompt_template_type_filter.clone();
        let mut x = inner_left;
        for (key, label) in TYPE_FILTERS {
            let w = text_width(painter, label, fonts::regular(11.0)) + 16.0;
            if x > inner_left && x + w > inner_right {
                x = inner_left;
                filter_y += 26.0;
            }
            let chip = Rect::from_min_size(egui::pos2(x, filter_y), Vec2::new(w, 22.0));
            if draw_chip(
                ctx,
                ui,
                painter,
                chip,
                label,
                next_type_filter == key,
                ("type", key),
                theme,
            ) {
                next_type_filter = key.to_owned();
            }
            x += w + 4.0;
        }
        filter_y += 26.0;
        self.prompt_template_type_filter = next_type_filter;

        let mut categories: Vec<String> = self
            .prompt_templates
            .iter()
            .map(|template| template.category.trim().to_owned())
            .filter(|category| !category.is_empty())
            .collect();
        categories.sort();
        categories.dedup();
        if !categories.is_empty() {
            let mut next_category_filter = self.prompt_template_category_filter.clone();
            if next_category_filter != "all" && !categories.contains(&next_category_filter) {
                next_category_filter = "all".to_owned();
            }
            let mut x = inner_left;
            let all_label = "全部分类";
            let all_w = text_width(painter, all_label, fonts::regular(11.0)) + 16.0;
            let all_rect = Rect::from_min_size(egui::pos2(x, filter_y), Vec2::new(all_w, 22.0));
            if draw_chip(
                ctx,
                ui,
                painter,
                all_rect,
                all_label,
                next_category_filter == "all",
                ("category", "all"),
                theme,
            ) {
                next_category_filter = "all".to_owned();
            }
            x += all_w + 4.0;
            for category in &categories {
                let w = text_width(painter, category, fonts::regular(11.0)) + 16.0;
                if x > inner_left && x + w > inner_right {
                    x = inner_left;
                    filter_y += 26.0;
                }
                let chip = Rect::from_min_size(egui::pos2(x, filter_y), Vec2::new(w, 22.0));
                if draw_chip(
                    ctx,
                    ui,
                    painter,
                    chip,
                    category,
                    next_category_filter == *category,
                    ("category", category.as_str()),
                    theme,
                ) {
                    next_category_filter = category.clone();
                }
                x += w + 4.0;
            }
            filter_y += 26.0;
            self.prompt_template_category_filter = next_category_filter;
        }

        let add_h = 36.0;
        let add_rect = Rect::from_min_size(
            egui::pos2(inner_left, rect.bottom() - pad - add_h),
            Vec2::new(inner_w, add_h),
        );
        let list_body = Rect::from_min_max(
            egui::pos2(inner_left, filter_y + 4.0),
            egui::pos2(inner_right, add_rect.top() - 8.0),
        );

        let query = self.prompt_template_search.trim().to_lowercase();
        let type_filter = self.prompt_template_type_filter.clone();
        let category_filter = self.prompt_template_category_filter.clone();
        let filtered: Vec<PromptTemplate> = self
            .prompt_templates
            .iter()
            .filter(|template| {
                if type_filter != "all" && template.kind.trim() != type_filter {
                    return false;
                }
                if category_filter != "all" && template.category.trim() != category_filter {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                template.name.to_lowercase().contains(&query)
                    || template.content.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();

        let row_h = 78.0;
        let row_gap = 8.0;
        let content_h = filtered.len() as f32 * (row_h + row_gap) + 8.0;
        let max_scroll = (content_h - list_body.height()).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if list_body.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.prompt_template_scroll =
                        (self.prompt_template_scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        self.prompt_template_scroll = self.prompt_template_scroll.clamp(0.0, max_scroll);

        let list_painter = ui.painter().with_clip_rect(list_body);
        if filtered.is_empty() {
            let center = list_body.center();
            self.paint_icon(
                ctx,
                &list_painter,
                "Bookmark",
                Rect::from_center_size(egui::pos2(center.x, center.y - 24.0), Vec2::splat(36.0)),
                theme.muted_fg().gamma_multiply(0.75),
            );
            list_painter.text(
                egui::pos2(center.x, center.y + 16.0),
                Align2::CENTER_CENTER,
                if self.prompt_templates.is_empty() {
                    "暂无模板"
                } else {
                    "没有匹配的模板"
                },
                fonts::regular(12.5),
                theme.muted_fg(),
            );
        }

        let mut row_action: Option<(usize, u8)> = None;
        for (index, template) in filtered.iter().enumerate() {
            let row_rect = Rect::from_min_size(
                egui::pos2(
                    list_body.left(),
                    list_body.top() + 4.0 + index as f32 * (row_h + row_gap)
                        - self.prompt_template_scroll,
                ),
                Vec2::new(list_body.width(), row_h),
            );
            if row_rect.bottom() < list_body.top() - 4.0
                || row_rect.top() > list_body.bottom() + 4.0
            {
                continue;
            }
            let row_response = ui.interact(
                row_rect,
                Id::unique(("tpl-row", template.id.as_str())),
                Sense::hover(),
            );
            let hovered = row_response.hovered();
            widgets::fill_rounded(
                &list_painter,
                row_rect,
                8.0,
                if hovered {
                    theme.accent()
                } else {
                    theme.card()
                },
            );
            widgets::stroke_rounded(&list_painter, row_rect, 8.0, theme.border(), 1.0);

            let actions_w = 96.0;
            let text_w = (row_rect.width() - 24.0 - actions_w).max(80.0);
            let type_text = type_label(&template.kind);
            let type_w = text_width(&list_painter, type_text, fonts::regular(10.5)) + 12.0;
            let category = template.category.trim();
            let category_w = if category.is_empty() {
                0.0
            } else {
                text_width(&list_painter, category, fonts::regular(10.5)) + 12.0
            };
            let name_max = (text_w - type_w - category_w - 16.0).max(48.0);
            let name_galley = widgets::single_line(
                &list_painter,
                &template.name,
                fonts::bold(13.0),
                theme.fg(),
                name_max,
            );
            let name_y = row_rect.top() + 10.0;
            list_painter.galley(
                egui::pos2(row_rect.left() + 12.0, name_y),
                name_galley.clone(),
                theme.fg(),
            );
            let mut badge_x = row_rect.left() + 12.0 + name_galley.size().x + 8.0;
            let badge_y = name_y + 1.0;
            let badge_h = 18.0;
            let type_rect =
                Rect::from_min_size(egui::pos2(badge_x, badge_y), Vec2::new(type_w, badge_h));
            widgets::fill_rounded(&list_painter, type_rect, 5.0, theme.secondary());
            list_painter.text(
                type_rect.center(),
                Align2::CENTER_CENTER,
                type_text,
                fonts::regular(10.5),
                theme.muted_fg(),
            );
            badge_x += type_w + 6.0;
            if !category.is_empty() {
                let cat_rect = Rect::from_min_size(
                    egui::pos2(badge_x, badge_y),
                    Vec2::new(category_w, badge_h),
                );
                widgets::stroke_rounded(&list_painter, cat_rect, 5.0, theme.border(), 1.0);
                list_painter.text(
                    cat_rect.center(),
                    Align2::CENTER_CENTER,
                    category,
                    fonts::regular(10.5),
                    theme.muted_fg(),
                );
            }
            let preview = normalize_template_content(template);
            let preview_galley = widgets::wrapped(
                &list_painter,
                &preview,
                fonts::regular(11.5),
                theme.muted_fg(),
                text_w,
                2,
            );
            list_painter.galley(
                egui::pos2(row_rect.left() + 12.0, row_rect.top() + 36.0),
                preview_galley,
                theme.muted_fg(),
            );

            let action_icons = ["Copy", "Edit2", "Trash2"];
            for (action_index, icon) in action_icons.iter().enumerate() {
                let button_center = egui::pos2(
                    row_rect.right() - 18.0 - (2 - action_index) as f32 * 28.0,
                    row_rect.top() + 24.0,
                );
                let button_rect = Rect::from_center_size(button_center, Vec2::splat(24.0));
                let response = ui.interact(
                    button_rect,
                    Id::unique(("tpl-action", template.id.as_str(), action_index)),
                    Sense::click(),
                );
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    widgets::fill_rounded(&list_painter, button_rect, 6.0, theme.secondary());
                }
                let color = if *icon == "Trash2" {
                    Color32::from_rgb(248, 113, 113)
                } else if *icon == "Copy" {
                    theme.primary()
                } else {
                    theme.muted_fg()
                };
                self.paint_icon(
                    ctx,
                    &list_painter,
                    icon,
                    Rect::from_center_size(button_center, Vec2::splat(14.0)),
                    color,
                );
                if response.clicked() {
                    row_action = Some((index, action_index as u8));
                }
            }
        }
        if let Some((index, action)) = row_action {
            if let Some(template) = filtered.get(index).cloned() {
                match action {
                    0 => {
                        ctx.copy_text(normalize_template_content(&template));
                        self.set_status("已复制到剪贴板");
                    }
                    1 => self.open_template_edit_form(&template),
                    2 => {
                        self.modal = Some(crate::Modal::ConfirmDeleteTemplate {
                            id: template.id,
                            name: template.name,
                        });
                    }
                    _ => {}
                }
            }
        }

        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(list_body.right() - 4.0, list_body.top() + 4.0),
                Vec2::new(4.0, list_body.height() - 8.0),
            );
            widgets::fill_rounded(painter, track, 2.0, theme.muted().gamma_multiply(0.35));
            let thumb_h = widgets::scrollbar_thumb_height(
                track.height(),
                list_body.height(),
                content_h,
                24.0,
            );
            let thumb_y = track.top()
                + (track.height() - thumb_h)
                    * (self.prompt_template_scroll / max_scroll).clamp(0.0, 1.0);
            widgets::fill_rounded(
                painter,
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(4.0, thumb_h)),
                2.0,
                theme.muted_fg().gamma_multiply(0.6),
            );
        }

        if self.tpl_button(
            ctx,
            ui,
            painter,
            add_rect,
            "添加模板",
            Some("Plus"),
            false,
            true,
            "add-template",
            theme,
        ) {
            self.open_template_create_form();
        }
    }

    fn draw_template_form(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        theme: &Theme,
    ) {
        widgets::fill_rounded(painter, rect, 12.0, theme.background());
        widgets::stroke_rounded(painter, rect, 12.0, theme.border(), 1.0);
        let pad = 16.0;
        let left = rect.left() + pad;
        let right = rect.right() - pad;
        let width = (right - left).max(80.0);
        let editing = self.prompt_template_form_editing.is_some();
        painter.text(
            egui::pos2(left, rect.top() + 22.0),
            Align2::LEFT_CENTER,
            if editing {
                "编辑模板"
            } else {
                "添加新模板"
            },
            fonts::bold(14.0),
            theme.fg(),
        );
        let close_rect = Rect::from_min_size(
            egui::pos2(right - 26.0, rect.top() + 8.0),
            Vec2::splat(26.0),
        );
        let close_response = ui.interact(close_rect, Id::unique("tpl-form-close"), Sense::click());
        if close_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            widgets::fill_rounded(painter, close_rect, 6.0, theme.accent());
        }
        self.paint_icon(
            ctx,
            painter,
            "X",
            Rect::from_center_size(close_rect.center(), Vec2::splat(14.0)),
            theme.muted_fg(),
        );
        if close_response.clicked() {
            self.prompt_template_form_open = false;
            self.prompt_template_form_error = None;
            return;
        }

        let footer_h = 40.0;
        let error_h = if self.prompt_template_form_error.is_some() {
            20.0
        } else {
            0.0
        };
        let fixed_h = 44.0
            + 16.0
            + 34.0
            + 12.0
            + 16.0
            + 12.0
            + 16.0
            + 30.0
            + 12.0
            + 16.0
            + 34.0
            + error_h
            + footer_h
            + 16.0;
        let content_h = (rect.height() - fixed_h).clamp(96.0, 320.0);
        let mut y = rect.top() + 44.0;

        painter.text(
            egui::pos2(left, y + 8.0),
            Align2::LEFT_CENTER,
            "模板名称",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let name_rect = Rect::from_min_size(egui::pos2(left, y + 16.0), Vec2::new(width, 34.0));
        appearance_input(
            ui,
            name_rect,
            &mut self.prompt_template_form_name,
            "例如：高质量人物",
            "prompt-template-form-name",
            theme,
            None,
        );
        y += 16.0 + 34.0 + 12.0;

        painter.text(
            egui::pos2(left, y + 8.0),
            Align2::LEFT_CENTER,
            "提示词内容",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let content_rect =
            Rect::from_min_size(egui::pos2(left, y + 16.0), Vec2::new(width, content_h));
        appearance_multiline(
            ui,
            content_rect,
            &mut self.prompt_template_form_content,
            "输入提示词内容...",
            "prompt-template-form-content",
            theme,
            None,
        );
        y += 16.0 + content_h + 12.0;

        painter.text(
            egui::pos2(left, y + 8.0),
            Align2::LEFT_CENTER,
            "类型",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let mut type_x = left;
        let mut next_kind = self.prompt_template_form_kind.clone();
        for (key, label) in TYPE_FILTERS.iter().skip(1) {
            let w = text_width(painter, label, fonts::regular(11.5)) + 20.0;
            let chip = Rect::from_min_size(egui::pos2(type_x, y + 16.0), Vec2::new(w, 28.0));
            if draw_chip(
                ctx,
                ui,
                painter,
                chip,
                label,
                next_kind == *key,
                ("form-type", *key),
                theme,
            ) {
                next_kind = (*key).to_owned();
            }
            type_x += w + 6.0;
        }
        self.prompt_template_form_kind = next_kind;
        y += 16.0 + 30.0 + 12.0;

        painter.text(
            egui::pos2(left, y + 8.0),
            Align2::LEFT_CENTER,
            "分类（可选）",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let category_rect = Rect::from_min_size(egui::pos2(left, y + 16.0), Vec2::new(width, 34.0));
        appearance_input(
            ui,
            category_rect,
            &mut self.prompt_template_form_category,
            "例如：人物、画风、质量词",
            "prompt-template-form-category",
            theme,
            None,
        );
        y += 16.0 + 34.0 + 8.0;

        if let Some(error) = self.prompt_template_form_error.clone() {
            painter.text(
                egui::pos2(left, y + 8.0),
                Align2::LEFT_CENTER,
                error,
                fonts::regular(11.0),
                Color32::from_rgb(248, 113, 113),
            );
        }

        let footer_y = rect.bottom() - pad - 32.0;
        let save_w = 92.0;
        let cancel_w = 72.0;
        let save_rect = Rect::from_min_size(
            egui::pos2(right - save_w, footer_y),
            Vec2::new(save_w, 32.0),
        );
        let cancel_rect = Rect::from_min_size(
            egui::pos2(save_rect.left() - 8.0 - cancel_w, footer_y),
            Vec2::new(cancel_w, 32.0),
        );
        if self.tpl_button(
            ctx,
            ui,
            painter,
            cancel_rect,
            "取消",
            None,
            false,
            true,
            "tpl-form-cancel",
            theme,
        ) {
            self.prompt_template_form_open = false;
            self.prompt_template_form_error = None;
        }
        if self.tpl_button(
            ctx,
            ui,
            painter,
            save_rect,
            if editing { "更新" } else { "保存" },
            Some("Save"),
            true,
            true,
            "tpl-form-save",
            theme,
        ) {
            self.save_template_form();
        }
    }
}
