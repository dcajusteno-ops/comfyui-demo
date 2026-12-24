use std::collections::BTreeMap;

use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::prompt_extra::PromptTemplate;
use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::{PromptEditorTab, PrototypeApp};

#[derive(Debug, Clone)]
pub struct PromptRow {
    pub en: String,
    pub zh: String,
    pub category: String,
}

const DEMO_ENTRIES: &[(&str, &str, &str)] = &[
    (
        "masterpiece, best quality, very aesthetic, absurdres",
        "杰作，最佳画质，高美学，超高分辨率",
        "画风技法",
    ),
    (
        "1girl, solo, long hair, silver hair, blue eyes, looking at viewer",
        "1 女孩，单人，长发，银发，蓝瞳，看向观众",
        "人物角色",
    ),
    (
        "night sky, city lights, cinematic lighting, detailed background",
        "夜空，城市灯光，电影感打光，精细背景",
        "场景氛围",
    ),
    (
        "school uniform, pleated skirt, ribbon, white shirt",
        "校服，百褶裙，丝带，白衬衫",
        "服装",
    ),
    (
        "cherry blossoms, petals falling, wind, spring",
        "樱花，花瓣飘落，风，春天",
        "自然与生物",
    ),
    (
        "dynamic pose, arm up, floating hair, motion blur",
        "动态姿势，抬手，飘动的头发，动态模糊",
        "动作姿态",
    ),
    (
        "depth of field, bokeh, soft focus, film grain",
        "景深，散景，柔焦，胶片颗粒",
        "画风技法",
    ),
    (
        "watercolor, painterly, traditional media, pastel tones",
        "水彩，绘画感，传统媒介，柔和色调",
        "画风技法",
    ),
    (
        "detailed eyes, delicate features, blush, gentle smile",
        "精细的眼睛，精致五官，脸红，温柔微笑",
        "人物角色",
    ),
];

pub fn demo_templates() -> Vec<PromptTemplate> {
    TEMPLATES
        .iter()
        .enumerate()
        .map(|(index, (name, content))| PromptTemplate {
            id: format!("demo-template-{index}"),
            name: (*name).to_owned(),
            content: (*content).to_owned(),
            kind: "positive".to_owned(),
            category: "内置".to_owned(),
            source_path: String::new(),
            created_at: String::new(),
        })
        .collect()
}

pub fn demo_prompt_rows() -> Vec<PromptRow> {
    DEMO_ENTRIES
        .iter()
        .map(|(en, zh, category)| PromptRow {
            en: (*en).to_owned(),
            zh: (*zh).to_owned(),
            category: (*category).to_owned(),
        })
        .collect()
}

const TEMPLATES: &[(&str, &str)] = &[
    (
        "夜景人像",
        "masterpiece, best quality, 1girl, city lights, night, cinematic lighting",
    ),
    (
        "自然风景",
        "best quality, scenic, mountain lake, sunrise, mist, soft light",
    ),
    (
        "赛博朋克",
        "masterpiece, neon city, rain, reflections, cyberpunk, dynamic pose",
    ),
];

const PAGE_SIZE: usize = 12;

struct ButtonStyle {
    bg: Color32,
    fg: Color32,
    stroke: Option<Color32>,
}

