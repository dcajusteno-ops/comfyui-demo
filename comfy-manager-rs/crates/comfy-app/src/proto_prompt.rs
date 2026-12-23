use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::{GateScreen, PromptEditorTab, PrototypeApp};

struct PromptEntry {
    en: &'static str,
    zh: &'static str,
    category: &'static str,
}

const ENTRIES: &[PromptEntry] = &[
    PromptEntry {
        en: "masterpiece, best quality, very aesthetic, absurdres",
        zh: "杰作，最佳画质，高美学，超高分辨率",
        category: "画风技法",
    },
    PromptEntry {
        en: "1girl, solo, long hair, silver hair, blue eyes, looking at viewer",
        zh: "1 女孩，单人，长发，银发，蓝瞳，看向观众",
        category: "人物角色",
    },
    PromptEntry {
        en: "night sky, city lights, cinematic lighting, detailed background",
        zh: "夜空，城市灯光，电影感打光，精细背景",
        category: "场景氛围",
    },
    PromptEntry {
        en: "school uniform, pleated skirt, ribbon, white shirt",
        zh: "校服，百褶裙，丝带，白衬衫",
        category: "服装",
    },
    PromptEntry {
        en: "cherry blossoms, petals falling, wind, spring",
        zh: "樱花，花瓣飘落，风，春天",
        category: "自然与生物",
    },
    PromptEntry {
        en: "dynamic pose, arm up, floating hair, motion blur",
        zh: "动态姿势，抬手，飘动的头发，动态模糊",
        category: "动作姿态",
    },
    PromptEntry {
        en: "depth of field, bokeh, soft focus, film grain",
        zh: "景深，散景，柔焦，胶片颗粒",
        category: "画风技法",
    },
    PromptEntry {
        en: "watercolor, painterly, traditional media, pastel tones",
        zh: "水彩，绘画感，传统媒介，柔和色调",
        category: "画风技法",
    },
    PromptEntry {
        en: "detailed eyes, delicate features, blush, gentle smile",
        zh: "精细的眼睛，精致五官，脸红，温柔微笑",
        category: "人物角色",
    },
];

const CATEGORIES: &[(&str, &str)] = &[
    ("全部词条", "6,995"),
    ("人物角色", "2,103"),
    ("作品 IP", "1,420"),
    ("服装", "986"),
    ("场景氛围", "874"),
    ("动作姿态", "652"),
    ("物品道具", "438"),
    ("画风技法", "322"),
    ("未分类", "200"),
];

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

    pub fn draw_prompt(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let theme = self.theme.clone();
        let bg_painter = ui.painter().with_clip_rect(area);
        bg_painter.rect_filled(area, 0.0, theme.background());

        let sidebar_rect = Rect::from_min_size(area.min, Vec2::new(240.0, area.height()));
        let main_rect = Rect::from_min_max(egui::pos2(sidebar_rect.right(), area.top()), area.max);
        self.draw_sidebar(ctx, ui, sidebar_rect, "提示词助手");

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
            "NAI4 词库 6,995 条 · 我的词库 42 条 · 模板 3 个",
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
        let _ = self.pill_button(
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
        );
        let _ = self.pill_button(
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
        );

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
        let mut row_y = left_pane.top() + 44.0;
        for (index, (name, count)) in CATEGORIES.iter().enumerate() {
            let row = Rect::from_min_size(
                egui::pos2(left_pane.left() + 8.0, row_y),
                Vec2::new(left_pane.width() - 16.0, 32.0),
            );
            let response = ui.interact(row, Id::unique(("prompt-cat", index)), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let active = index == 0;
            if active {
                widgets::fill_rounded(&painter, row, 8.0, theme.accent());
            } else if response.hovered() {
                widgets::fill_rounded(&painter, row, 8.0, theme.accent().gamma_multiply(0.55));
            }
            painter.text(
                egui::pos2(row.left() + 10.0, row.center().y),
                Align2::LEFT_CENTER,
                *name,
                if active {
                    fonts::bold(12.5)
                } else {
                    fonts::regular(12.5)
                },
                if active { theme.fg() } else { theme.muted_fg() },
            );
            painter.text(
                egui::pos2(row.right() - 8.0, row.center().y),
                Align2::RIGHT_CENTER,
                *count,
                fonts::mono(10.5),
                theme.muted_fg(),
            );
            row_y += 34.0;
        }

        // ---- middle pane: entries ----
        let m_left = middle_pane.left() + 16.0;
        let m_right = middle_pane.right() - 16.0;
        painter.text(
            egui::pos2(m_left, middle_pane.top() + 22.0),
            Align2::LEFT_CENTER,
            "全部词条",
            fonts::bold(14.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(m_left + 64.0, middle_pane.top() + 23.0),
            Align2::LEFT_CENTER,
            "6,995",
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

        let rows_top = middle_pane.top() + 88.0;
        let footer_h = 42.0;
        let rows_bottom = middle_pane.bottom() - footer_h;
        let visible_rows = ((rows_bottom - rows_top) / 66.0).floor().max(1.0) as usize;
        for (index, entry) in ENTRIES.iter().enumerate().take(visible_rows) {
            let row = Rect::from_min_size(
                egui::pos2(m_left - 6.0, rows_top + index as f32 * 66.0),
                Vec2::new(m_right - m_left + 12.0, 62.0),
            );
            let response = ui.interact(row, Id::unique(("prompt-entry", index)), Sense::click());
            let hovered = response.hovered();
            if hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let selected = index == self.prompt_selected;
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
                entry.en,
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
            let zh = widgets::single_line(
                &painter,
                entry.zh,
                fonts::regular(11.0),
                theme.muted_fg(),
                text_w,
            );
            painter.galley(
                egui::pos2(row.left() + 10.0, row.bottom() - 22.0),
                zh,
                theme.muted_fg(),
            );

            // right meta: star + category badge
            let star_center = egui::pos2(row.right() - 20.0, row.top() + 20.0);
            let star_color = if index % 3 == 0 {
                Color32::from_rgb(251, 191, 36)
            } else {
                theme.muted_fg()
            };
            self.paint_icon(
                ctx,
                &painter,
                "Star",
                Rect::from_center_size(star_center, Vec2::splat(14.0)),
                star_color,
            );
            let badge_rect = Rect::from_min_size(
                egui::pos2(row.right() - 78.0, row.bottom() - 30.0),
                Vec2::new(64.0, 18.0),
            );
            widgets::fill_rounded(&painter, badge_rect, 6.0, theme.muted());
            painter.text(
                badge_rect.center(),
                Align2::CENTER_CENTER,
                entry.category,
                fonts::regular(10.0),
                theme.fg().gamma_multiply(0.72),
            );

            if response.clicked() {
                self.prompt_selected = index;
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
                target.push_str(entry.en);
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
            format!("第 1 / {} 页 · 每页 12 条", ENTRIES.len().div_ceil(12)),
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
        let _ = self.pill_button(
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
        );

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
        for (index, (name, content)) in TEMPLATES.iter().enumerate() {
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
                *name,
                fonts::bold(12.0),
                theme.fg(),
            );
            let preview = widgets::single_line(
                &painter,
                content,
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
                self.prompt_positive = (*content).to_owned();
                self.prompt_editor = PromptEditorTab::Positive;
            }
            template_y += 62.0;
        }

        // keep the gate from being re-triggered accidentally in the same frame
        let _ = GateScreen::Gallery;
    }
}
