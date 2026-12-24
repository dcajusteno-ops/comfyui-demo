use std::collections::BTreeMap;

use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::prompt_extra::{
    clear_external_imports, load_prompt_assistant_state, load_prompt_tool_links,
    save_prompt_assistant_state, PromptTemplate, PromptToolLink,
};
use comfy_core::types::CUSTOM_PROMPT_SOURCE;
use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::{Modal, PromptEditorTab, PrototypeApp};

#[derive(Debug, Clone)]
pub struct PromptRow {
    pub id: String,
    pub source: String,
    pub subcategory: String,
    pub scope: String,
    pub en: String,
    pub zh: String,
    pub category: String,
}

const BUILTIN_PROMPT_LINKS: [(&str, &str, &str); 5] = [
    ("QPipi 提示词", "https://prompt.qpipi.com/", "QP"),
    ("NovelAI 标签库", "https://tags.novelai.dev/", "NV"),
    ("OPS 提示词", "https://prompt.newzone.top/app/zh", "OP"),
    ("Gwliang 提示词", "https://prompt.gwliang.com/", "GW"),
    (
        "AiWind 提示词",
        "https://www.aiwind.org/?ref=producthunt",
        "AW",
    ),
];

fn prompt_link_icon(name: &str, icon: &str) -> String {
    let trimmed = icon.trim();
    if !trimmed.is_empty() {
        return trimmed.chars().take(2).collect();
    }
    let alnum: String = name.chars().filter(|ch| ch.is_alphanumeric()).collect();
    let source = if alnum.chars().count() >= 2 {
        alnum
    } else {
        name.to_owned()
    };
    source.chars().take(2).collect::<String>().to_uppercase()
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
        .enumerate()
        .map(|(index, (en, zh, category))| PromptRow {
            id: format!("demo-entry-{index}"),
            source: "系统词库".to_owned(),
            subcategory: String::new(),
            scope: "normal".to_owned(),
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

    fn prompt_page_size(&self) -> usize {
        match self.prompt_assistant_state.items_per_page {
            8 | 12 | 24 | 48 => self.prompt_assistant_state.items_per_page as usize,
            _ => 12,
        }
    }

    fn persist_prompt_state(&mut self) {
        if self.demo_mode {
            return;
        }
        let mut state = self.prompt_assistant_state.clone();
        state.active_editor = match self.prompt_editor {
            PromptEditorTab::Positive => "positive".to_owned(),
            PromptEditorTab::Negative => "negative".to_owned(),
        };
        state.active_category = self.prompt_category.clone().unwrap_or_default();
        state.items_per_page = self.prompt_page_size() as i32;
        state.current_page = self.prompt_page as i32 + 1;
        match save_prompt_assistant_state(&self.data_dir, state) {
            Ok(saved) => self.prompt_assistant_state = saved,
            Err(error) => self.set_status(format!("保存提示词状态失败：{error}")),
        }
    }

    pub(crate) fn sync_prompt_state_with_rows(&mut self) {
        if !self.prompt_state_loaded {
            return;
        }
        let ids: std::collections::HashSet<&str> = self
            .prompt_rows
            .iter()
            .filter(|row| !row.id.is_empty())
            .map(|row| row.id.as_str())
            .collect();
        let before_fav = self.prompt_assistant_state.favorite_ids.len();
        let before_recent = self.prompt_assistant_state.recent_ids.len();
        self.prompt_assistant_state
            .favorite_ids
            .retain(|id| ids.contains(id.as_str()));
        self.prompt_assistant_state
            .recent_ids
            .retain(|id| ids.contains(id.as_str()));
        if before_fav != self.prompt_assistant_state.favorite_ids.len()
            || before_recent != self.prompt_assistant_state.recent_ids.len()
        {
            self.prompt_state_dirty = true;
        }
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

        let mut loaded_page: Option<usize> = None;
        if !self.prompt_state_loaded && (!self.prompt_rows.is_empty() || self.demo_mode) {
            let state = load_prompt_assistant_state(&self.data_dir);
            self.prompt_editor = if state.active_editor == "negative" {
                PromptEditorTab::Negative
            } else {
                PromptEditorTab::Positive
            };
            if !state.active_category.is_empty()
                && self
                    .prompt_rows
                    .iter()
                    .any(|row| row.category == state.active_category)
            {
                self.prompt_category = Some(state.active_category.clone());
            }
            loaded_page = Some((state.current_page.max(1) - 1) as usize);
            self.prompt_assistant_state = state;
            self.prompt_state_loaded = true;
            self.prompt_filter_key.clear();
        }
        self.refresh_prompt_filter();
        if let Some(page) = loaded_page {
            self.prompt_page = page;
        }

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
        let clear_btn_rect = Rect::from_min_size(
            egui::pos2(import_btn_rect.left() - 8.0 - 92.0, main_rect.top() + 24.0),
            Vec2::new(92.0, 34.0),
        );
        let tools_btn_rect = Rect::from_min_size(
            egui::pos2(clear_btn_rect.left() - 8.0 - 92.0, main_rect.top() + 24.0),
            Vec2::new(92.0, 34.0),
        );
        if self.pill_button(
            ctx,
            ui,
            tools_btn_rect,
            "工具链接",
            ButtonStyle {
                bg: if self.prompt_tools_open {
                    theme.primary()
                } else {
                    theme.secondary()
                },
                fg: if self.prompt_tools_open {
                    theme.primary_fg()
                } else {
                    theme.fg()
                },
                stroke: if self.prompt_tools_open {
                    None
                } else {
                    Some(theme.tokens.input.to_color32())
                },
            },
            "prompt-tools",
        ) {
            self.prompt_tools_open = !self.prompt_tools_open;
            self.prompt_tools_scroll = 0.0;
        }
        if self.pill_button(
            ctx,
            ui,
            clear_btn_rect,
            "清除导入",
            ButtonStyle {
                bg: theme.secondary(),
                fg: theme.fg(),
                stroke: Some(theme.tokens.input.to_color32()),
            },
            "prompt-clear-imports",
        ) {
            match clear_external_imports(&self.data_dir) {
                Ok(count) => {
                    self.reload_prompt_rows();
                    self.sync_prompt_state_with_rows();
                    if count > 0 {
                        self.set_status(format!("已清空 {count} 条外部导入词条"));
                    } else {
                        self.set_status("没有外部导入词条");
                    }
                }
                Err(error) => self.set_status(format!("清空导入失败：{error}")),
            }
        }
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
                        self.sync_prompt_state_with_rows();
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
                self.prompt_state_dirty = true;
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
        let page_size = self.prompt_page_size();
        let page_count = total_filtered.div_ceil(page_size).max(1);
        if self.prompt_page >= page_count {
            self.prompt_page = page_count - 1;
        }
        let page_indices: Vec<usize> = self
            .prompt_filtered
            .iter()
            .skip(self.prompt_page * page_size)
            .take(page_size)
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

            // right meta: favorite star + category badge + custom delete
            let favorite = !entry.id.is_empty()
                && self
                    .prompt_assistant_state
                    .favorite_ids
                    .iter()
                    .any(|id| id == &entry.id);
            let star_center = egui::pos2(row.right() - 20.0, row.top() + 20.0);
            let star_rect = Rect::from_center_size(star_center, Vec2::splat(26.0));
            let star_response = ui.interact(
                star_rect,
                Id::unique(("prompt-fav", *entry_index)),
                Sense::click(),
            );
            if star_response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            self.paint_icon(
                ctx,
                &painter,
                "Star",
                Rect::from_center_size(star_center, Vec2::splat(14.0)),
                if favorite {
                    Color32::from_rgb(248, 113, 113)
                } else {
                    theme.muted_fg()
                },
            );
            let mut star_clicked = false;
            if star_response.clicked() && !entry.id.is_empty() {
                star_clicked = true;
                if favorite {
                    self.prompt_assistant_state
                        .favorite_ids
                        .retain(|id| id != &entry.id);
                    self.set_status("已取消收藏词条");
                } else {
                    self.prompt_assistant_state
                        .favorite_ids
                        .retain(|id| id != &entry.id);
                    self.prompt_assistant_state
                        .favorite_ids
                        .insert(0, entry.id.clone());
                    self.prompt_assistant_state.favorite_ids.truncate(512);
                    self.set_status("已收藏词条");
                }
                self.prompt_state_dirty = true;
            }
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
            let mut delete_clicked = false;
            if entry.source == CUSTOM_PROMPT_SOURCE && !entry.id.is_empty() {
                let delete_rect = Rect::from_center_size(
                    egui::pos2(row.right() - 20.0, row.bottom() - 21.0),
                    Vec2::splat(26.0),
                );
                if self.settings_icon_button(ctx, ui, delete_rect, "Trash2", true, false) {
                    delete_clicked = true;
                    let label = if !entry.zh.is_empty() {
                        entry.zh.clone()
                    } else {
                        entry.en.clone()
                    };
                    self.modal = Some(Modal::ConfirmDeletePromptEntry {
                        id: entry.id.clone(),
                        label,
                    });
                }
            }

            if response.clicked() && !star_clicked && !delete_clicked {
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
                if !entry.id.is_empty() {
                    self.prompt_assistant_state
                        .recent_ids
                        .retain(|id| id != &entry.id);
                    self.prompt_assistant_state
                        .recent_ids
                        .insert(0, entry.id.clone());
                    self.prompt_assistant_state.recent_ids.truncate(120);
                    self.prompt_state_dirty = true;
                }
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
            format!("第 {} / {} 页", self.prompt_page + 1, page_count),
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let page_size_rect = Rect::from_min_size(
            egui::pos2(m_right - 176.0, footer_center_y - 13.0),
            Vec2::new(84.0, 26.0),
        );
        if self.pill_button(
            ctx,
            ui,
            page_size_rect,
            &format!("每页 {page_size} 条"),
            ButtonStyle {
                bg: theme.secondary(),
                fg: theme.fg(),
                stroke: Some(theme.tokens.input.to_color32()),
            },
            "prompt-page-size",
        ) {
            let next = match page_size {
                8 => 12,
                12 => 24,
                24 => 48,
                _ => 8,
            };
            self.prompt_assistant_state.items_per_page = next;
            self.prompt_page = 0;
            self.prompt_state_dirty = true;
            self.set_status(format!("每页显示 {next} 条"));
        }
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
            self.prompt_state_dirty = true;
        }
        if page_delta > 0 && self.prompt_page + 1 < page_count {
            self.prompt_page += 1;
            self.prompt_state_dirty = true;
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
                self.prompt_state_dirty = true;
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
                card.width() - 110.0,
            );
            painter.galley(
                egui::pos2(card.left() + 12.0, card.top() + 28.0),
                preview,
                theme.muted_fg(),
            );
            let mut template_action = false;
            if !self.demo_mode {
                let edit_rect = Rect::from_center_size(
                    egui::pos2(card.right() - 72.0, card.center().y),
                    Vec2::splat(26.0),
                );
                let delete_rect = Rect::from_center_size(
                    egui::pos2(card.right() - 44.0, card.center().y),
                    Vec2::splat(26.0),
                );
                if self.settings_icon_button(ctx, ui, edit_rect, "Pencil", true, false) {
                    template_action = true;
                    self.modal = Some(Modal::EditTemplate {
                        id: template.id.clone(),
                        name: template.name.clone(),
                        content: template.content.clone(),
                        kind: if template.kind.trim().is_empty() {
                            "positive".to_owned()
                        } else {
                            template.kind.clone()
                        },
                        category: template.category.clone(),
                        error: None,
                    });
                }
                if self.settings_icon_button(ctx, ui, delete_rect, "Trash2", true, false) {
                    template_action = true;
                    self.modal = Some(Modal::ConfirmDeleteTemplate {
                        id: template.id.clone(),
                        name: template.name.clone(),
                    });
                }
            }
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
            if response.clicked() && !template_action {
                self.prompt_positive = template.content.clone();
                self.prompt_editor = PromptEditorTab::Positive;
                self.prompt_state_dirty = true;
            }
            template_y += 62.0;
        }

        self.draw_prompt_tools_popup(ctx, ui, tools_btn_rect, &theme);
        if self.prompt_state_dirty && self.prompt_state_loaded {
            self.persist_prompt_state();
            self.prompt_state_dirty = false;
        }
    }
    pub(crate) fn draw_prompt_tools_popup(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        anchor: Rect,
        theme: &comfy_ui::theme::Theme,
    ) {
        if !self.prompt_tools_open {
            return;
        }
        let custom_links = load_prompt_tool_links(&self.data_dir);
        let width = 260.0;
        let row_h = 34.0;
        let pad = 8.0;
        let header_h = 28.0;
        let sep_h = 8.0;
        let custom_label_h = if custom_links.is_empty() { 0.0 } else { 24.0 };
        let custom_block = if custom_links.is_empty() {
            0.0
        } else {
            sep_h + custom_label_h + custom_links.len() as f32 * row_h
        };
        let content_h = pad * 2.0
            + header_h
            + sep_h
            + BUILTIN_PROMPT_LINKS.len() as f32 * row_h
            + custom_block
            + sep_h
            + row_h;
        let max_h = 420.0;
        let height = content_h.min(max_h);
        let full = ui.max_rect();
        let mut rect = Rect::from_min_size(
            egui::pos2(anchor.right() - width, anchor.bottom() + 6.0),
            Vec2::new(width, height),
        );
        if rect.bottom() > full.bottom() - 8.0 {
            rect = Rect::from_min_size(
                egui::pos2(
                    rect.left(),
                    (full.bottom() - 8.0 - height).max(full.top() + 8.0),
                ),
                Vec2::new(width, height),
            );
        }
        self.prompt_tools_rect = Some(rect);
        ui.interact(rect, Id::unique("prompt-tools-popup-body"), Sense::click());
        let painter = ui.painter().with_clip_rect(full);
        widgets::soft_shadow(&painter, rect, 14.0, 0.5);
        widgets::fill_rounded(&painter, rect, 12.0, theme.card());
        widgets::stroke_rounded(&painter, rect, 12.0, theme.border(), 1.0);
        let max_scroll = (content_h - height).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.prompt_tools_scroll =
                        (self.prompt_tools_scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        self.prompt_tools_scroll = self.prompt_tools_scroll.clamp(0.0, max_scroll);
        let content_painter = ui.painter().with_clip_rect(rect);
        let mut y = rect.top() + pad - self.prompt_tools_scroll;
        content_painter.text(
            egui::pos2(rect.left() + 12.0, y + 12.0),
            Align2::LEFT_CENTER,
            "提示词辅助工具",
            fonts::bold(11.0),
            theme.muted_fg(),
        );
        y += header_h;
        content_painter.line_segment(
            [
                egui::pos2(rect.left() + 8.0, y),
                egui::pos2(rect.right() - 8.0, y),
            ],
            Stroke::new(1.0, theme.border()),
        );
        y += sep_h;

        let mut open_url: Option<(String, String)> = None;
        let mut open_manage = false;
        for (name, url, icon) in BUILTIN_PROMPT_LINKS {
            let row = Rect::from_min_size(
                egui::pos2(rect.left() + 6.0, y),
                Vec2::new(width - 12.0, row_h - 2.0),
            );
            if row.bottom() > rect.top() && row.top() < rect.bottom() {
                let response =
                    ui.interact(row, Id::unique(("prompt-tool-link", name)), Sense::click());
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    widgets::fill_rounded(&content_painter, row, 8.0, theme.accent());
                }
                let icon_rect = Rect::from_center_size(
                    egui::pos2(row.left() + 18.0, row.center().y),
                    Vec2::splat(20.0),
                );
                widgets::fill_rounded(
                    &content_painter,
                    icon_rect,
                    5.0,
                    theme.primary().gamma_multiply(0.16),
                );
                content_painter.text(
                    icon_rect.center(),
                    Align2::CENTER_CENTER,
                    icon,
                    fonts::bold(9.5),
                    theme.primary(),
                );
                let name_galley = widgets::single_line(
                    &content_painter,
                    name,
                    fonts::regular(12.0),
                    theme.fg(),
                    row.width() - 70.0,
                );
                content_painter.galley(
                    egui::pos2(
                        row.left() + 34.0,
                        row.center().y - name_galley.size().y / 2.0,
                    ),
                    name_galley,
                    theme.fg(),
                );
                self.paint_icon(
                    ctx,
                    &content_painter,
                    "ExternalLink",
                    Rect::from_center_size(
                        egui::pos2(row.right() - 14.0, row.center().y),
                        Vec2::splat(12.0),
                    ),
                    theme.muted_fg(),
                );
                if response.clicked() {
                    open_url = Some((name.to_owned(), url.to_owned()));
                }
            }
            y += row_h;
        }

        if !custom_links.is_empty() {
            content_painter.line_segment(
                [
                    egui::pos2(rect.left() + 8.0, y),
                    egui::pos2(rect.right() - 8.0, y),
                ],
                Stroke::new(1.0, theme.border()),
            );
            y += sep_h;
            content_painter.text(
                egui::pos2(rect.left() + 12.0, y + 12.0),
                Align2::LEFT_CENTER,
                "自定义链接",
                fonts::regular(10.5),
                theme.muted_fg(),
            );
            y += custom_label_h;
            for link in &custom_links {
                let row = Rect::from_min_size(
                    egui::pos2(rect.left() + 6.0, y),
                    Vec2::new(width - 12.0, row_h - 2.0),
                );
                if row.bottom() > rect.top() && row.top() < rect.bottom() {
                    let response = ui.interact(
                        row,
                        Id::unique(("prompt-custom-link", &link.id)),
                        Sense::click(),
                    );
                    if response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        widgets::fill_rounded(&content_painter, row, 8.0, theme.accent());
                    }
                    let icon_rect = Rect::from_center_size(
                        egui::pos2(row.left() + 18.0, row.center().y),
                        Vec2::splat(20.0),
                    );
                    let blue = Color32::from_rgb(59, 130, 246);
                    widgets::fill_rounded(
                        &content_painter,
                        icon_rect,
                        5.0,
                        blue.gamma_multiply(0.16),
                    );
                    content_painter.text(
                        icon_rect.center(),
                        Align2::CENTER_CENTER,
                        prompt_link_icon(&link.name, &link.icon),
                        fonts::bold(9.5),
                        blue,
                    );
                    let name_galley = widgets::single_line(
                        &content_painter,
                        &link.name,
                        fonts::regular(12.0),
                        theme.fg(),
                        row.width() - 70.0,
                    );
                    content_painter.galley(
                        egui::pos2(
                            row.left() + 34.0,
                            row.center().y - name_galley.size().y / 2.0,
                        ),
                        name_galley,
                        theme.fg(),
                    );
                    self.paint_icon(
                        ctx,
                        &content_painter,
                        "ExternalLink",
                        Rect::from_center_size(
                            egui::pos2(row.right() - 14.0, row.center().y),
                            Vec2::splat(12.0),
                        ),
                        theme.muted_fg(),
                    );
                    if response.clicked() {
                        open_url = Some((link.name.clone(), link.url.clone()));
                    }
                }
                y += row_h;
            }
        }

        content_painter.line_segment(
            [
                egui::pos2(rect.left() + 8.0, y),
                egui::pos2(rect.right() - 8.0, y),
            ],
            Stroke::new(1.0, theme.border()),
        );
        y += sep_h;
        let manage_row = Rect::from_min_size(
            egui::pos2(rect.left() + 6.0, y),
            Vec2::new(width - 12.0, row_h - 2.0),
        );
        if manage_row.bottom() > rect.top() && manage_row.top() < rect.bottom() {
            let response = ui.interact(
                manage_row,
                Id::unique("prompt-tools-manage"),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                widgets::fill_rounded(&content_painter, manage_row, 8.0, theme.accent());
            }
            self.paint_icon(
                ctx,
                &content_painter,
                "Plus",
                Rect::from_center_size(
                    egui::pos2(manage_row.left() + 18.0, manage_row.center().y),
                    Vec2::splat(14.0),
                ),
                theme.muted_fg(),
            );
            content_painter.text(
                egui::pos2(manage_row.left() + 34.0, manage_row.center().y),
                Align2::LEFT_CENTER,
                "管理自定义链接",
                fonts::regular(12.0),
                theme.fg(),
            );
            if response.clicked() {
                open_manage = true;
            }
        }

        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(rect.right() - 5.0, rect.top() + 4.0),
                Vec2::new(3.0, rect.height() - 8.0),
            );
            widgets::fill_rounded(
                &content_painter,
                track,
                1.5,
                theme.muted_fg().gamma_multiply(0.18),
            );
            let thumb_h = widgets::scrollbar_thumb_height(track.height(), height, content_h, 20.0);
            let thumb_y = track.top()
                + (track.height() - thumb_h)
                    * (self.prompt_tools_scroll / max_scroll).clamp(0.0, 1.0);
            let thumb =
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(3.0, thumb_h));
            widgets::fill_rounded(
                &content_painter,
                thumb,
                1.5,
                theme.muted_fg().gamma_multiply(0.55),
            );
        }

        let escape = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let clicked_outside = ctx.input(|input| input.pointer.primary_clicked())
            && ctx
                .input(|input| input.pointer.interact_pos())
                .map(|pos| !rect.contains(pos) && !anchor.contains(pos))
                .unwrap_or(false);
        if let Some((name, url)) = open_url {
            self.prompt_tools_open = false;
            if comfy_platform::open_url(&url) {
                self.set_status(format!("已打开链接：{name}"));
            } else {
                self.set_status(format!("无法打开链接：{name}"));
            }
        } else if open_manage {
            self.prompt_tools_open = false;
            self.modal = Some(Modal::PromptToolLinks {
                links: custom_links,
                editing_id: None,
                name: String::new(),
                url: String::new(),
                icon: String::new(),
                error: None,
                pending_delete: None,
                scroll: 0.0,
            });
        } else if escape || clicked_outside {
            self.prompt_tools_open = false;
        }
    }

    pub(crate) fn draw_prompt_tool_links_modal(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        full: Rect,
        modal: Modal,
    ) {
        let Modal::PromptToolLinks {
            mut links,
            mut editing_id,
            mut name,
            mut url,
            mut icon,
            mut error,
            mut pending_delete,
            mut scroll,
        } = modal
        else {
            return;
        };
        let theme = self.theme.clone();
        let painter = ui.painter().with_clip_rect(full);
        painter.rect_filled(full, 0.0, Color32::from_black_alpha(150));
        let card = Rect::from_center_size(full.center(), Vec2::new(520.0, 600.0));
        widgets::soft_shadow(&painter, card, 18.0, 0.5);
        widgets::fill_rounded(&painter, card, 16.0, theme.card());
        widgets::stroke_rounded(&painter, card, 16.0, theme.border(), 1.0);
        let x = card.left() + 22.0;
        let right = card.right() - 22.0;
        let inner_w = right - x;
        let globe_rect =
            Rect::from_center_size(egui::pos2(x + 9.0, card.top() + 30.0), Vec2::splat(18.0));
        self.paint_icon(ctx, &painter, "Globe", globe_rect, theme.fg());
        painter.text(
            egui::pos2(x + 24.0, card.top() + 30.0),
            Align2::LEFT_CENTER,
            "管理自定义提示词链接",
            fonts::bold(16.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(x, card.top() + 56.0),
            Align2::LEFT_CENTER,
            "添加、编辑或删除自定义提示词辅助网站链接",
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        let close_rect = Rect::from_min_size(
            egui::pos2(right - 30.0, card.top() + 14.0),
            Vec2::splat(30.0),
        );
        let mut close = self.icon_button(ctx, ui, close_rect, "X", "prompt-links-close");
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if close {
            self.modal = None;
            return;
        }

        let list_rect =
            Rect::from_min_size(egui::pos2(x, card.top() + 78.0), Vec2::new(inner_w, 210.0));
        widgets::fill_rounded(&painter, list_rect, 10.0, theme.secondary());
        widgets::stroke_rounded(
            &painter,
            list_rect,
            10.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        let row_h = 54.0;
        let content_h = 8.0 + links.len() as f32 * row_h;
        let max_scroll = (content_h - list_rect.height()).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if list_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    scroll = (scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        scroll = scroll.clamp(0.0, max_scroll);
        let list_painter = ui.painter().with_clip_rect(list_rect);
        if links.is_empty() {
            list_painter.text(
                list_rect.center(),
                Align2::CENTER_CENTER,
                "暂无自定义链接",
                fonts::regular(11.5),
                theme.muted_fg(),
            );
        }
        let mut delete_confirm: Option<String> = None;
        let mut delete_cancel = false;
        let mut edit_link: Option<PromptToolLink> = None;
        let mut request_delete: Option<String> = None;
        for (index, link) in links.iter().enumerate() {
            let row = Rect::from_min_size(
                egui::pos2(
                    list_rect.left() + 8.0,
                    list_rect.top() + 4.0 + index as f32 * row_h - scroll,
                ),
                Vec2::new(list_rect.width() - 16.0, row_h - 6.0),
            );
            if row.top() < list_rect.top() - 0.5 || row.bottom() > list_rect.bottom() + 0.5 {
                continue;
            }
            widgets::fill_rounded(&list_painter, row, 8.0, theme.card());
            widgets::stroke_rounded(
                &list_painter,
                row,
                8.0,
                theme.tokens.input.to_color32(),
                1.0,
            );
            if pending_delete.as_deref() == Some(link.id.as_str()) {
                list_painter.text(
                    egui::pos2(row.left() + 12.0, row.center().y),
                    Align2::LEFT_CENTER,
                    format!("删除链接「{}」？", link.name),
                    fonts::regular(11.5),
                    theme.fg(),
                );
                let cancel_rect = Rect::from_min_size(
                    egui::pos2(row.right() - 140.0, row.center().y - 13.0),
                    Vec2::new(56.0, 26.0),
                );
                let confirm_rect = Rect::from_min_size(
                    egui::pos2(row.right() - 78.0, row.center().y - 13.0),
                    Vec2::new(68.0, 26.0),
                );
                if self.modal_button(ctx, ui, cancel_rect, "取消", false, false) {
                    delete_cancel = true;
                }
                if self.modal_button(ctx, ui, confirm_rect, "确认删除", false, true) {
                    delete_confirm = Some(link.id.clone());
                }
                continue;
            }
            let icon_rect = Rect::from_center_size(
                egui::pos2(row.left() + 22.0, row.center().y),
                Vec2::splat(28.0),
            );
            let blue = Color32::from_rgb(59, 130, 246);
            widgets::fill_rounded(&list_painter, icon_rect, 6.0, blue.gamma_multiply(0.16));
            list_painter.text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                prompt_link_icon(&link.name, &link.icon),
                fonts::bold(10.0),
                blue,
            );
            let name_galley = widgets::single_line(
                &list_painter,
                &link.name,
                fonts::bold(12.5),
                theme.fg(),
                row.width() - 130.0,
            );
            list_painter.galley(
                egui::pos2(row.left() + 44.0, row.top() + 10.0),
                name_galley,
                theme.fg(),
            );
            let url_galley = widgets::single_line(
                &list_painter,
                &link.url,
                fonts::regular(10.5),
                theme.muted_fg(),
                row.width() - 130.0,
            );
            list_painter.galley(
                egui::pos2(row.left() + 44.0, row.top() + 28.0),
                url_galley,
                theme.muted_fg(),
            );
            let edit_rect = Rect::from_center_size(
                egui::pos2(row.right() - 58.0, row.center().y),
                Vec2::splat(26.0),
            );
            let delete_rect = Rect::from_center_size(
                egui::pos2(row.right() - 28.0, row.center().y),
                Vec2::splat(26.0),
            );
            if self.settings_icon_button(ctx, ui, edit_rect, "Pencil", true, false) {
                edit_link = Some(link.clone());
            }
            if self.settings_icon_button(ctx, ui, delete_rect, "Trash2", true, false) {
                request_delete = Some(link.id.clone());
            }
        }
        if delete_cancel {
            pending_delete = None;
        }
        if let Some(id) = delete_confirm {
            match comfy_core::prompt_extra::delete_prompt_tool_link(&self.data_dir, &id) {
                Ok(()) => {
                    links = load_prompt_tool_links(&self.data_dir);
                    pending_delete = None;
                    error = None;
                    self.set_status("链接已删除");
                }
                Err(delete_error) => error = Some(delete_error.to_string()),
            }
        }
        if let Some(link) = edit_link {
            editing_id = Some(link.id.clone());
            name = link.name.clone();
            url = link.url.clone();
            icon = link.icon.clone();
            pending_delete = None;
            error = None;
        }
        if let Some(id) = request_delete {
            pending_delete = Some(id);
        }

        let form_rect =
            Rect::from_min_size(egui::pos2(x, card.top() + 300.0), Vec2::new(inner_w, 176.0));
        widgets::fill_rounded(&painter, form_rect, 10.0, theme.secondary());
        widgets::stroke_rounded(
            &painter,
            form_rect,
            10.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        painter.text(
            egui::pos2(form_rect.left() + 12.0, form_rect.top() + 16.0),
            Align2::LEFT_CENTER,
            if editing_id.is_some() {
                "编辑链接"
            } else {
                "添加新链接"
            },
            fonts::bold(12.5),
            theme.fg(),
        );
        if editing_id.is_some() {
            let reset_rect = Rect::from_min_size(
                egui::pos2(form_rect.right() - 84.0, form_rect.top() + 4.0),
                Vec2::new(72.0, 24.0),
            );
            if self.modal_button(ctx, ui, reset_rect, "取消编辑", false, false) {
                editing_id = None;
                name.clear();
                url.clear();
                icon.clear();
                error = None;
            }
        }
        let field_x = form_rect.left() + 12.0;
        let field_w = form_rect.width() - 24.0;
        painter.text(
            egui::pos2(field_x, form_rect.top() + 38.0),
            Align2::LEFT_CENTER,
            "名称",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let name_rect = Rect::from_min_size(
            egui::pos2(field_x, form_rect.top() + 46.0),
            Vec2::new(field_w, 30.0),
        );
        self.modal_input(
            ui,
            name_rect,
            &mut name,
            "例如：Civitai",
            "prompt-link-name",
        );
        painter.text(
            egui::pos2(field_x, form_rect.top() + 84.0),
            Align2::LEFT_CENTER,
            "网址",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let url_rect = Rect::from_min_size(
            egui::pos2(field_x, form_rect.top() + 92.0),
            Vec2::new(field_w, 30.0),
        );
        self.modal_input(
            ui,
            url_rect,
            &mut url,
            "https://example.com",
            "prompt-link-url",
        );
        painter.text(
            egui::pos2(field_x, form_rect.top() + 130.0),
            Align2::LEFT_CENTER,
            "图标文字（可选，最多 2 个字符）",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let icon_rect = Rect::from_min_size(
            egui::pos2(field_x, form_rect.top() + 138.0),
            Vec2::new(120.0, 30.0),
        );
        self.modal_input(ui, icon_rect, &mut icon, "例如：CV", "prompt-link-icon");
        if icon.chars().count() > 2 {
            icon = icon.chars().take(2).collect();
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
        let close_btn_rect =
            Rect::from_min_size(egui::pos2(right - 196.0, footer_y), Vec2::new(84.0, 34.0));
        let save_rect =
            Rect::from_min_size(egui::pos2(right - 104.0, footer_y), Vec2::new(104.0, 34.0));
        if self.modal_button(ctx, ui, close_btn_rect, "关闭", false, false) {
            self.modal = None;
            return;
        }
        if self.modal_button(ctx, ui, save_rect, "保存链接", true, false) {
            if name.trim().is_empty() || url.trim().is_empty() {
                error = Some("名称和网址不能为空".to_owned());
            } else {
                let link = PromptToolLink {
                    id: editing_id.clone().unwrap_or_default(),
                    name: name.trim().to_owned(),
                    url: url.trim().to_owned(),
                    icon: icon.trim().to_owned(),
                };
                let result = if let Some(id) = &editing_id {
                    comfy_core::prompt_extra::update_prompt_tool_link(&self.data_dir, id, link)
                        .map(|()| "链接已更新")
                } else {
                    comfy_core::prompt_extra::add_prompt_tool_link(&self.data_dir, link)
                        .map(|_| "链接已添加")
                };
                match result {
                    Ok(message) => {
                        links = load_prompt_tool_links(&self.data_dir);
                        editing_id = None;
                        name.clear();
                        url.clear();
                        icon.clear();
                        error = None;
                        self.set_status(message);
                    }
                    Err(save_error) => error = Some(save_error.to_string()),
                }
            }
        }

        self.modal = Some(Modal::PromptToolLinks {
            links,
            editing_id,
            name,
            url,
            icon,
            error,
            pending_delete,
            scroll,
        });
    }
}
