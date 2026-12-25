use std::collections::BTreeMap;

use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::prompt_extra::{
    clear_external_imports, load_prompt_assistant_state, load_prompt_tool_links,
    save_prompt_assistant_state, PromptTemplate, PromptToolLink,
};
use comfy_core::types::CUSTOM_PROMPT_SOURCE;
use comfy_ui::fonts;
use comfy_ui::theme::Theme;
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

#[derive(Debug, Clone)]
pub struct PromptPart {
    pub key: String,
    pub text: String,
    pub text_zh: String,
}

const EMPTY_CATEGORY_VALUE: &str = "__EMPTY_CATEGORY__";
const EMPTY_SUBCATEGORY_VALUE: &str = "__EMPTY_SUBCATEGORY__";

const POSITIVE_PACKS: [(&str, &str, &[&str]); 4] = [
    (
        "portrait",
        "人物基础",
        &[
            "masterpiece",
            "best quality",
            "1girl",
            "detailed face",
            "soft lighting",
        ],
    ),
    (
        "cinematic",
        "电影感",
        &[
            "cinematic lighting",
            "dramatic shadows",
            "depth of field",
            "film grain",
            "high contrast",
        ],
    ),
    (
        "camera",
        "镜头语言",
        &[
            "close-up",
            "85mm lens",
            "bokeh",
            "dynamic composition",
            "sharp focus",
        ],
    ),
    (
        "illustration",
        "插画细节",
        &[
            "highly detailed",
            "clean lineart",
            "delicate texture",
            "rich colors",
            "beautiful composition",
        ],
    ),
];

const NEGATIVE_PACKS: [(&str, &str, &[&str]); 4] = [
    (
        "common",
        "通用负面",
        &[
            "low quality",
            "worst quality",
            "blurry",
            "bad anatomy",
            "text",
            "watermark",
        ],
    ),
    (
        "handfix",
        "手部修正",
        &[
            "bad hands",
            "extra fingers",
            "missing fingers",
            "mutated hands",
            "poorly drawn hands",
        ],
    ),
    (
        "facefix",
        "面部修正",
        &[
            "deformed face",
            "bad eyes",
            "cross-eyed",
            "extra eyes",
            "poorly drawn face",
        ],
    ),
    (
        "artifact",
        "杂项瑕疵",
        &[
            "jpeg artifacts",
            "cropped",
            "duplicate",
            "out of frame",
            "extra limbs",
        ],
    ),
];