fn format_count(value: usize) -> String {
    let text = value.to_string();
    let mut out = String::with_capacity(text.len() + 3);
    let length = text.len();
    for (index, ch) in text.chars().enumerate() {
        if index > 0 && (length - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

impl PrototypeApp {
    fn pill_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        style: ButtonStyle,
        id: impl std::hash::Hash + std::fmt::Debug,
    ) -> bool {
        let response = ui.interact(rect, Id::unique(("pill-btn", id)), Sense::click());
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let painter = ui.painter().clone();
        widgets::fill_rounded(&painter, rect, 10.0, style.bg);
        if let Some(stroke) = style.stroke {
            widgets::stroke_rounded(&painter, rect, 10.0, stroke, 1.0);
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            fonts::bold(12.0),
            style.fg,
        );
        response.clicked()
    }

    fn refresh_prompt_filter(&mut self) {
        let key = format!(
            "{}|{}|{}",
            self.search_query,
            self.prompt_category.as_deref().unwrap_or(""),
            self.prompt_rows.len()
        );
        if key == self.prompt_filter_key {
            return;
        }
        self.prompt_filter_key = key;
        let query = self.search_query.trim().to_lowercase();
        let tokens: Vec<&str> = query.split_whitespace().collect();
        let mut filtered = Vec::new();
        for (index, row) in self.prompt_rows.iter().enumerate() {
            if let Some(category) = &self.prompt_category {
                if &row.category != category {
                    continue;
                }
            }
            if !tokens.is_empty() {
                let haystack = format!("{} {} {}", row.en, row.zh, row.category).to_lowercase();
                if !tokens.iter().all(|token| haystack.contains(token)) {
                    continue;
                }
            }
            filtered.push(index);
        }
        self.prompt_filtered = filtered;
        self.prompt_page = 0;
        self.prompt_selected = 0;
    }

    pub fn draw_prompt(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        if !self.demo_mode && !self.prompt_loaded && !self.prompt_requested {
            self.load_prompt_library();
            ctx.request_repaint();
        }
        let theme = self.theme.clone();
        let bg_painter = ui.painter().with_clip_rect(area);
        if !theme.has_wallpaper {
            bg_painter.rect_filled(area, 0.0, theme.background());
        }

        let sidebar_rect =
            Rect::from_min_size(area.min, Vec2::new(self.sidebar_width(), area.height()));
        let main_rect = Rect::from_min_max(egui::pos2(sidebar_rect.right(), area.top()), area.max);
        self.draw_sidebar(ctx, ui, sidebar_rect, "提示词助手");

        self.refresh_prompt_filter();

        let painter = ui.painter().with_clip_rect(main_rect);
        let pad = 24.0;
        let left = main_rect.left() + pad;
        let right = main_rect.right() - pad;

        // header
        painter.text(
            egui::pos2(left, main_rect.top() + 22.0),
            Align2::LEFT_TOP,
            "提示词助手",
            fonts::bold(22.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left, main_rect.top() + 54.0),
            Align2::LEFT_TOP,
            if self.prompt_requested && !self.prompt_loaded {
                "正在加载词库…".to_owned()
            } else {
                format!(
                    "词库 {} 条 · {} · 模板 {} 个",
                    format_count(self.prompt_rows.len()),
                    if self.prompt_real {
                        "本地提示词库"
                    } else {
                        "内置演示词条"
                    },
                    self.prompt_templates.len()
                )
            },
            fonts::regular(12.0),
            theme.muted_fg(),
        );

        let new_btn_rect = Rect::from_min_size(
            egui::pos2(right - 92.0, main_rect.top() + 24.0),
            Vec2::new(92.0, 34.0),
        );
        let import_btn_rect = Rect::from_min_size(
            egui::pos2(new_btn_rect.left() - 8.0 - 92.0, main_rect.top() + 24.0),
            Vec2::new(92.0, 34.0),
        );
        if self.pill_button(
            ctx,
            ui,
            import_btn_rect,
            "导入词库",
            ButtonStyle {
                bg: theme.secondary(),
                fg: theme.fg(),
                stroke: Some(theme.tokens.input.to_color32()),
            },
            "prompt-import",
        ) {
            if let Some(path) =
                comfy_platform::pick_file("选择提示词库文件", &["txt", "csv", "json"])
            {
                match comfy_core::prompt_extra::import_prompt_entries_from_path(
                    &self.data_dir,
                    &path,
                ) {
                    Ok(count) => {
                        self.reload_prompt_rows();
                        self.set_status(format!("已导入 {count} 条词条"));
                    }
                    Err(error) => self.set_status(format!("导入失败：{error}")),
                }
            }
        }
        if self.pill_button(
            ctx,
            ui,
            new_btn_rect,
            "新建词条",
            ButtonStyle {
                bg: theme.primary(),
                fg: theme.primary_fg(),
                stroke: None,
            },
            "prompt-new",
        ) {
            self.modal = Some(crate::Modal::NewPromptEntry {
                en: String::new(),
                zh: String::new(),
                category: "我的词条".to_owned(),
                error: None,
            });
        }

        // three panes
        let content_top = main_rect.top() + 88.0;
        let content_bottom = main_rect.bottom() - 20.0;
        let gap = 16.0;
        let left_w = 216.0;
        let right_w = 400.0;
        let middle_w = (main_rect.width() - pad * 2.0 - left_w - right_w - gap * 2.0).max(300.0);

        let left_pane = Rect::from_min_size(
            egui::pos2(left, content_top),
            Vec2::new(left_w, content_bottom - content_top),
        );
        let middle_pane = Rect::from_min_size(
            egui::pos2(left_pane.right() + gap, content_top),
            Vec2::new(middle_w, content_bottom - content_top),
        );
        let right_pane = Rect::from_min_size(
            egui::pos2(middle_pane.right() + gap, content_top),
            Vec2::new(right_w, content_bottom - content_top),
        );

        for pane in [left_pane, middle_pane, right_pane] {
            widgets::fill_rounded(&painter, pane, tokens::RADIUS_XL, theme.card());
            widgets::stroke_rounded(&painter, pane, tokens::RADIUS_XL, theme.border(), 1.0);
        }

        // ---- left pane: categories ----
        painter.text(
            egui::pos2(left_pane.left() + 16.0, left_pane.top() + 22.0),
            Align2::LEFT_CENTER,
            "词库分类",
            fonts::bold(12.5),
            theme.muted_fg(),
        );
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for row in &self.prompt_rows {
            *counts.entry(row.category.clone()).or_insert(0) += 1;
        }
        let mut categories: Vec<(String, usize)> = counts.into_iter().collect();
        categories.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        let mut category_rows: Vec<(Option<String>, String, String)> = vec![(
            None,
            "全部词条".to_owned(),
            format_count(self.prompt_rows.len()),
        )];
        for (name, count) in categories {
            category_rows.push((Some(name.clone()), name, format_count(count)));
        }
        let max_rows = ((left_pane.bottom() - 12.0 - (left_pane.top() + 44.0)) / 34.0)
            .floor()
            .max(1.0) as usize;
        let mut row_y = left_pane.top() + 44.0;
        for (index, (category, name, count)) in category_rows.into_iter().take(max_rows).enumerate()
        {
            let row = Rect::from_min_size(
                egui::pos2(left_pane.left() + 8.0, row_y),
                Vec2::new(left_pane.width() - 16.0, 32.0),
            );
            let response = ui.interact(row, Id::unique(("prompt-cat", index)), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let active = self.prompt_category == category;
            if active {
                widgets::fill_rounded(&painter, row, 8.0, theme.accent());
            } else if response.hovered() {
                widgets::fill_rounded(&painter, row, 8.0, theme.accent().gamma_multiply(0.55));
            }
            let name_galley = widgets::single_line(
                &painter,
                &name,
                if active {
                    fonts::bold(12.5)
                } else {
                    fonts::regular(12.5)
                },
                if active { theme.fg() } else { theme.muted_fg() },
                row.width() - 66.0,
            );
            painter.galley(
                egui::pos2(
                    row.left() + 10.0,
                    row.center().y - name_galley.size().y / 2.0,
                ),
                name_galley,
                if active { theme.fg() } else { theme.muted_fg() },
            );
            painter.text(
                egui::pos2(row.right() - 8.0, row.center().y),
                Align2::RIGHT_CENTER,
                &count,
                fonts::mono(10.5),
                theme.muted_fg(),
            );
            if response.clicked() {
                self.prompt_category = category;
                self.prompt_filter_key.clear();
                self.prompt_page = 0;
                self.prompt_selected = 0;
            }
            row_y += 34.0;
        }

        // ---- middle pane: entries ----
        let m_left = middle_pane.left() + 16.0;
        let m_right = middle_pane.right() - 16.0;
        let title = self
            .prompt_category
            .clone()
            .unwrap_or_else(|| "全部词条".to_owned());
        painter.text(
            egui::pos2(m_left, middle_pane.top() + 22.0),
            Align2::LEFT_CENTER,
            &title,
            fonts::bold(14.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(m_left + 76.0, middle_pane.top() + 23.0),
            Align2::LEFT_CENTER,
            format_count(self.prompt_filtered.len()),
            fonts::mono(11.0),
            theme.muted_fg(),
        );
        let sort_label_rect = Rect::from_min_size(
            egui::pos2(m_right - 82.0, middle_pane.top() + 10.0),
            Vec2::new(82.0, 26.0),
        );
        widgets::fill_rounded(&painter, sort_label_rect, 8.0, theme.secondary());
        widgets::stroke_rounded(
            &painter,
            sort_label_rect,
            8.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        painter.text(
            egui::pos2(sort_label_rect.left() + 10.0, sort_label_rect.center().y),
            Align2::LEFT_CENTER,
            "默认排序",
            fonts::regular(11.5),
            theme.fg(),
        );
        self.paint_icon(
            ctx,
            &painter,
            "ChevronDown",
            Rect::from_center_size(
                egui::pos2(sort_label_rect.right() - 14.0, sort_label_rect.center().y),
                Vec2::splat(12.0),
            ),
            theme.muted_fg(),
        );

        let list_search_rect = Rect::from_min_size(
            egui::pos2(m_left, middle_pane.top() + 42.0),
            Vec2::new(m_right - m_left, 34.0),
        );
        self.search_box(
            ctx,
            ui,
            list_search_rect,
            "搜索词条（英文 / 中文 / 分类）",
            "prompt-search",
        );
        // apply search edits made this frame before computing rows
        self.refresh_prompt_filter();

        let rows_top = middle_pane.top() + 88.0;
        let footer_h = 42.0;
        let rows_bottom = middle_pane.bottom() - footer_h;
        let visible_rows = ((rows_bottom - rows_top) / 66.0).floor().max(1.0) as usize;
        let total_filtered = self.prompt_filtered.len();
        let page_count = total_filtered.div_ceil(PAGE_SIZE).max(1);
        if self.prompt_page >= page_count {
            self.prompt_page = page_count - 1;
        }
        let page_indices: Vec<usize> = self
            .prompt_filtered
            .iter()
            .skip(self.prompt_page * PAGE_SIZE)
            .take(PAGE_SIZE)
            .cloned()
            .collect();

        if page_indices.is_empty() {
            painter.text(
                egui::pos2(middle_pane.center().x, middle_pane.top() + 180.0),
                Align2::CENTER_CENTER,
                "没有匹配的词条",
                fonts::regular(12.5),
                theme.muted_fg(),
            );
        }

        for (row_position, entry_index) in page_indices.iter().enumerate().take(visible_rows) {
            let entry = self.prompt_rows[*entry_index].clone();
            let row = Rect::from_min_size(
                egui::pos2(m_left - 6.0, rows_top + row_position as f32 * 66.0),
                Vec2::new(m_right - m_left + 12.0, 62.0),
            );
            let row_id = Id::unique(("prompt-entry", *entry_index));
            let response = ui.interact(row, row_id, Sense::click());
            let hovered = response.hovered();
            if hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let selected = *entry_index == self.prompt_selected;
            if selected {
                widgets::fill_rounded(&painter, row, 10.0, theme.accent());
                widgets::fill_rounded(
                    &painter,
                    Rect::from_min_size(row.min, Vec2::new(3.0, row.height())),
                    2.0,
                    theme.primary(),
                );
            } else if hovered {
                widgets::fill_rounded(&painter, row, 10.0, theme.accent().gamma_multiply(0.5));
            }
            let text_w = row.width() - 92.0;
            let galley = widgets::wrapped(
                &painter,
                &entry.en,
                if selected {
                    fonts::bold(12.5)
                } else {
                    fonts::regular(12.5)
                },
                theme.fg(),
                text_w,
                2,
            );
            painter.galley(
                egui::pos2(row.left() + 10.0, row.top() + 10.0),
                galley,
                theme.fg(),
            );
            if !entry.zh.is_empty() {
                let zh = widgets::single_line(
                    &painter,
                    &entry.zh,
                    fonts::regular(11.0),
                    theme.muted_fg(),
                    text_w,
                );
                painter.galley(
                    egui::pos2(row.left() + 10.0, row.bottom() - 22.0),
                    zh,
                    theme.muted_fg(),
                );
            }

            // right meta: star + category badge
            let star_center = egui::pos2(row.right() - 20.0, row.top() + 20.0);
            self.paint_icon(
                ctx,
                &painter,
                "Star",
                Rect::from_center_size(star_center, Vec2::splat(14.0)),
                theme.muted_fg(),
            );
            let badge_rect = Rect::from_min_size(
                egui::pos2(row.right() - 78.0, row.bottom() - 30.0),
                Vec2::new(64.0, 18.0),
            );
            widgets::fill_rounded(&painter, badge_rect, 6.0, theme.muted());
            let badge_galley = widgets::single_line(
                &painter,
                &entry.category,
                fonts::regular(10.0),
                theme.fg().gamma_multiply(0.72),
                badge_rect.width() - 8.0,
            );
            painter.galley(
                egui::pos2(
                    badge_rect.center().x - badge_galley.size().x / 2.0,
                    badge_rect.center().y - badge_galley.size().y / 2.0,
                ),
                badge_galley,
                theme.fg().gamma_multiply(0.72),
            );

            if response.clicked() {
                self.prompt_selected = *entry_index;
                let target = match self.prompt_editor {
                    PromptEditorTab::Positive => &mut self.prompt_positive,
                    PromptEditorTab::Negative => &mut self.prompt_negative,
                };
                if !target.trim().is_empty() && !target.trim_end().ends_with(',') {
                    target.push(',');
                }
                if !target.is_empty() && !target.ends_with(' ') {
                    target.push(' ');
                }
                target.push_str(&entry.en);
            }
        }

        // middle footer (pagination)
        painter.line_segment(
            [
                egui::pos2(middle_pane.left() + 1.0, rows_bottom),
                egui::pos2(middle_pane.right() - 1.0, rows_bottom),
            ],
            Stroke::new(1.0, theme.border()),
        );
        let footer_center_y = rows_bottom + footer_h / 2.0;
        painter.text(
            egui::pos2(m_left, footer_center_y),
            Align2::LEFT_CENTER,
            format!(
                "第 {} / {} 页 · 每页 {PAGE_SIZE} 条",
                self.prompt_page + 1,
                page_count
            ),
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let prev_rect = Rect::from_center_size(
            egui::pos2(m_right - 76.0, footer_center_y),
            Vec2::splat(28.0),
        );
        let next_rect = Rect::from_center_size(
            egui::pos2(m_right - 14.0, footer_center_y),
            Vec2::splat(28.0),
        );
        let mut page_delta: isize = 0;
        for (rect, icon, id) in [
            (prev_rect, "ChevronLeft", "page-prev"),
            (next_rect, "ChevronRight", "page-next"),
        ] {
            let response = ui.interact(rect, Id::unique(id), Sense::click());
            widgets::fill_rounded(&painter, rect, 8.0, theme.secondary());
            if response.hovered() {
                widgets::stroke_rounded(&painter, rect, 8.0, theme.control_border(), 1.0);
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            self.paint_icon(
                ctx,
                &painter,
                icon,
                Rect::from_center_size(rect.center(), Vec2::splat(14.0)),
                theme.fg(),
            );
            if response.clicked() {
                if icon == "ChevronLeft" {
                    page_delta = -1;
                } else {
                    page_delta = 1;
                }
            }
        }
        if page_delta < 0 && self.prompt_page > 0 {
            self.prompt_page -= 1;
        }
        if page_delta > 0 && self.prompt_page + 1 < page_count {
            self.prompt_page += 1;
        }

        // ---- right pane: editor ----
        let r_left = right_pane.left() + 16.0;
        let r_right = right_pane.right() - 16.0;
        painter.text(
            egui::pos2(r_left, right_pane.top() + 22.0),
            Align2::LEFT_CENTER,
            "提示词编辑器",
            fonts::bold(14.0),
            theme.fg(),
        );
        // segmented tabs
        let tab_w = 52.0;
        let tab_h = 26.0;
        for (tab_index, (tab, label)) in [
            (PromptEditorTab::Positive, "正向"),
            (PromptEditorTab::Negative, "反向"),
        ]
        .into_iter()
        .enumerate()
        {
            let tab_rect = Rect::from_min_size(
                egui::pos2(
                    r_right - (2 - tab_index) as f32 * (tab_w + 4.0) + 4.0,
                    right_pane.top() + 10.0,
                ),
                Vec2::new(tab_w, tab_h),
            );
            let response = ui.interact(
                tab_rect,
                Id::unique(("editor-tab", tab_index)),
                Sense::click(),
            );
            if response.clicked() {
                self.prompt_editor = tab;
            }
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let active = self.prompt_editor == tab;
            if active {
                widgets::fill_rounded(&painter, tab_rect, 8.0, theme.primary());
            } else {
                widgets::fill_rounded(&painter, tab_rect, 8.0, theme.secondary());
            }
            painter.text(
                tab_rect.center(),
                Align2::CENTER_CENTER,
                label,
                fonts::regular(11.5),
                if active {
                    theme.primary_fg()
                } else {
                    theme.muted_fg()
                },
            );
        }

        let text_rect = Rect::from_min_size(
            egui::pos2(r_left, right_pane.top() + 48.0),
            Vec2::new(r_right - r_left, 186.0),
        );
        let input_frame = egui::Frame::NONE
            .fill(theme.background())
            .stroke(Stroke::new(1.0, theme.tokens.input.to_color32()))
            .corner_radius(10.0)
            .inner_margin(egui::Margin::same(10));
        let active_text = match self.prompt_editor {
            PromptEditorTab::Positive => &mut self.prompt_positive,
            PromptEditorTab::Negative => &mut self.prompt_negative,
        };
        ui.put(
            text_rect,
            egui::TextEdit::multiline(active_text)
                .frame(input_frame)
                .desired_width(f32::INFINITY)
                .desired_rows(6)
                .font(fonts::regular(12.5))
                .text_color(theme.fg())
                .hint_text(
                    egui::RichText::new("点击左侧词条插入，或直接输入提示词…")
                        .color(theme.muted_fg()),
                ),
        );

        let active_len = match self.prompt_editor {
            PromptEditorTab::Positive => self.prompt_positive.chars().count(),
            PromptEditorTab::Negative => self.prompt_negative.chars().count(),
        };
        painter.text(
            egui::pos2(r_left, text_rect.bottom() + 16.0),
            Align2::LEFT_CENTER,
            format!("{active_len} 字符 · 自动保存"),
            fonts::regular(11.0),
            theme.muted_fg(),
        );

        let actions_y = text_rect.bottom() + 30.0;
        let copy_rect = Rect::from_min_size(egui::pos2(r_left, actions_y), Vec2::new(92.0, 32.0));
        let clear_rect = Rect::from_min_size(
            egui::pos2(copy_rect.right() + 8.0, actions_y),
            Vec2::new(64.0, 32.0),
        );
        let save_rect = Rect::from_min_size(
            egui::pos2(clear_rect.right() + 8.0, actions_y),
            Vec2::new(88.0, 32.0),
        );
        if self.pill_button(
            ctx,
            ui,
            copy_rect,
            "复制正向",
            ButtonStyle {
                bg: theme.primary(),
                fg: theme.primary_fg(),
                stroke: None,
            },
            "prompt-copy",
        ) {
            ctx.copy_text(self.prompt_positive.clone());
        }
        if self.pill_button(
            ctx,
            ui,
            clear_rect,
            "清空",
            ButtonStyle {
                bg: theme.secondary(),
                fg: theme.fg(),
                stroke: Some(theme.tokens.input.to_color32()),
            },
            "prompt-clear",
        ) {
            match self.prompt_editor {
                PromptEditorTab::Positive => self.prompt_positive.clear(),
                PromptEditorTab::Negative => self.prompt_negative.clear(),
            }
        }
        if self.pill_button(
            ctx,
            ui,
            save_rect,
            "存为模板",
            ButtonStyle {
                bg: theme.secondary(),
                fg: theme.fg(),
                stroke: Some(theme.tokens.input.to_color32()),
            },
            "prompt-save",
        ) {
            let (content, kind) = match self.prompt_editor {
                PromptEditorTab::Positive => (self.prompt_positive.trim().to_owned(), "positive"),
                PromptEditorTab::Negative => (self.prompt_negative.trim().to_owned(), "negative"),
            };
            if content.is_empty() {
                self.set_status("当前编辑器为空，无法存为模板");
            } else {
                self.modal = Some(crate::Modal::SaveTemplate {
                    name: format!("模板 {}", self.prompt_templates.len() + 1),
                    content,
                    kind: kind.to_owned(),
                    error: None,
                });
            }
        }

        // templates
        let template_top = actions_y + 52.0;
        painter.line_segment(
            [
                egui::pos2(r_left, template_top - 14.0),
                egui::pos2(r_right, template_top - 14.0),
            ],
            Stroke::new(1.0, theme.border()),
        );
        painter.text(
            egui::pos2(r_left, template_top + 4.0),
            Align2::LEFT_CENTER,
            "提示词模板",
            fonts::bold(12.5),
            theme.muted_fg(),
        );
        let mut template_y = template_top + 22.0;
        let templates = self.prompt_templates.clone();
        if templates.is_empty() {
            painter.text(
                egui::pos2(r_left, template_y + 8.0),
                Align2::LEFT_CENTER,
                "暂无模板，点击「存为模板」保存当前提示词",
                fonts::regular(11.5),
                theme.muted_fg(),
            );
        }
        for (index, template) in templates.iter().enumerate() {
            let card = Rect::from_min_size(
                egui::pos2(r_left, template_y),
                Vec2::new(r_right - r_left, 54.0),
            );
            if card.bottom() > right_pane.bottom() - 12.0 {
                break;
            }
            let response = ui.interact(card, Id::unique(("template", index)), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            widgets::fill_rounded(&painter, card, 10.0, theme.secondary());
            widgets::stroke_rounded(
                &painter,
                card,
                10.0,
                if response.hovered() {
                    theme.control_border()
                } else {
                    theme.border()
                },
                1.0,
            );
            painter.text(
                egui::pos2(card.left() + 12.0, card.top() + 16.0),
                Align2::LEFT_CENTER,
                &template.name,
                fonts::bold(12.0),
                theme.fg(),
            );
            let preview = widgets::single_line(
                &painter,
                &template.content,
                fonts::regular(10.5),
                theme.muted_fg(),
                card.width() - 44.0,
            );
            painter.galley(
                egui::pos2(card.left() + 12.0, card.top() + 28.0),
                preview,
                theme.muted_fg(),
            );
            self.paint_icon(
                ctx,
                &painter,
                "ChevronRight",
                Rect::from_center_size(
                    egui::pos2(card.right() - 18.0, card.center().y),
                    Vec2::splat(14.0),
                ),
                theme.muted_fg(),
            );
            if response.clicked() {
                self.prompt_positive = template.content.clone();
                self.prompt_editor = PromptEditorTab::Positive;
            }
            template_y += 62.0;
        }
    }
}