fn normalize_prompt_key(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn parse_manual_terms(text: &str) -> Vec<String> {
    text.split([',', '\n', '，', '、', '；', ';', '？', '?'])
        .map(|item| item.trim().to_owned())
        .filter(|item| !item.is_empty())
        .collect()
}

fn combine_prompt(base: &str, parts: &[PromptPart]) -> String {
    let mut segments: Vec<&str> = Vec::new();
    let trimmed_base = base.trim();
    if !trimmed_base.is_empty() {
        segments.push(trimmed_base);
    }
    for part in parts {
        let trimmed = part.text.trim();
        if !trimmed.is_empty() {
            segments.push(trimmed);
        }
    }
    segments.join(", ")
}

fn visible_pages(total: usize, current: usize) -> Vec<Option<usize>> {
    if total <= 7 {
        return (1..=total).map(Some).collect();
    }
    let mut pages: Vec<Option<usize>> = vec![Some(1)];
    let start = current.saturating_sub(1).max(2);
    let end = (current + 1).min(total - 1);
    if start > 2 {
        pages.push(None);
    }
    for page in start..=end {
        pages.push(Some(page));
    }
    if end < total - 1 {
        pages.push(None);
    }
    pages.push(Some(total));
    pages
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
    fn prompt_button_width(&self, painter: &egui::Painter, label: &str, icon: Option<&str>) -> f32 {
        let galley = painter.layout_no_wrap(label.to_owned(), fonts::bold(12.0), Color32::WHITE);
        let icon_w = if icon.is_some() { 16.0 + 6.0 } else { 0.0 };
        (galley.size().x + icon_w + 20.0).max(36.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn prompt_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        label: &str,
        icon: Option<&str>,
        primary: bool,
        enabled: bool,
        id: impl std::hash::Hash + std::fmt::Debug,
        theme: &Theme,
    ) -> bool {
        let response = ui.interact(
            rect,
            Id::unique(("prompt-btn", id)),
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
        widgets::fill_rounded(painter, rect, 9.0, bg);
        widgets::stroke_rounded(painter, rect, 9.0, border, 1.0);
        let galley = painter.layout_no_wrap(label.to_owned(), fonts::bold(12.0), fg);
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
                    Vec2::splat(15.0),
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

    fn prompt_search_input(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        value: &mut String,
        placeholder: &str,
        id: &str,
        theme: &Theme,
    ) {
        let painter = ui.painter().clone();
        widgets::fill_rounded(&painter, rect, 22.0, theme.background());
        widgets::stroke_rounded(&painter, rect, 22.0, theme.tokens.input.to_color32(), 1.0);
        self.paint_icon(
            ui.ctx(),
            &painter,
            "Search",
            Rect::from_center_size(
                egui::pos2(rect.left() + 16.0, rect.center().y),
                Vec2::splat(16.0),
            ),
            theme.muted_fg(),
        );
        let frame = egui::Frame::NONE.inner_margin(egui::Margin::symmetric(38, 10));
        ui.put(
            rect,
            egui::TextEdit::singleline(value)
                .id(Id::unique(("prompt-search", id)))
                .frame(frame)
                .desired_width(f32::INFINITY)
                .font(fonts::regular(13.0))
                .text_color(theme.fg())
                .hint_text(egui::RichText::new(placeholder).color(theme.muted_fg())),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn prompt_textarea(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        value: &mut String,
        placeholder: &str,
        id: &str,
        theme: &Theme,
        readonly: bool,
    ) {
        let frame = egui::Frame::NONE
            .fill(theme.background())
            .stroke(Stroke::new(1.0, theme.tokens.input.to_color32()))
            .corner_radius(12.0)
            .inner_margin(egui::Margin::symmetric(12, 10));
        let mut edit = egui::TextEdit::multiline(value)
            .id(Id::unique(("prompt-textarea", id)))
            .frame(frame)
            .desired_width(rect.width())
            .desired_rows(5)
            .font(fonts::regular(13.0))
            .text_color(theme.fg())
            .hint_text(egui::RichText::new(placeholder).color(theme.muted_fg()));
        if readonly {
            edit = edit.interactive(false);
        }
        ui.put(rect, edit);
    }

    fn prompt_parts_layout(
        &self,
        painter: &egui::Painter,
        parts: &[PromptPart],
        width: f32,
    ) -> (Vec<(Rect, usize)>, f32) {
        if parts.is_empty() {
            return (Vec::new(), 56.0);
        }
        let mut rects = Vec::new();
        let mut x = 0.0;
        let mut row_y = 0.0;
        for (index, part) in parts.iter().enumerate() {
            let title = if part.text.is_empty() {
                &part.text_zh
            } else {
                &part.text
            };
            let title_w = painter
                .layout_no_wrap(title.clone(), fonts::bold(13.0), Color32::WHITE)
                .size()
                .x;
            let chip_w = (title_w + 16.0 + 66.0 + 8.0).clamp(148.0, 220.0);
            if x > 0.0 && x + chip_w > width {
                x = 0.0;
                row_y += 48.0 + 8.0;
            }
            rects.push((
                Rect::from_min_size(egui::pos2(x, row_y), Vec2::new(chip_w, 48.0)),
                index,
            ));
            x += chip_w + 8.0;
        }
        let rows = (row_y / 56.0).round() as usize + 1;
        let height = 24.0 + rows as f32 * 48.0 + (rows.saturating_sub(1)) as f32 * 8.0;
        (rects, height)
    }

    fn prompt_editor_card_height(
        &self,
        painter: &egui::Painter,
        parts: &[PromptPart],
        card_width: f32,
    ) -> f32 {
        let (_, parts_h) = self.prompt_parts_layout(painter, parts, card_width - 48.0);
        562.0 + parts_h
    }

    fn refresh_prompt_filter(&mut self) {
        let state = &self.prompt_assistant_state;
        let key = format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.prompt_search_query,
            state.active_source,
            state.active_category,
            state.active_subcategory,
            state.active_scope,
            state.view_mode,
            self.prompt_rows.len(),
            state.favorite_ids.join(","),
            state.recent_ids.join(",")
        );
        if key == self.prompt_filter_key {
            return;
        }
        self.prompt_filter_key = key;
        let query = self.prompt_search_query.trim().to_lowercase();
        let tokens: Vec<&str> = query.split_whitespace().collect();
        let favorites: std::collections::HashSet<&str> = self
            .prompt_assistant_state
            .favorite_ids
            .iter()
            .map(String::as_str)
            .collect();
        let recent_rank: std::collections::HashMap<&str, usize> = self
            .prompt_assistant_state
            .recent_ids
            .iter()
            .enumerate()
            .map(|(index, id)| (id.as_str(), index))
            .collect();
        let view_mode = self.prompt_assistant_state.view_mode.as_str();
        let mut filtered: Vec<usize> = Vec::new();
        for (index, row) in self.prompt_rows.iter().enumerate() {
            if view_mode == "favorites" && !favorites.contains(row.id.as_str()) {
                continue;
            }
            if view_mode == "recent" && !recent_rank.contains_key(row.id.as_str()) {
                continue;
            }
            if !state.active_source.is_empty() && row.source != state.active_source {
                continue;
            }
            if !state.active_category.is_empty() {
                if state.active_category == EMPTY_CATEGORY_VALUE {
                    if !row.category.is_empty() {
                        continue;
                    }
                } else if row.category != state.active_category {
                    continue;
                }
            }
            if !state.active_subcategory.is_empty() {
                if state.active_subcategory == EMPTY_SUBCATEGORY_VALUE {
                    if !row.subcategory.is_empty() {
                        continue;
                    }
                } else if row.subcategory != state.active_subcategory {
                    continue;
                }
            }
            if !state.active_scope.is_empty() && row.scope != state.active_scope {
                continue;
            }
            if !tokens.is_empty() {
                let haystack = format!(
                    "{} {} {} {} {} {}",
                    row.en, row.zh, row.category, row.subcategory, row.scope, row.source
                )
                .to_lowercase();
                if !tokens.iter().all(|token| haystack.contains(token)) {
                    continue;
                }
            }
            filtered.push(index);
        }
        if view_mode == "recent" {
            filtered.sort_by_key(|index| {
                recent_rank
                    .get(self.prompt_rows[*index].id.as_str())
                    .copied()
                    .unwrap_or(usize::MAX)
            });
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

    fn remember_prompt_entry(&mut self, entry_id: &str) {
        if entry_id.is_empty() {
            return;
        }
        let mut ids: Vec<String> = self
            .prompt_assistant_state
            .recent_ids
            .iter()
            .filter(|id| id.as_str() != entry_id)
            .cloned()
            .collect();
        ids.insert(0, entry_id.to_owned());
        ids.truncate(120);
        self.prompt_assistant_state.recent_ids = ids;
        self.persist_prompt_state();
    }

    fn toggle_prompt_favorite(&mut self, entry_id: &str) {
        let mut ids: Vec<String> = self
            .prompt_assistant_state
            .favorite_ids
            .iter()
            .filter(|id| id.as_str() != entry_id)
            .cloned()
            .collect();
        let was_favorite = ids.len() != self.prompt_assistant_state.favorite_ids.len();
        if !was_favorite {
            ids.insert(0, entry_id.to_owned());
            ids.truncate(512);
        }
        self.prompt_assistant_state.favorite_ids = ids;
        self.persist_prompt_state();
    }

    fn add_prompt_part(&mut self, target: PromptEditorTab, entry: &PromptRow) {
        let text = entry.en.trim().to_owned();
        if text.is_empty() {
            self.set_status("词条内容为空，无法加入当前编辑区");
            return;
        }
        self.prompt_part_seq += 1;
        let part = PromptPart {
            key: format!("{}-{}", entry.id, self.prompt_part_seq),
            text,
            text_zh: entry.zh.trim().to_owned(),
        };
        match target {
            PromptEditorTab::Positive => self.prompt_positive_parts.push(part),
            PromptEditorTab::Negative => self.prompt_negative_parts.push(part),
        }
        self.remember_prompt_entry(&entry.id);
    }

    fn reset_prompt_custom_form(&mut self) {
        self.prompt_custom_zh.clear();
        self.prompt_custom_en.clear();
        self.prompt_custom_category = if self.prompt_assistant_state.active_category.is_empty()
            || self.prompt_assistant_state.active_category == EMPTY_CATEGORY_VALUE
        {
            String::new()
        } else {
            self.prompt_assistant_state.active_category.clone()
        };
        self.prompt_custom_subcategory.clear();
        self.prompt_custom_scope = if self.prompt_assistant_state.active_scope.is_empty() {
            "default".to_owned()
        } else {
            self.prompt_assistant_state.active_scope.clone()
        };
    }

    fn apply_prompt_incoming_context(&mut self) {
        self.prompt_positive_base = self.prompt_positive.trim().to_owned();
        self.prompt_negative_base = self.prompt_negative.trim().to_owned();
        self.prompt_positive_parts.clear();
        self.prompt_negative_parts.clear();
        self.prompt_positive_quick.clear();
        self.prompt_negative_quick.clear();
        self.prompt_template_name.clear();
        self.prompt_template_category.clear();
        self.reset_prompt_custom_form();
        self.prompt_context_pending = false;
    }

    fn save_prompt_template(&mut self, kind: &str) {
        let content = match kind {
            "positive" => combine_prompt(&self.prompt_positive_base, &self.prompt_positive_parts),
            "negative" => combine_prompt(&self.prompt_negative_base, &self.prompt_negative_parts),
            _ => {
                let positive =
                    combine_prompt(&self.prompt_positive_base, &self.prompt_positive_parts);
                let negative =
                    combine_prompt(&self.prompt_negative_base, &self.prompt_negative_parts);
                let mut parts: Vec<String> = Vec::new();
                if !positive.is_empty() {
                    parts.push(format!("Positive: {positive}"));
                }
                if !negative.is_empty() {
                    parts.push(format!("Negative: {negative}"));
                }
                parts.join("\n")
            }
        };
        let content = content.trim().to_owned();
        if content.is_empty() {
            self.set_status("当前没有可保存的提示词内容");
            return;
        }
        let label = match kind {
            "positive" => "提示词组合-正向",
            "negative" => "提示词组合-反向",
            _ => "提示词组合-完整",
        };
        let name = if self.prompt_template_name.trim().is_empty() {
            format!(
                "{}-{}",
                label,
                chrono::Local::now().format("%Y-%m-%d-%H-%M")
            )
        } else {
            self.prompt_template_name.trim().to_owned()
        };
        match comfy_core::prompt_extra::add_prompt_template(
            &self.data_dir,
            &name,
            &content,
            kind,
            self.prompt_template_category.trim(),
            &self.prompt_source_path,
        ) {
            Ok(_) => {
                self.prompt_templates =
                    comfy_core::prompt_extra::load_prompt_templates(&self.data_dir);
                self.set_status("提示词模板已保存");
            }
            Err(error) => self.set_status(format!("保存模板失败：{error}")),
        }
    }

    fn save_custom_prompt_entry(&mut self) {
        let text_zh = self.prompt_custom_zh.trim().to_owned();
        let text_en = self.prompt_custom_en.trim().to_owned();
        if text_zh.is_empty() && text_en.is_empty() {
            self.set_status("请至少填写中文或英文提示词");
            return;
        }
        let entry = comfy_core::types::PromptLibraryEntry {
            text_zh,
            text_en,
            category: self.prompt_custom_category.trim().to_owned(),
            subcategory: self.prompt_custom_subcategory.trim().to_owned(),
            scope: if self.prompt_custom_scope.trim().is_empty() {
                "default".to_owned()
            } else {
                self.prompt_custom_scope.trim().to_owned()
            },
            ..Default::default()
        };
        match comfy_core::prompt_extra::add_custom_prompt_entry(&self.data_dir, entry) {
            Ok(_) => {
                self.reload_prompt_rows();
                self.prompt_assistant_state.active_source = CUSTOM_PROMPT_SOURCE.to_owned();
                self.prompt_page = 0;
                self.reset_prompt_custom_form();
                self.persist_prompt_state();
                self.set_status("自定义提示词已保存");
            }
            Err(error) => self.set_status(format!("保存自定义提示词失败：{error}")),
        }
    }

    fn clear_prompt_external_imports(&mut self) {
        match clear_external_imports(&self.data_dir) {
            Ok(_) => {
                self.reload_prompt_rows();
                if self.prompt_assistant_state.active_source == "外部导入" {
                    self.prompt_assistant_state.active_source = "系统词库".to_owned();
                }
                self.prompt_page = 0;
                self.persist_prompt_state();
                self.set_status("已清空所有外部导入数据");
            }
            Err(error) => self.set_status(format!("清空失败：{error}")),
        }
    }

    fn import_prompt_entries(&mut self) {
        if let Some(path) = comfy_platform::pick_file("选择提示词库文件", &["txt", "csv", "json"])
        {
            match comfy_core::prompt_extra::import_prompt_entries_from_path(&self.data_dir, &path) {
                Ok(count) => {
                    self.reload_prompt_rows();
                    if count > 0 {
                        self.prompt_assistant_state.active_source = "外部导入".to_owned();
                        self.prompt_page = 0;
                        self.persist_prompt_state();
                        self.set_status(format!("成功导入 {count} 条提示词"));
                    } else {
                        self.set_status("没有新增提示词");
                    }
                }
                Err(error) => self.set_status(format!("导入失败：{error}")),
            }
        }
    }

    #[allow(clippy::type_complexity)]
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

        if !self.prompt_state_loaded && (!self.prompt_rows.is_empty() || self.demo_mode) {
            let state = load_prompt_assistant_state(&self.data_dir);
            self.prompt_editor = if state.active_editor == "negative" {
                PromptEditorTab::Negative
            } else {
                PromptEditorTab::Positive
            };
            self.prompt_page = (state.current_page.max(1) - 1) as usize;
            self.prompt_assistant_state = state;
            self.prompt_state_loaded = true;
            self.prompt_filter_key.clear();
        }
        if self.prompt_context_pending {
            self.apply_prompt_incoming_context();
        }
        self.refresh_prompt_filter();

        let painter = ui.painter().with_clip_rect(main_rect);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if main_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.prompt_scroll =
                        (self.prompt_scroll - delta).clamp(0.0, self.prompt_max_scroll);
                }
            }
        }
        self.prompt_scroll = self.prompt_scroll.clamp(0.0, self.prompt_max_scroll);
        let scroll = self.prompt_scroll;

        let page_w = (main_rect.width() - 48.0).clamp(360.0, 1580.0);
        let page_left = main_rect.left() + (main_rect.width() - page_w) / 2.0;
        let mut y = main_rect.top() + 24.0 - scroll;

        let total_entry_count = self.prompt_rows.len();
        let favorite_count = self
            .prompt_assistant_state
            .favorite_ids
            .iter()
            .filter(|id| self.prompt_rows.iter().any(|row| &row.id == *id))
            .count();
        let recent_count = self
            .prompt_assistant_state
            .recent_ids
            .iter()
            .filter(|id| self.prompt_rows.iter().any(|row| &row.id == *id))
            .count();
        let custom_count = self
            .prompt_rows
            .iter()
            .filter(|row| row.source == CUSTOM_PROMPT_SOURCE)
            .count();
        let positive_result =
            combine_prompt(&self.prompt_positive_base, &self.prompt_positive_parts);
        let negative_result =
            combine_prompt(&self.prompt_negative_base, &self.prompt_negative_parts);
        let combined_result = {
            let mut parts: Vec<String> = Vec::new();
            if !positive_result.is_empty() {
                parts.push(format!("Positive: {positive_result}"));
            }
            if !negative_result.is_empty() {
                parts.push(format!("Negative: {negative_result}"));
            }
            parts.join("\n")
        };

        // header card
        let header_h = 112.0;
        let header = Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(page_w, header_h));
        widgets::fill_rounded(&painter, header, 16.0, theme.card());
        widgets::stroke_rounded(&painter, header, 16.0, theme.border(), 1.0);
        let icon_box = Rect::from_min_size(
            egui::pos2(header.left() + 20.0, header.top() + 20.0),
            Vec2::splat(44.0),
        );
        widgets::fill_rounded(
            &painter,
            icon_box,
            14.0,
            theme.primary().gamma_multiply(0.12),
        );
        self.paint_icon(
            ctx,
            &painter,
            "Sparkles",
            Rect::from_center_size(icon_box.center(), Vec2::splat(20.0)),
            theme.primary(),
        );
        painter.text(
            egui::pos2(icon_box.right() + 12.0, header.top() + 30.0),
            Align2::LEFT_CENTER,
            "提示词编辑器",
            fonts::bold(24.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(icon_box.right() + 12.0, header.top() + 54.0),
            Align2::LEFT_CENTER,
            "Stable Diffusion 提示词优化工具",
            fonts::regular(14.0),
            theme.muted_fg(),
        );
        let mut meta_text = format!("词库 {} 条", format_count(total_entry_count));
        if !self.prompt_context_label.is_empty() {
            meta_text.push_str(&format!("    上下文：{}", self.prompt_context_label));
        }
        if !self.prompt_source_path.is_empty() {
            meta_text.push_str(&format!("    来源：{}", self.prompt_source_path));
        }
        let meta_galley = widgets::single_line(
            &painter,
            &meta_text,
            fonts::regular(13.0),
            theme.muted_fg(),
            page_w - 320.0,
        );
        painter.galley(
            egui::pos2(header.left() + 20.0, header.top() + 82.0),
            meta_galley,
            theme.muted_fg(),
        );
        let copy_all_w = self.prompt_button_width(&painter, "复制全部", Some("Copy"));
        let save_combo_w = self.prompt_button_width(&painter, "存为组合", Some("Bookmark"));
        let save_combo_rect = Rect::from_min_size(
            egui::pos2(header.right() - 20.0 - save_combo_w, header.top() + 22.0),
            Vec2::new(save_combo_w, 34.0),
        );
        let copy_all_rect = Rect::from_min_size(
            egui::pos2(
                save_combo_rect.left() - 8.0 - copy_all_w,
                header.top() + 22.0,
            ),
            Vec2::new(copy_all_w, 34.0),
        );
        if self.prompt_button(
            ctx,
            ui,
            &painter,
            copy_all_rect,
            "复制全部",
            Some("Copy"),
            false,
            !combined_result.is_empty(),
            "prompt-copy-all",
            &theme,
        ) {
            ctx.copy_text(combined_result.clone());
            self.set_status("完整组合已复制到剪贴板");
        }
        if self.prompt_button(
            ctx,
            ui,
            &painter,
            save_combo_rect,
            "存为组合",
            Some("Bookmark"),
            true,
            !combined_result.is_empty(),
            "prompt-save-combo",
            &theme,
        ) {
            self.save_prompt_template("other");
        }
        y += header_h + 24.0;
        let content_rect = Rect::from_min_max(
            egui::pos2(main_rect.left(), y.max(main_rect.top())),
            main_rect.max,
        );
        self.draw_content_glass(&painter, content_rect);

        // positive editor
        let positive_h =
            self.prompt_editor_card_height(&painter, &self.prompt_positive_parts, page_w);
        let positive_rect =
            Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(page_w, positive_h));
        self.draw_prompt_editor_card(
            ctx,
            ui,
            &painter,
            positive_rect,
            PromptEditorTab::Positive,
            &theme,
        );
        y += positive_h + 24.0;

        // library browse card
        let state = self.prompt_assistant_state.clone();
        let source_counts = {
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
            for row in &self.prompt_rows {
                let key = if row.source.is_empty() {
                    "未分类来源".to_owned()
                } else {
                    row.source.clone()
                };
                *counts.entry(key).or_insert(0) += 1;
            }
            counts
        };
        let category_counts = {
            let mut counts: BTreeMap<String, (String, usize)> = BTreeMap::new();
            for row in &self.prompt_rows {
                if state.view_mode == "favorites"
                    && !state.favorite_ids.iter().any(|id| id == &row.id)
                {
                    continue;
                }
                if state.view_mode == "recent" && !state.recent_ids.iter().any(|id| id == &row.id) {
                    continue;
                }
                if !state.active_source.is_empty() && row.source != state.active_source {
                    continue;
                }
                let (value, label) = if row.category.is_empty() {
                    (EMPTY_CATEGORY_VALUE.to_owned(), "未分类".to_owned())
                } else {
                    (row.category.clone(), row.category.clone())
                };
                let entry = counts.entry(value).or_insert((label, 0));
                entry.1 += 1;
            }
            counts
        };
        let subcategory_counts = {
            let mut counts: BTreeMap<String, (String, usize)> = BTreeMap::new();
            for row in &self.prompt_rows {
                if state.view_mode == "favorites"
                    && !state.favorite_ids.iter().any(|id| id == &row.id)
                {
                    continue;
                }
                if state.view_mode == "recent" && !state.recent_ids.iter().any(|id| id == &row.id) {
                    continue;
                }
                if !state.active_source.is_empty() && row.source != state.active_source {
                    continue;
                }
                if !state.active_category.is_empty() {
                    if state.active_category == EMPTY_CATEGORY_VALUE {
                        if !row.category.is_empty() {
                            continue;
                        }
                    } else if row.category != state.active_category {
                        continue;
                    }
                }
                let (value, label) = if row.subcategory.is_empty() {
                    (EMPTY_SUBCATEGORY_VALUE.to_owned(), "未设子分类".to_owned())
                } else {
                    (row.subcategory.clone(), row.subcategory.clone())
                };
                let entry = counts.entry(value).or_insert((label, 0));
                entry.1 += 1;
            }
            counts
        };
        let scope_counts = {
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
            for row in &self.prompt_rows {
                let key = if row.scope.is_empty() {
                    "default".to_owned()
                } else {
                    row.scope.clone()
                };
                *counts.entry(key).or_insert(0) += 1;
            }
            counts
        };
        let mut quick_categories: Vec<(String, String, usize)> = category_counts
            .iter()
            .map(|(value, (label, count))| (value.clone(), label.clone(), *count))
            .collect();
        quick_categories.sort_by(|left, right| right.2.cmp(&left.2).then(left.1.cmp(&right.1)));
        quick_categories.truncate(10);

        let two_col = page_w >= 1000.0;
        let custom_w = if two_col { 360.0 } else { page_w - 48.0 };
        let left_w = if two_col {
            page_w - 48.0 - custom_w - 16.0
        } else {
            page_w - 48.0
        };
        let view_chips = {
            let mut chips: Vec<(String, bool, u8, String)> = Vec::new();
            chips.push((
                "全部".to_owned(),
                state.view_mode.is_empty() || state.view_mode == "all",
                0,
                String::new(),
            ));
            chips.push((
                "收藏".to_owned(),
                state.view_mode == "favorites",
                1,
                String::new(),
            ));
            chips.push((
                "最近".to_owned(),
                state.view_mode == "recent",
                2,
                String::new(),
            ));
            for (value, label, _) in &quick_categories {
                chips.push((
                    label.clone(),
                    state.active_category == *value,
                    3,
                    value.clone(),
                ));
            }
            if !state.active_category.is_empty() {
                chips.push(("清除分类".to_owned(), false, 4, String::new()));
            }
            chips
        };
        let view_layout = {
            let mut rects: Vec<(Rect, usize)> = Vec::new();
            let mut x = 0.0;
            let mut row_y = 0.0;
            for (index, (label, _, _, _)) in view_chips.iter().enumerate() {
                let w = self.prompt_button_width(&painter, label, None).max(48.0);
                if x > 0.0 && x + w > left_w {
                    x = 0.0;
                    row_y += 30.0 + 8.0;
                }
                rects.push((
                    Rect::from_min_size(egui::pos2(x, row_y), Vec2::new(w, 30.0)),
                    index,
                ));
                x += w + 8.0;
            }
            let rows = (row_y / 38.0).round() as usize + 1;
            let height = rows as f32 * 30.0 + (rows.saturating_sub(1)) as f32 * 8.0;
            (rects, height)
        };
        let left_top_h = 44.0 + 12.0 + view_layout.1 + 12.0 + 40.0;
        let custom_h = 340.0;
        let top_area_h = if two_col {
            left_top_h.max(custom_h)
        } else {
            left_top_h + 16.0 + custom_h
        };
        let page_size = self.prompt_page_size();
        let total_filtered = self.prompt_filtered.len();
        let page_count = total_filtered.div_ceil(page_size).max(1);
        if self.prompt_page >= page_count {
            self.prompt_page = page_count - 1;
        }
        let page_start = if total_filtered == 0 {
            0
        } else {
            self.prompt_page * page_size + 1
        };
        let page_end = ((self.prompt_page + 1) * page_size).min(total_filtered);
        let page_indices: Vec<usize> = self
            .prompt_filtered
            .iter()
            .skip(self.prompt_page * page_size)
            .take(page_size)
            .cloned()
            .collect();
        let entry_cols = if page_w >= 1100.0 { 3 } else { 2 };
        let entry_gap = 12.0;
        let entry_w = (page_w - 48.0 - entry_gap * (entry_cols as f32 - 1.0)) / entry_cols as f32;
        let entry_h = 176.0;
        let entry_rows = page_indices.len().div_ceil(entry_cols);
        let grid_h = if page_indices.is_empty() {
            100.0
        } else {
            entry_rows as f32 * entry_h + (entry_rows.saturating_sub(1)) as f32 * entry_gap
        };
        let library_h = 24.0 + 56.0 + 16.0 + top_area_h + 16.0 + 48.0 + 16.0 + grid_h + 24.0;
        let library = Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(page_w, library_h));
        widgets::fill_rounded(&painter, library, 16.0, theme.card());
        widgets::stroke_rounded(&painter, library, 16.0, theme.border(), 1.0);
        painter.text(
            egui::pos2(library.left() + 24.0, library.top() + 32.0),
            Align2::LEFT_CENTER,
            "词库浏览",
            fonts::bold(18.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(library.left() + 24.0, library.top() + 56.0),
            Align2::LEFT_CENTER,
            format!(
                "当前显示 {}-{} / {} 条词条",
                page_start, page_end, total_filtered
            ),
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        let mut header_right = library.right() - 24.0;
        for (label, value) in [
            (format!("{recent_count} 最近"), "recent"),
            (format!("{favorite_count} 收藏"), "favorite"),
            (format!("{custom_count} 我的词库"), "custom"),
        ] {
            let w = self.prompt_button_width(&painter, &label, None) + 8.0;
            let rect = Rect::from_min_size(
                egui::pos2(header_right - w, library.top() + 24.0),
                Vec2::new(w, 28.0),
            );
            widgets::fill_rounded(&painter, rect, 14.0, theme.background());
            widgets::stroke_rounded(&painter, rect, 14.0, theme.border(), 1.0);
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                &label,
                fonts::regular(11.5),
                theme.muted_fg(),
            );
            header_right -= w + 8.0;
            let _ = value;
        }
        for (label, target, id) in [
            (
                "当前编辑：反向",
                PromptEditorTab::Negative,
                "prompt-editor-negative",
            ),
            (
                "当前编辑：正向",
                PromptEditorTab::Positive,
                "prompt-editor-positive",
            ),
        ] {
            let w = self.prompt_button_width(&painter, label, None);
            let rect = Rect::from_min_size(
                egui::pos2(header_right - w, library.top() + 24.0),
                Vec2::new(w, 30.0),
            );
            let active = self.prompt_editor == target;
            if self.prompt_button(
                ctx, ui, &painter, rect, label, None, active, true, id, &theme,
            ) {
                self.prompt_editor = target;
                self.persist_prompt_state();
            }
            header_right -= w + 8.0;
        }

        let top_y = library.top() + 24.0 + 56.0 + 16.0;
        let left_x = library.left() + 24.0;
        let search_rect = Rect::from_min_size(egui::pos2(left_x, top_y), Vec2::new(left_w, 44.0));
        let mut filter_changed = false;
        let mut search_query = self.prompt_search_query.clone();
        self.prompt_search_input(
            ui,
            search_rect,
            &mut search_query,
            "搜索关键词（中文或英文）...",
            "prompt-search",
            &theme,
        );
        if search_query != self.prompt_search_query {
            self.prompt_search_query = search_query;
            filter_changed = true;
        }
        let view_y = search_rect.bottom() + 12.0;
        let mut view_action: Option<(u8, String)> = None;
        for (rel_rect, index) in &view_layout.0 {
            let rect = Rect::from_min_size(
                egui::pos2(left_x + rel_rect.left(), view_y + rel_rect.top()),
                rel_rect.size(),
            );
            let (label, active, kind, value) = &view_chips[*index];
            let response = ui.interact(
                rect,
                Id::unique(("prompt-view-chip", *index)),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let (bg, fg, border) = if *active {
                (theme.primary(), theme.primary_fg(), theme.primary())
            } else if response.hovered() {
                (theme.accent(), theme.fg(), theme.tokens.input.to_color32())
            } else {
                (
                    theme.background(),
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
                if *active {
                    fonts::bold(12.0)
                } else {
                    fonts::regular(12.0)
                },
                fg,
            );
            if response.clicked() {
                view_action = Some((*kind, value.clone()));
            }
        }
        if let Some((kind, value)) = view_action {
            match kind {
                0 => self.prompt_assistant_state.view_mode = "all".to_owned(),
                1 => self.prompt_assistant_state.view_mode = "favorites".to_owned(),
                2 => self.prompt_assistant_state.view_mode = "recent".to_owned(),
                3 => self.prompt_assistant_state.active_category = value,
                4 => self.prompt_assistant_state.active_category.clear(),
                _ => {}
            }
            self.prompt_page = 0;
            filter_changed = true;
        }
        let filters_y = view_y + view_layout.1 + 12.0;
        let filter_gap = 10.0;
        let filter_cols = 5usize;
        let filter_w = (left_w - filter_gap * (filter_cols as f32 - 1.0)) / filter_cols as f32;
        let source_options: Vec<(String, String)> = {
            let mut options = vec![("".to_owned(), "全部来源".to_owned())];
            for (value, count) in &source_counts {
                options.push((value.clone(), format!("{value} ({count})")));
            }
            options
        };
        let category_options: Vec<(String, String)> = {
            let mut options = vec![("".to_owned(), "全部分类".to_owned())];
            let mut entries: Vec<(String, String, usize)> = category_counts
                .iter()
                .map(|(value, (label, count))| (value.clone(), label.clone(), *count))
                .collect();
            entries.sort_by(|left, right| left.1.cmp(&right.1));
            for (value, label, count) in entries {
                options.push((value, format!("{label} ({count})")));
            }
            options
        };
        let subcategory_options: Vec<(String, String)> = {
            let mut options = vec![("".to_owned(), "全部子分类".to_owned())];
            let mut entries: Vec<(String, String, usize)> = subcategory_counts
                .iter()
                .map(|(value, (label, count))| (value.clone(), label.clone(), *count))
                .collect();
            entries.sort_by(|left, right| left.1.cmp(&right.1));
            for (value, label, count) in entries {
                options.push((value, format!("{label} ({count})")));
            }
            options
        };
        let scope_options: Vec<(String, String)> = {
            let mut options = vec![("".to_owned(), "全部作用域".to_owned())];
            for (value, count) in &scope_counts {
                options.push((value.clone(), format!("{value} ({count})")));
            }
            options
        };
        let select_specs: [(&str, &str, &[(String, String)], &str); 4] = [
            (
                "prompt-filter-source",
                "全部来源",
                &source_options,
                &state.active_source,
            ),
            (
                "prompt-filter-category",
                "全部分类",
                &category_options,
                &state.active_category,
            ),
            (
                "prompt-filter-subcategory",
                "全部子分类",
                &subcategory_options,
                &state.active_subcategory,
            ),
            (
                "prompt-filter-scope",
                "全部作用域",
                &scope_options,
                &state.active_scope,
            ),
        ];
        for (index, (id, placeholder, options, selected_value)) in select_specs.iter().enumerate() {
            let rect = Rect::from_min_size(
                egui::pos2(left_x + index as f32 * (filter_w + filter_gap), filters_y),
                Vec2::new(filter_w, 40.0),
            );
            let labels: Vec<String> = options.iter().map(|(_, label)| label.clone()).collect();
            let selected_label = options
                .iter()
                .find(|(value, _)| value == selected_value)
                .map(|(_, label)| label.as_str())
                .unwrap_or(placeholder);
            if let Some(selected) = self.searchable_select(
                ctx,
                ui,
                rect,
                id,
                selected_label,
                placeholder,
                &labels,
                false,
                "",
            ) {
                if let Some((value, _)) = options.iter().find(|(_, label)| label == &selected) {
                    match index {
                        0 => self.prompt_assistant_state.active_source = value.clone(),
                        1 => self.prompt_assistant_state.active_category = value.clone(),
                        2 => self.prompt_assistant_state.active_subcategory = value.clone(),
                        3 => self.prompt_assistant_state.active_scope = value.clone(),
                        _ => {}
                    }
                    self.prompt_page = 0;
                    filter_changed = true;
                }
            }
        }
        let page_size_rect = Rect::from_min_size(
            egui::pos2(left_x + 4.0 * (filter_w + filter_gap), filters_y),
            Vec2::new((filter_w - 58.0).max(68.0), 40.0),
        );
        let page_size_labels = vec![
            "8 / 页".to_owned(),
            "12 / 页".to_owned(),
            "24 / 页".to_owned(),
            "48 / 页".to_owned(),
        ];
        let page_size_selected = format!("{page_size} / 页");
        if let Some(selected) = self.searchable_select(
            ctx,
            ui,
            page_size_rect,
            "prompt-page-size",
            &page_size_selected,
            "12 / 页",
            &page_size_labels,
            false,
            "",
        ) {
            if let Ok(value) = selected
                .split('/')
                .next()
                .unwrap_or("12")
                .trim()
                .parse::<i32>()
            {
                if matches!(value, 8 | 12 | 24 | 48) {
                    self.prompt_assistant_state.items_per_page = value;
                    self.prompt_page = 0;
                    filter_changed = true;
                }
            }
        }
        let reset_rect = Rect::from_min_size(
            egui::pos2(page_size_rect.right() + 6.0, filters_y),
            Vec2::new(52.0, 40.0),
        );
        if self.prompt_button(
            ctx,
            ui,
            &painter,
            reset_rect,
            "重置",
            None,
            false,
            true,
            "prompt-reset-filters",
            &theme,
        ) {
            self.prompt_search_query.clear();
            self.prompt_assistant_state.active_source.clear();
            self.prompt_assistant_state.active_category.clear();
            self.prompt_assistant_state.active_subcategory.clear();
            self.prompt_assistant_state.active_scope.clear();
            self.prompt_assistant_state.view_mode = "all".to_owned();
            self.prompt_page = 0;
            filter_changed = true;
        }

        // custom prompt form
        let custom_rect = if two_col {
            Rect::from_min_size(
                egui::pos2(library.right() - 24.0 - custom_w, top_y),
                Vec2::new(custom_w, custom_h),
            )
        } else {
            Rect::from_min_size(
                egui::pos2(left_x, top_y + left_top_h + 16.0),
                Vec2::new(custom_w, custom_h),
            )
        };
        widgets::fill_rounded(
            &painter,
            custom_rect,
            16.0,
            theme.muted().gamma_multiply(0.18),
        );
        widgets::stroke_rounded(&painter, custom_rect, 16.0, theme.border(), 1.0);
        let custom_inner_x = custom_rect.left() + 16.0;
        let custom_inner_w = custom_rect.width() - 32.0;
        painter.text(
            egui::pos2(custom_inner_x, custom_rect.top() + 24.0),
            Align2::LEFT_CENTER,
            "添加到我的词库",
            fonts::bold(14.0),
            theme.fg(),
        );
        let custom_desc = widgets::wrapped_lh(
            &painter,
            "保存时会自动查重，和系统词库或我的词库重复都会被拦截。",
            fonts::regular(12.0),
            theme.muted_fg(),
            custom_inner_w - 60.0,
            2,
            20.0,
        );
        painter.galley(
            egui::pos2(custom_inner_x, custom_rect.top() + 38.0),
            custom_desc,
            theme.muted_fg(),
        );
        let count_badge = Rect::from_min_size(
            egui::pos2(custom_rect.right() - 16.0 - 56.0, custom_rect.top() + 18.0),
            Vec2::new(56.0, 24.0),
        );
        widgets::fill_rounded(&painter, count_badge, 12.0, theme.secondary());
        painter.text(
            count_badge.center(),
            Align2::CENTER_CENTER,
            format!("{custom_count} 条"),
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        let mut cy = custom_rect.top() + 84.0;
        let zh_rect = Rect::from_min_size(
            egui::pos2(custom_inner_x, cy),
            Vec2::new(custom_inner_w, 36.0),
        );
        if library.intersects(zh_rect) {
            crate::proto_appearance::appearance_input(
                ui,
                zh_rect,
                &mut self.prompt_custom_zh,
                "中文提示词，例如：手放后面",
                "prompt-custom-zh",
                &theme,
                None,
            );
        }
        cy += 44.0;
        let en_rect = Rect::from_min_size(
            egui::pos2(custom_inner_x, cy),
            Vec2::new(custom_inner_w, 36.0),
        );
        if library.intersects(en_rect) {
            crate::proto_appearance::appearance_input(
                ui,
                en_rect,
                &mut self.prompt_custom_en,
                "英文提示词，例如：arms behind back",
                "prompt-custom-en",
                &theme,
                None,
            );
        }
        cy += 44.0;
        let field_w = (custom_inner_w - 16.0) / 3.0;
        let category_rect =
            Rect::from_min_size(egui::pos2(custom_inner_x, cy), Vec2::new(field_w, 36.0));
        let subcategory_rect = Rect::from_min_size(
            egui::pos2(custom_inner_x + field_w + 8.0, cy),
            Vec2::new(field_w, 36.0),
        );
        let scope_rect = Rect::from_min_size(
            egui::pos2(custom_inner_x + (field_w + 8.0) * 2.0, cy),
            Vec2::new(field_w, 36.0),
        );
        if library.intersects(category_rect) {
            crate::proto_appearance::appearance_input(
                ui,
                category_rect,
                &mut self.prompt_custom_category,
                "分类",
                "prompt-custom-category",
                &theme,
                None,
            );
        }
        if library.intersects(subcategory_rect) {
            crate::proto_appearance::appearance_input(
                ui,
                subcategory_rect,
                &mut self.prompt_custom_subcategory,
                "子分类",
                "prompt-custom-subcategory",
                &theme,
                None,
            );
        }
        if library.intersects(scope_rect) {
            crate::proto_appearance::appearance_input(
                ui,
                scope_rect,
                &mut self.prompt_custom_scope,
                "作用域",
                "prompt-custom-scope",
                &theme,
                None,
            );
        }
        cy += 48.0;
        painter.text(
            egui::pos2(custom_inner_x, cy + 8.0),
            Align2::LEFT_CENTER,
            "来源会自动标记为“我的词库”。",
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        cy += 24.0;
        let clear_w = 84.0;
        let import_w = 84.0;
        let clear_rect =
            Rect::from_min_size(egui::pos2(custom_inner_x, cy), Vec2::new(clear_w, 36.0));
        let import_rect = Rect::from_min_size(
            egui::pos2(clear_rect.right() + 8.0, cy),
            Vec2::new(import_w, 36.0),
        );
        if self.prompt_button(
            ctx,
            ui,
            &painter,
            clear_rect,
            "清空导入",
            None,
            false,
            true,
            "prompt-clear-imports",
            &theme,
        ) {
            self.clear_prompt_external_imports();
        }
        if self.prompt_button(
            ctx,
            ui,
            &painter,
            import_rect,
            "批量导入",
            None,
            false,
            true,
            "prompt-import",
            &theme,
        ) {
            self.import_prompt_entries();
        }
        let save_custom_rect = Rect::from_min_size(
            egui::pos2(custom_inner_x, cy + 44.0),
            Vec2::new(custom_inner_w, 36.0),
        );
        if self.prompt_button(
            ctx,
            ui,
            &painter,
            save_custom_rect,
            "保存自定义提示词",
            Some("Plus"),
            true,
            true,
            "prompt-save-custom",
            &theme,
        ) {
            self.save_custom_prompt_entry();
        }

        // pagination bar
        let pagination_y = top_y + top_area_h + 16.0;
        let pagination = Rect::from_min_size(
            egui::pos2(library.left() + 24.0, pagination_y),
            Vec2::new(page_w - 48.0, 48.0),
        );
        widgets::fill_rounded(&painter, pagination, 16.0, theme.card());
        widgets::stroke_rounded(&painter, pagination, 16.0, theme.border(), 1.0);
        painter.text(
            egui::pos2(pagination.left() + 16.0, pagination.center().y),
            Align2::LEFT_CENTER,
            format!("当前显示 {page_start}-{page_end} / {total_filtered}"),
            fonts::regular(13.0),
            theme.muted_fg(),
        );
        let mut page_x = pagination.right() - 16.0;
        let nav_w = 30.0;
        let nav_gap = 6.0;
        let last_rect = Rect::from_min_size(
            egui::pos2(page_x - nav_w, pagination.center().y - 15.0),
            Vec2::new(nav_w, 30.0),
        );
        page_x -= nav_w + nav_gap;
        let next_rect = Rect::from_min_size(
            egui::pos2(page_x - nav_w, pagination.center().y - 15.0),
            Vec2::new(nav_w, 30.0),
        );
        page_x -= nav_w + nav_gap;
        let pages = visible_pages(page_count, self.prompt_page + 1);
        let mut page_rects: Vec<(Rect, Option<usize>)> = Vec::new();
        for page in pages.iter().rev() {
            let w = if page.is_some() { 30.0 } else { 26.0 };
            let rect = Rect::from_min_size(
                egui::pos2(page_x - w, pagination.center().y - 15.0),
                Vec2::new(w, 30.0),
            );
            page_rects.push((rect, *page));
            page_x -= w + nav_gap;
        }
        let prev_rect = Rect::from_min_size(
            egui::pos2(page_x - nav_w, pagination.center().y - 15.0),
            Vec2::new(nav_w, 30.0),
        );
        page_x -= nav_w + nav_gap;
        let first_rect = Rect::from_min_size(
            egui::pos2(page_x - nav_w, pagination.center().y - 15.0),
            Vec2::new(nav_w, 30.0),
        );
        for (rect, icon, enabled, target, id) in [
            (
                first_rect,
                "ChevronsLeft",
                self.prompt_page > 0,
                0usize,
                "prompt-page-first",
            ),
            (
                prev_rect,
                "ChevronLeft",
                self.prompt_page > 0,
                self.prompt_page.saturating_sub(1),
                "prompt-page-prev",
            ),
            (
                next_rect,
                "ChevronRight",
                self.prompt_page + 1 < page_count,
                (self.prompt_page + 1).min(page_count - 1),
                "prompt-page-next",
            ),
            (
                last_rect,
                "ChevronsRight",
                self.prompt_page + 1 < page_count,
                page_count - 1,
                "prompt-page-last",
            ),
        ] {
            let response = ui.interact(
                rect,
                Id::unique(id),
                if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            if enabled && response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            widgets::fill_rounded(&painter, rect, 8.0, theme.background());
            widgets::stroke_rounded(&painter, rect, 8.0, theme.tokens.input.to_color32(), 1.0);
            self.paint_icon(
                ctx,
                &painter,
                icon,
                Rect::from_center_size(rect.center(), Vec2::splat(15.0)),
                if enabled {
                    theme.fg()
                } else {
                    theme.muted_fg().gamma_multiply(0.5)
                },
            );
            if enabled && response.clicked() {
                self.prompt_page = target;
                self.persist_prompt_state();
            }
        }
        for (rect, page) in page_rects {
            let Some(page) = page else {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "...",
                    fonts::regular(12.0),
                    theme.muted_fg(),
                );
                continue;
            };
            let active = page == self.prompt_page + 1;
            let response = ui.interact(rect, Id::unique(("prompt-page", page)), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if active {
                widgets::fill_rounded(&painter, rect, 8.0, theme.primary());
            } else if response.hovered() {
                widgets::fill_rounded(&painter, rect, 8.0, theme.accent());
            }
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                page.to_string(),
                if active {
                    fonts::bold(12.0)
                } else {
                    fonts::regular(12.0)
                },
                if active {
                    theme.primary_fg()
                } else {
                    theme.fg()
                },
            );
            if response.clicked() {
                self.prompt_page = page - 1;
                self.persist_prompt_state();
            }
        }

        // entries grid
        let grid_y = pagination_y + 48.0 + 16.0;
        if page_indices.is_empty() {
            let empty = Rect::from_min_size(
                egui::pos2(library.left() + 24.0, grid_y),
                Vec2::new(page_w - 48.0, 100.0),
            );
            widgets::fill_rounded(&painter, empty, 16.0, theme.card());
            widgets::stroke_rounded(&painter, empty, 16.0, theme.border(), 1.0);
            painter.text(
                empty.center(),
                Align2::CENTER_CENTER,
                "没有符合条件的提示词。",
                fonts::regular(14.0),
                theme.muted_fg(),
            );
        } else {
            for (position, entry_index) in page_indices.iter().enumerate() {
                let entry = self.prompt_rows[*entry_index].clone();
                let col = position % entry_cols;
                let row = position / entry_cols;
                let card = Rect::from_min_size(
                    egui::pos2(
                        library.left() + 24.0 + col as f32 * (entry_w + entry_gap),
                        grid_y + row as f32 * (entry_h + entry_gap),
                    ),
                    Vec2::new(entry_w, entry_h),
                );
                widgets::fill_glass_rounded_dim(&painter, card, 16.0, theme.card(), 150.0 / 255.0);
                widgets::stroke_rounded(&painter, card, 16.0, theme.border(), 1.0);
                let title = if !entry.zh.trim().is_empty() {
                    entry.zh.clone()
                } else if !entry.en.trim().is_empty() {
                    entry.en.clone()
                } else {
                    "未命名词条".to_owned()
                };
                let title_galley = widgets::single_line(
                    &painter,
                    &title,
                    fonts::bold(17.0),
                    theme.fg(),
                    entry_w - 88.0,
                );
                painter.galley(
                    egui::pos2(card.left() + 16.0, card.top() + 14.0),
                    title_galley,
                    theme.fg(),
                );
                let en_text = if entry.en.trim().is_empty() {
                    "暂无英文内容"
                } else {
                    entry.en.as_str()
                };
                let en_galley = widgets::wrapped_lh(
                    &painter,
                    en_text,
                    fonts::regular(13.0),
                    theme.muted_fg(),
                    entry_w - 32.0,
                    2,
                    20.0,
                );
                painter.galley(
                    egui::pos2(card.left() + 16.0, card.top() + 42.0),
                    en_galley,
                    theme.muted_fg(),
                );
                let is_custom = entry.source == CUSTOM_PROMPT_SOURCE;
                let is_favorite = self
                    .prompt_assistant_state
                    .favorite_ids
                    .iter()
                    .any(|id| id == &entry.id);
                let heart_rect = Rect::from_min_size(
                    egui::pos2(card.right() - 62.0, card.top() + 12.0),
                    Vec2::splat(24.0),
                );
                let heart_response = ui.interact(
                    heart_rect,
                    Id::unique(("prompt-fav", &entry.id)),
                    Sense::click(),
                );
                if heart_response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                self.paint_icon(
                    ctx,
                    &painter,
                    "Heart",
                    Rect::from_center_size(heart_rect.center(), Vec2::splat(16.0)),
                    if is_favorite {
                        Color32::from_rgb(244, 63, 94)
                    } else {
                        theme.muted_fg()
                    },
                );
                if heart_response.clicked() {
                    self.toggle_prompt_favorite(&entry.id);
                }
                if is_custom {
                    let delete_rect = Rect::from_min_size(
                        egui::pos2(card.right() - 34.0, card.top() + 12.0),
                        Vec2::splat(24.0),
                    );
                    let delete_response = ui.interact(
                        delete_rect,
                        Id::unique(("prompt-delete", &entry.id)),
                        Sense::click(),
                    );
                    if delete_response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    self.paint_icon(
                        ctx,
                        &painter,
                        "Trash2",
                        Rect::from_center_size(delete_rect.center(), Vec2::splat(15.0)),
                        theme.muted_fg(),
                    );
                    if delete_response.clicked() {
                        self.modal = Some(Modal::ConfirmDeletePromptEntry {
                            id: entry.id.clone(),
                            label: title.clone(),
                        });
                    }
                }
                let mut badge_x = card.left() + 16.0;
                let badge_y = card.top() + 88.0;
                let badges = [
                    (
                        if entry.source.is_empty() {
                            "未分类来源".to_owned()
                        } else {
                            entry.source.clone()
                        },
                        is_custom,
                    ),
                    (
                        if entry.category.is_empty() {
                            "未分类".to_owned()
                        } else {
                            entry.category.clone()
                        },
                        false,
                    ),
                    (
                        if entry.subcategory.is_empty() {
                            "未设子分类".to_owned()
                        } else {
                            entry.subcategory.clone()
                        },
                        false,
                    ),
                    (
                        if entry.scope.is_empty() {
                            "default".to_owned()
                        } else {
                            entry.scope.clone()
                        },
                        false,
                    ),
                ];
                for (label, primary) in badges {
                    let galley = widgets::single_line(
                        &painter,
                        &label,
                        fonts::regular(11.0),
                        if primary {
                            theme.primary_fg()
                        } else {
                            theme.muted_fg()
                        },
                        120.0,
                    );
                    let w = galley.size().x + 14.0;
                    if badge_x + w > card.right() - 12.0 {
                        break;
                    }
                    let rect =
                        Rect::from_min_size(egui::pos2(badge_x, badge_y), Vec2::new(w, 22.0));
                    if primary {
                        widgets::fill_rounded(&painter, rect, 11.0, theme.primary());
                    } else {
                        widgets::fill_rounded(&painter, rect, 11.0, theme.secondary());
                    }
                    painter.galley(
                        egui::pos2(rect.left() + 7.0, rect.center().y - galley.size().y / 2.0),
                        galley,
                        if primary {
                            theme.primary_fg()
                        } else {
                            theme.muted_fg()
                        },
                    );
                    badge_x += w + 6.0;
                }
                let button_y = card.top() + 126.0;
                let mut button_x = card.left() + 16.0;
                let add_current_w = 92.0;
                let add_positive_w = 78.0;
                let add_negative_w = 78.0;
                let copy_w = 64.0;
                let add_current_rect = Rect::from_min_size(
                    egui::pos2(button_x, button_y),
                    Vec2::new(add_current_w, 32.0),
                );
                button_x += add_current_w + 6.0;
                let add_positive_rect = Rect::from_min_size(
                    egui::pos2(button_x, button_y),
                    Vec2::new(add_positive_w, 32.0),
                );
                button_x += add_positive_w + 6.0;
                let add_negative_rect = Rect::from_min_size(
                    egui::pos2(button_x, button_y),
                    Vec2::new(add_negative_w, 32.0),
                );
                button_x += add_negative_w + 6.0;
                let copy_rect =
                    Rect::from_min_size(egui::pos2(button_x, button_y), Vec2::new(copy_w, 32.0));
                if self.prompt_button(
                    ctx,
                    ui,
                    &painter,
                    add_current_rect,
                    "加入当前区",
                    Some("Plus"),
                    true,
                    true,
                    ("prompt-add-current", &entry.id),
                    &theme,
                ) {
                    self.add_prompt_part(self.prompt_editor, &entry);
                }
                if self.prompt_button(
                    ctx,
                    ui,
                    &painter,
                    add_positive_rect,
                    "加入正向",
                    None,
                    false,
                    true,
                    ("prompt-add-positive", &entry.id),
                    &theme,
                ) {
                    self.add_prompt_part(PromptEditorTab::Positive, &entry);
                }
                if self.prompt_button(
                    ctx,
                    ui,
                    &painter,
                    add_negative_rect,
                    "加入反向",
                    None,
                    false,
                    true,
                    ("prompt-add-negative", &entry.id),
                    &theme,
                ) {
                    self.add_prompt_part(PromptEditorTab::Negative, &entry);
                }
                if self.prompt_button(
                    ctx,
                    ui,
                    &painter,
                    copy_rect,
                    "复制",
                    Some("Copy"),
                    false,
                    true,
                    ("prompt-copy-entry", &entry.id),
                    &theme,
                ) {
                    let text = if !entry.en.trim().is_empty() {
                        entry.en.clone()
                    } else {
                        entry.zh.clone()
                    };
                    ctx.copy_text(text);
                    self.set_status("词条已复制到剪贴板");
                }
            }
        }
        y += library_h + 24.0;

        // negative editor
        let negative_h =
            self.prompt_editor_card_height(&painter, &self.prompt_negative_parts, page_w);
        let negative_rect =
            Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(page_w, negative_h));
        self.draw_prompt_editor_card(
            ctx,
            ui,
            &painter,
            negative_rect,
            PromptEditorTab::Negative,
            &theme,
        );
        y += negative_h + 24.0;

        // template save settings card
        let template_h = 160.0;
        let template_card =
            Rect::from_min_size(egui::pos2(page_left, y), Vec2::new(page_w, template_h));
        widgets::fill_rounded(&painter, template_card, 16.0, theme.card());
        widgets::stroke_rounded(&painter, template_card, 16.0, theme.border(), 1.0);
        painter.text(
            egui::pos2(template_card.left() + 24.0, template_card.top() + 30.0),
            Align2::LEFT_CENTER,
            "模板保存设置",
            fonts::bold(18.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(template_card.left() + 24.0, template_card.top() + 54.0),
            Align2::LEFT_CENTER,
            "保存前可自定义模板名称和模板分类，组合模板保存后可直接复制使用。",
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        let template_inner_x = template_card.left() + 24.0;
        let template_inner_w = template_card.width() - 48.0;
        let template_button_w = 160.0;
        let field_w = (template_inner_w - template_button_w - 24.0) / 2.0;
        let name_rect = Rect::from_min_size(
            egui::pos2(template_inner_x, template_card.top() + 84.0),
            Vec2::new(field_w, 40.0),
        );
        let category_rect = Rect::from_min_size(
            egui::pos2(name_rect.right() + 12.0, template_card.top() + 84.0),
            Vec2::new(field_w, 40.0),
        );
        let save_rect = Rect::from_min_size(
            egui::pos2(category_rect.right() + 12.0, template_card.top() + 84.0),
            Vec2::new(template_button_w, 40.0),
        );
        if template_card.intersects(name_rect) {
            crate::proto_appearance::appearance_input(
                ui,
                name_rect,
                &mut self.prompt_template_name,
                "模板名称，可留空自动生成",
                "prompt-template-name",
                &theme,
                None,
            );
        }
        if template_card.intersects(category_rect) {
            crate::proto_appearance::appearance_input(
                ui,
                category_rect,
                &mut self.prompt_template_category,
                "模板分类，例如：人物、画风、质量词",
                "prompt-template-category",
                &theme,
                None,
            );
        }
        if self.prompt_button(
            ctx,
            ui,
            &painter,
            save_rect,
            "保存组合模板",
            Some("Bookmark"),
            true,
            !combined_result.is_empty(),
            "prompt-save-template",
            &theme,
        ) {
            self.save_prompt_template("other");
        }
        y += template_h + 24.0;

        if filter_changed {
            self.refresh_prompt_filter();
            self.persist_prompt_state();
        }
        let content_bottom = (y + scroll).max(main_rect.top() + 24.0);
        let max_scroll = (content_bottom - (main_rect.bottom() - 24.0)).max(0.0);
        self.prompt_max_scroll = max_scroll;
        self.prompt_scroll = self.prompt_scroll.clamp(0.0, max_scroll);
        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(main_rect.right() - 8.0, main_rect.top() + 8.0),
                Vec2::new(4.0, main_rect.height() - 16.0),
            );
            widgets::fill_rounded(&painter, track, 2.0, theme.muted().gamma_multiply(0.4));
            let thumb_h = widgets::scrollbar_thumb_height(
                track.height(),
                main_rect.height(),
                content_bottom - main_rect.top(),
                24.0,
            );
            let thumb_y = track.top()
                + (track.height() - thumb_h) * (self.prompt_scroll / max_scroll).clamp(0.0, 1.0);
            widgets::fill_rounded(
                &painter,
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(4.0, thumb_h)),
                2.0,
                theme.muted_fg().gamma_multiply(0.6),
            );
        }
    }

    fn draw_prompt_editor_card(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        kind: PromptEditorTab,
        theme: &Theme,
    ) {
        let (mut base, mut parts, mut quick) = match kind {
            PromptEditorTab::Positive => (
                self.prompt_positive_base.clone(),
                self.prompt_positive_parts.clone(),
                self.prompt_positive_quick.clone(),
            ),
            PromptEditorTab::Negative => (
                self.prompt_negative_base.clone(),
                self.prompt_negative_parts.clone(),
                self.prompt_negative_quick.clone(),
            ),
        };
        let is_positive = kind == PromptEditorTab::Positive;
        let accent = if is_positive {
            theme.primary()
        } else {
            Color32::from_rgb(244, 63, 94)
        };
        let title = if is_positive {
            "正向编辑区"
        } else {
            "反向编辑区"
        };
        let description = if is_positive {
            "支持基础 Prompt、预设词包、手动补充和词条排序。"
        } else {
            "用于整理负向 Prompt，支持预设词包和手动词条补充。"
        };
        let base_label = if is_positive {
            "基础正向 Prompt"
        } else {
            "基础反向 Prompt"
        };
        let base_placeholder = if is_positive {
            "可直接粘贴当前项目的正向 Prompt，或者在下方继续拼装。"
        } else {
            "可直接粘贴当前项目的反向 Prompt，或者在下方继续拼装。"
        };
        let result_label = if is_positive {
            "正向结果"
        } else {
            "反向结果"
        };
        let result_placeholder = if is_positive {
            "正向结果会显示在这里"
        } else {
            "反向结果会显示在这里"
        };
        let empty_parts = if is_positive {
            "还没有加入正向词条。"
        } else {
            "还没有加入反向词条。"
        };
        let packs = if is_positive {
            &POSITIVE_PACKS[..]
        } else {
            &NEGATIVE_PACKS[..]
        };
        let result = combine_prompt(&base, &parts);

        widgets::fill_rounded(painter, rect, 16.0, theme.card());
        widgets::stroke_rounded(painter, rect, 16.0, theme.border(), 1.0);
        let inner_x = rect.left() + 24.0;
        let inner_w = rect.width() - 48.0;
        painter.text(
            egui::pos2(inner_x, rect.top() + 30.0),
            Align2::LEFT_CENTER,
            title,
            fonts::bold(18.0),
            accent,
        );
        painter.text(
            egui::pos2(inner_x, rect.top() + 54.0),
            Align2::LEFT_CENTER,
            description,
            fonts::regular(12.0),
            theme.muted_fg(),
        );
        let mut button_x = rect.right() - 24.0;
        let header_buttons: [(&str, &str, bool); 4] = if is_positive {
            [
                ("存为正向模板", "prompt-save-positive", true),
                ("复制正向", "prompt-copy-positive", false),
                ("清空", "prompt-clear-positive", false),
                ("去重", "prompt-dedupe-positive", false),
            ]
        } else {
            [
                ("存为反向模板", "prompt-save-negative", true),
                ("复制反向", "prompt-copy-negative", false),
                ("清空", "prompt-clear-negative", false),
                ("去重", "prompt-dedupe-negative", false),
            ]
        };
        for (label, id, primary) in header_buttons {
            let w = self.prompt_button_width(painter, label, None);
            let button_rect = Rect::from_min_size(
                egui::pos2(button_x - w, rect.top() + 24.0),
                Vec2::new(w, 32.0),
            );
            let enabled = match id {
                "prompt-dedupe-positive" | "prompt-dedupe-negative" => parts.len() >= 2,
                "prompt-clear-positive" | "prompt-clear-negative" => {
                    !base.trim().is_empty() || !parts.is_empty()
                }
                "prompt-copy-positive" | "prompt-copy-negative" => !result.is_empty(),
                "prompt-save-positive" | "prompt-save-negative" => !result.is_empty(),
                _ => true,
            };
            if self.prompt_button(
                ctx,
                ui,
                painter,
                button_rect,
                label,
                None,
                primary,
                enabled,
                id,
                theme,
            ) {
                match id {
                    "prompt-save-positive" => self.save_prompt_template("positive"),
                    "prompt-save-negative" => self.save_prompt_template("negative"),
                    "prompt-copy-positive" | "prompt-copy-negative" => {
                        ctx.copy_text(result.clone());
                        self.set_status(if is_positive {
                            "正向 Prompt 已复制到剪贴板"
                        } else {
                            "反向 Prompt 已复制到剪贴板"
                        });
                    }
                    "prompt-clear-positive" | "prompt-clear-negative" => {
                        base.clear();
                        parts.clear();
                        quick.clear();
                    }
                    "prompt-dedupe-positive" | "prompt-dedupe-negative" => {
                        let mut seen = std::collections::HashSet::new();
                        parts.retain(|part| {
                            let key = normalize_prompt_key(&part.text);
                            !key.is_empty() && seen.insert(key)
                        });
                    }
                    _ => {}
                }
            }
            button_x -= w + 8.0;
        }

        let mut y = rect.top() + 88.0;
        painter.text(
            egui::pos2(inner_x, y + 8.0),
            Align2::LEFT_CENTER,
            base_label,
            fonts::bold(12.0),
            theme.fg(),
        );
        let base_rect =
            Rect::from_min_size(egui::pos2(inner_x, y + 20.0), Vec2::new(inner_w, 120.0));
        if rect.intersects(base_rect) {
            self.prompt_textarea(
                ui,
                base_rect,
                &mut base,
                base_placeholder,
                if is_positive {
                    "prompt-positive-base"
                } else {
                    "prompt-negative-base"
                },
                theme,
                false,
            );
        }
        y += 140.0 + 16.0;

        painter.text(
            egui::pos2(inner_x, y + 10.0),
            Align2::LEFT_CENTER,
            "常用预设词包",
            fonts::bold(13.0),
            theme.fg(),
        );
        let mut pack_x = inner_x + 96.0;
        let mut pack_action: Option<usize> = None;
        for (index, (_, name, _)) in packs.iter().enumerate() {
            let w = self.prompt_button_width(painter, name, None);
            let pack_rect = Rect::from_min_size(egui::pos2(pack_x, y), Vec2::new(w, 30.0));
            if self.prompt_button(
                ctx,
                ui,
                painter,
                pack_rect,
                name,
                None,
                false,
                true,
                ("prompt-pack", is_positive, index),
                theme,
            ) {
                pack_action = Some(index);
            }
            pack_x += w + 8.0;
        }
        if let Some(index) = pack_action {
            let terms = packs[index].2;
            let mut seen: std::collections::HashSet<String> = parts
                .iter()
                .map(|part| normalize_prompt_key(&part.text))
                .collect();
            let mut added = 0usize;
            for term in terms {
                let key = normalize_prompt_key(term);
                if key.is_empty() || !seen.insert(key) {
                    continue;
                }
                self.prompt_part_seq += 1;
                parts.push(PromptPart {
                    key: format!("manual-{}", self.prompt_part_seq),
                    text: (*term).to_owned(),
                    text_zh: String::new(),
                });
                added += 1;
            }
            if added == 0 {
                self.set_status(format!("{} 词包没有新增词条", packs[index].1));
            }
        }
        y += 50.0 + 12.0;

        let add_label = if is_positive {
            "添加到正向"
        } else {
            "添加到反向"
        };
        let add_w = self.prompt_button_width(painter, add_label, Some("Plus"));
        let quick_rect = Rect::from_min_size(
            egui::pos2(inner_x, y),
            Vec2::new(inner_w - add_w - 8.0, 40.0),
        );
        if rect.intersects(quick_rect) {
            crate::proto_appearance::appearance_input(
                ui,
                quick_rect,
                &mut quick,
                if is_positive {
                    "手动补充正向词条，支持逗号、换行分隔。"
                } else {
                    "手动补充反向词条，支持逗号、换行分隔。"
                },
                if is_positive {
                    "prompt-positive-quick"
                } else {
                    "prompt-negative-quick"
                },
                theme,
                None,
            );
        }
        let add_rect = Rect::from_min_size(
            egui::pos2(quick_rect.right() + 8.0, y),
            Vec2::new(add_w, 40.0),
        );
        if self.prompt_button(
            ctx,
            ui,
            painter,
            add_rect,
            add_label,
            Some("Plus"),
            true,
            true,
            if is_positive {
                "prompt-add-positive-quick"
            } else {
                "prompt-add-negative-quick"
            },
            theme,
        ) {
            let terms = parse_manual_terms(&quick);
            if terms.is_empty() {
                self.set_status("没有可添加的手动词条");
            } else {
                for term in terms {
                    self.prompt_part_seq += 1;
                    parts.push(PromptPart {
                        key: format!("manual-{}", self.prompt_part_seq),
                        text: term,
                        text_zh: String::new(),
                    });
                }
                quick.clear();
            }
        }
        y += 40.0 + 16.0;

        painter.text(
            egui::pos2(inner_x, y + 10.0),
            Align2::LEFT_CENTER,
            if is_positive {
                "已选正向词条"
            } else {
                "已选反向词条"
            },
            fonts::bold(13.0),
            accent,
        );
        let count_badge = Rect::from_min_size(
            egui::pos2(inner_x + inner_w - 52.0, y),
            Vec2::new(52.0, 22.0),
        );
        widgets::fill_rounded(painter, count_badge, 11.0, theme.secondary());
        painter.text(
            count_badge.center(),
            Align2::CENTER_CENTER,
            format!("{} 条", parts.len()),
            fonts::regular(11.0),
            theme.muted_fg(),
        );
        y += 20.0;
        let (part_rects, parts_h) = self.prompt_parts_layout(painter, &parts, inner_w);
        let container = Rect::from_min_size(egui::pos2(inner_x, y), Vec2::new(inner_w, parts_h));
        if parts.is_empty() {
            widgets::stroke_rounded(painter, container, 14.0, theme.border(), 1.0);
            painter.text(
                egui::pos2(container.left() + 16.0, container.center().y),
                Align2::LEFT_CENTER,
                empty_parts,
                fonts::regular(13.0),
                theme.muted_fg(),
            );
        } else {
            widgets::fill_rounded(painter, container, 14.0, theme.muted().gamma_multiply(0.18));
            widgets::stroke_rounded(painter, container, 14.0, theme.border(), 1.0);
            let mut part_action: Option<(usize, u8)> = None;
            for (rel_rect, index) in &part_rects {
                let chip = Rect::from_min_size(
                    egui::pos2(
                        container.left() + 12.0 + rel_rect.left(),
                        container.top() + 12.0 + rel_rect.top(),
                    ),
                    rel_rect.size(),
                );
                widgets::fill_rounded(painter, chip, 12.0, theme.background());
                widgets::stroke_rounded(painter, chip, 12.0, accent.gamma_multiply(0.25), 1.0);
                let part = &parts[*index];
                let title = if part.text.is_empty() {
                    part.text_zh.clone()
                } else {
                    part.text.clone()
                };
                let text_w = chip.width() - 16.0 - 66.0 - 8.0;
                let title_galley =
                    widgets::single_line(painter, &title, fonts::bold(13.0), accent, text_w);
                painter.galley(
                    egui::pos2(chip.left() + 10.0, chip.top() + 8.0),
                    title_galley,
                    accent,
                );
                if !part.text_zh.is_empty() && part.text_zh != part.text {
                    let zh_galley = widgets::single_line(
                        painter,
                        &part.text_zh,
                        fonts::regular(11.0),
                        theme.muted_fg(),
                        text_w,
                    );
                    painter.galley(
                        egui::pos2(chip.left() + 10.0, chip.top() + 26.0),
                        zh_galley,
                        theme.muted_fg(),
                    );
                }
                let controls = Rect::from_min_size(
                    egui::pos2(chip.right() - 8.0 - 62.0, chip.center().y - 11.0),
                    Vec2::new(62.0, 22.0),
                );
                widgets::fill_rounded(painter, controls, 6.0, theme.muted().gamma_multiply(0.5));
                for (offset, icon, action, enabled) in [
                    (0.0, "ChevronUp", 0u8, *index > 0),
                    (21.0, "ChevronDown", 1u8, *index + 1 < parts.len()),
                    (42.0, "X", 2u8, true),
                ] {
                    let control_rect = Rect::from_min_size(
                        egui::pos2(controls.left() + 1.0 + offset, controls.top() + 1.0),
                        Vec2::splat(20.0),
                    );
                    let response = ui.interact(
                        control_rect,
                        Id::unique(("prompt-part-ctrl", is_positive, index, action)),
                        if enabled {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    if enabled && response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        widgets::fill_rounded(painter, control_rect, 5.0, theme.background());
                    }
                    self.paint_icon(
                        ctx,
                        painter,
                        icon,
                        Rect::from_center_size(control_rect.center(), Vec2::splat(12.0)),
                        if enabled {
                            theme.muted_fg()
                        } else {
                            theme.muted_fg().gamma_multiply(0.4)
                        },
                    );
                    if enabled && response.clicked() {
                        part_action = Some((*index, action));
                    }
                }
            }
            if let Some((index, action)) = part_action {
                match action {
                    0 if index > 0 => parts.swap(index, index - 1),
                    1 if index + 1 < parts.len() => parts.swap(index, index + 1),
                    2 => {
                        parts.remove(index);
                    }
                    _ => {}
                }
            }
        }
        y += parts_h + 16.0;

        painter.text(
            egui::pos2(inner_x, y + 8.0),
            Align2::LEFT_CENTER,
            result_label,
            fonts::bold(12.0),
            theme.fg(),
        );
        let result_rect =
            Rect::from_min_size(egui::pos2(inner_x, y + 20.0), Vec2::new(inner_w, 120.0));
        widgets::fill_rounded(painter, result_rect, 12.0, theme.background());
        widgets::stroke_rounded(
            painter,
            result_rect,
            12.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        if result.is_empty() {
            painter.text(
                egui::pos2(result_rect.left() + 12.0, result_rect.top() + 14.0),
                Align2::LEFT_TOP,
                result_placeholder,
                fonts::regular(13.0),
                theme.muted_fg(),
            );
        } else {
            let galley = widgets::wrapped_lh(
                painter,
                &result,
                fonts::regular(13.0),
                theme.fg(),
                inner_w - 24.0,
                5,
                24.0,
            );
            let clip_painter = painter.with_clip_rect(result_rect.shrink(10.0));
            clip_painter.galley(
                egui::pos2(result_rect.left() + 12.0, result_rect.top() + 10.0),
                galley,
                theme.fg(),
            );
        }

        match kind {
            PromptEditorTab::Positive => {
                self.prompt_positive_base = base;
                self.prompt_positive_parts = parts;
                self.prompt_positive_quick = quick;
            }
            PromptEditorTab::Negative => {
                self.prompt_negative_base = base;
                self.prompt_negative_parts = parts;
                self.prompt_negative_quick = quick;
            }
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
        let full = ctx.content_rect();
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
        let backdrop = ui.interact(full, Id::unique("prompt-tools-backdrop"), Sense::click());
        if backdrop.clicked() {
            let pos = ctx.input(|input| input.pointer.interact_pos());
            let inside_anchor = pos.map(|p| anchor.contains(p)).unwrap_or(false);
            let inside_popup = pos.map(|p| rect.contains(p)).unwrap_or(false);
            if inside_anchor || !inside_popup {
                self.prompt_tools_open = false;
                return;
            }
        }
        self.prompt_tools_rect = Some(rect);
        ui.interact(rect, Id::unique("prompt-tools-popup-body"), Sense::click());
        let painter = ui.painter().with_clip_rect(full);
        widgets::soft_shadow(&painter, rect, 14.0, 0.5);
        widgets::fill_glass_rounded(&painter, rect, 12.0, theme.card());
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
        ui.interact(
            full,
            egui::Id::unique("prompt-links-backdrop"),
            Sense::click(),
        );
        let anim_t = self.modal_anim_t;
        let painter = ui.painter().with_clip_rect(full);
        painter.rect_filled(full, 0.0, Color32::from_black_alpha((150.0 * anim_t) as u8));
        let card = Rect::from_center_size(full.center(), Vec2::new(520.0, 600.0))
            .translate(Vec2::new(0.0, (1.0 - anim_t) * 12.0));
        widgets::dialog_shadow(&painter, card, 10.0);
        widgets::fill_rounded(&painter, card, 10.0, theme.card());
        widgets::stroke_rounded(&painter, card, 10.0, theme.border(), 1.0);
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
