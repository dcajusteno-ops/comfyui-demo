use egui::{Align2, Color32, Context, Id, Rect, Sense, Ui, Vec2};

use comfy_core::auto_rules::{
    delete_auto_rule, load_auto_rules_store, run_auto_rules_with_progress, save_auto_rules_store,
    set_auto_rules_enabled, AutoRule, AutoRuleAction, AutoRuleCondition, AutoRulesRunProgress,
    AutoRulesRunSummary, AutoRulesStore, AUTO_RULE_ACTION_TYPES, AUTO_RULE_FIELDS,
    AUTO_RULE_OPERATORS,
};
use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::{Modal, PrototypeApp};

pub enum AutoRulesRunEvent {
    Progress(AutoRulesRunProgress),
    Finished {
        summary: AutoRulesRunSummary,
        store: AutoRulesStore,
    },
    Failed(String),
}

pub(crate) fn field_label(value: &str) -> &'static str {
    match value {
        "model" => "模型",
        "sampler" => "采样器",
        "lora" => "LoRA",
        "dimensions" => "尺寸",
        "filename" => "文件名",
        "prompt" => "提示词",
        "negative" => "反向提示词",
        _ => "模型",
    }
}

pub(crate) fn operator_label(value: &str) -> &'static str {
    match value {
        "equals" => "等于",
        "starts_with" => "开头是",
        "ends_with" => "结尾是",
        _ => "包含",
    }
}

pub(crate) fn action_label(value: &str) -> &'static str {
    match value {
        "add_favorite_group" => "加入收藏分组",
        "move_to_folder" => "移动到文件夹",
        _ => "添加标签",
    }
}

pub(crate) fn match_mode_label(value: &str) -> &'static str {
    if value == "any" {
        "满足任一条件"
    } else {
        "满足全部条件"
    }
}

pub(crate) fn cycle_option(options: &[&str], current: &str) -> String {
    match options.iter().position(|value| *value == current) {
        Some(index) if index + 1 < options.len() => options[index + 1].to_owned(),
        _ => options.first().copied().unwrap_or_default().to_owned(),
    }
}

fn short_time(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return "尚未运行".to_owned();
    }
    trimmed
        .chars()
        .take(16)
        .collect::<String>()
        .replace('T', " ")
}

impl PrototypeApp {
    fn rule_switch(&mut self, ctx: &Context, ui: &mut Ui, rect: Rect, on: bool, id: &str) -> bool {
        let painter = ui.painter().clone();
        self.rule_switch_painter(ctx, ui, &painter, rect, on, id, rect)
    }

    #[allow(clippy::too_many_arguments)]
    fn rule_switch_painter(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        on: bool,
        id: &str,
        clip: Rect,
    ) -> bool {
        let theme = self.theme.clone();
        let response = ui.interact(
            rect.intersect(clip),
            Id::unique(("rule-switch", id)),
            Sense::click(),
        );
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let fill = if on { theme.primary() } else { theme.muted() };
        widgets::fill_rounded(painter, rect, rect.height() / 2.0, fill);
        let knob = rect.height() - 4.0;
        let knob_x = if on {
            rect.right() - knob / 2.0 - 2.0
        } else {
            rect.left() + knob / 2.0 + 2.0
        };
        painter.circle_filled(
            egui::pos2(knob_x, rect.center().y),
            knob / 2.0,
            if on { theme.primary_fg() } else { theme.card() },
        );
        response.clicked()
    }

    #[allow(clippy::too_many_arguments)]
    fn rule_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        primary: bool,
        enabled: bool,
        danger: bool,
        id: &str,
    ) -> bool {
        let painter = ui.painter().clone();
        self.rule_button_painter(
            ctx, ui, &painter, rect, label, primary, enabled, danger, id, rect,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn rule_button_painter(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        label: &str,
        primary: bool,
        enabled: bool,
        danger: bool,
        id: &str,
        clip: Rect,
    ) -> bool {
        let theme = self.theme.clone();
        let response = ui.interact(
            rect.intersect(clip),
            Id::unique(("rule-btn", id)),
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
        let (fill, fg, border) = if !enabled {
            (
                theme.secondary().gamma_multiply(0.55),
                theme.muted_fg().gamma_multiply(0.7),
                Some(theme.tokens.input.to_color32().gamma_multiply(0.5)),
            )
        } else if danger {
            (
                Color32::from_rgb(185, 28, 28),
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
                    theme.secondary()
                },
                theme.fg(),
                Some(theme.tokens.input.to_color32()),
            )
        };
        widgets::fill_rounded(painter, rect, 10.0, fill);
        if let Some(border) = border {
            widgets::stroke_rounded(painter, rect, 10.0, border, 1.0);
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            fonts::bold(11.5),
            fg,
        );
        enabled && response.clicked()
    }

    pub fn draw_rules(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let theme = self.theme.clone();
        let bg = ui.painter().with_clip_rect(area);
        if !theme.has_wallpaper {
            bg.rect_filled(area, 0.0, theme.background());
        }

        let sidebar_rect =
            Rect::from_min_size(area.min, Vec2::new(self.sidebar_width(), area.height()));
        let main_rect = Rect::from_min_max(egui::pos2(sidebar_rect.right(), area.top()), area.max);
        self.draw_sidebar(ctx, ui, sidebar_rect, "自动规则");

        let painter = ui.painter().with_clip_rect(main_rect);
        let pad = 24.0;
        let left = main_rect.left() + pad;
        let right = main_rect.right() - pad;
        let content_w = right - left;
        let top = main_rect.top() + 18.0;

        let badge_rect = Rect::from_min_size(egui::pos2(left, top), Vec2::new(96.0, 26.0));
        widgets::fill_rounded(&painter, badge_rect, 13.0, theme.secondary());
        widgets::stroke_rounded(
            &painter,
            badge_rect,
            13.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        self.paint_icon(
            ctx,
            &painter,
            "Workflow",
            Rect::from_center_size(
                egui::pos2(badge_rect.left() + 18.0, badge_rect.center().y),
                Vec2::splat(13.0),
            ),
            theme.muted_fg(),
        );
        painter.text(
            egui::pos2(badge_rect.left() + 31.0, badge_rect.center().y),
            Align2::LEFT_CENTER,
            "自动规则",
            fonts::bold(11.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left, top + 48.0),
            Align2::LEFT_CENTER,
            "自动整理规则",
            fonts::bold(22.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(left, top + 74.0),
            Align2::LEFT_CENTER,
            "根据模型、采样器、LoRA、尺寸、文件名或提示词自动打标签、加入收藏分组或移动到文件夹。",
            fonts::regular(12.0),
            theme.muted_fg(),
        );

        let new_rect = Rect::from_min_size(
            egui::pos2(right - 104.0, top + 12.0),
            Vec2::new(104.0, 34.0),
        );
        let run_rect = Rect::from_min_size(
            egui::pos2(new_rect.left() - 10.0 - 104.0, top + 12.0),
            Vec2::new(104.0, 34.0),
        );
        let toggle_rect = Rect::from_min_size(
            egui::pos2(run_rect.left() - 12.0 - 44.0, top + 20.0),
            Vec2::new(44.0, 22.0),
        );
        let toggle_label_x = toggle_rect.left() - 10.0;
        painter.text(
            egui::pos2(toggle_label_x, toggle_rect.center().y),
            Align2::RIGHT_CENTER,
            if self.auto_rules.enabled {
                "自动规则已启用"
            } else {
                "自动规则已停用"
            },
            fonts::regular(11.5),
            theme.muted_fg(),
        );
        if self.rule_switch(
            ctx,
            ui,
            toggle_rect,
            self.auto_rules.enabled,
            "global-enabled",
        ) {
            match set_auto_rules_enabled(&self.data_dir, !self.auto_rules.enabled) {
                Ok(store) => {
                    self.auto_rules = store;
                    self.set_status(if self.auto_rules.enabled {
                        "已启用自动规则"
                    } else {
                        "已停用自动规则"
                    });
                }
                Err(error) => self.set_status(format!("保存自动规则失败：{error}")),
            }
            ctx.request_repaint();
        }
        if self.rule_button(ctx, ui, new_rect, "新建规则", false, true, false, "new") {
            self.modal = Some(default_rule_editor());
        }
        if self.rule_button(
            ctx,
            ui,
            run_rect,
            if self.auto_rules_running {
                "执行中…"
            } else {
                "立即运行"
            },
            true,
            !self.auto_rules_running,
            false,
            "run",
        ) && !self.auto_rules_running
        {
            self.start_auto_rules_run(ctx);
        }

        let enabled_count = self
            .auto_rules
            .rules
            .iter()
            .filter(|rule| rule.enabled)
            .count();
        let summary_text = if let Some(summary) = &self.auto_rules_summary {
            format!(
                "共 {} 条规则 · 已启用 {} 条 · 上次运行：处理 {} 张，匹配 {}，更新 {}，错误 {}",
                self.auto_rules.rules.len(),
                enabled_count,
                summary.processed_count,
                summary.matched_count,
                summary.updated_count,
                summary.error_count
            )
        } else {
            format!(
                "共 {} 条规则 · 已启用 {} 条 · 规则文件：data/auto-rules.json",
                self.auto_rules.rules.len(),
                enabled_count
            )
        };
        painter.text(
            egui::pos2(left, top + 106.0),
            Align2::LEFT_CENTER,
            summary_text,
            fonts::regular(11.5),
            theme.muted_fg(),
        );

        let latest_run = self
            .auto_rules
            .rules
            .iter()
            .filter(|rule| !rule.last_run_at.trim().is_empty())
            .max_by(|left, right| left.last_run_at.cmp(&right.last_run_at))
            .map(|rule| short_time(&rule.last_run_at))
            .unwrap_or_else(|| "暂无记录".to_owned());
        let failed_count = self
            .auto_rules
            .rules
            .iter()
            .filter(|rule| rule.last_status == "error")
            .count();
        let stat_gap = 12.0;
        let stat_w = ((content_w - stat_gap * 3.0) / 4.0).max(120.0);
        let stat_y = top + 126.0;
        let stat_h = 72.0;
        let stats = [
            ("规则总数", self.auto_rules.rules.len().to_string()),
            ("已启用", enabled_count.to_string()),
            ("最近执行", latest_run),
            ("最近失败", failed_count.to_string()),
        ];
        for (index, (label, value)) in stats.iter().enumerate() {
            let card = Rect::from_min_size(
                egui::pos2(left + index as f32 * (stat_w + stat_gap), stat_y),
                Vec2::new(stat_w, stat_h),
            );
            widgets::fill_rounded(&painter, card, tokens::RADIUS_XL, theme.card());
            widgets::stroke_rounded(
                &painter,
                card,
                tokens::RADIUS_XL,
                theme.border().gamma_multiply(0.8),
                1.0,
            );
            painter.text(
                egui::pos2(card.left() + 14.0, card.top() + 20.0),
                Align2::LEFT_CENTER,
                *label,
                fonts::regular(11.0),
                theme.muted_fg(),
            );
            let value_galley = widgets::single_line(
                &painter,
                value,
                if index == 2 {
                    fonts::bold(13.0)
                } else {
                    fonts::bold(20.0)
                },
                theme.fg(),
                stat_w - 28.0,
            );
            painter.galley(
                egui::pos2(card.left() + 14.0, card.top() + 42.0),
                value_galley,
                theme.fg(),
            );
        }

        let mut search_y = stat_y + stat_h + 12.0;
        if let Some(progress) = self.auto_rules_progress.clone() {
            let progress_rect =
                Rect::from_min_size(egui::pos2(left, search_y), Vec2::new(content_w, 86.0));
            widgets::fill_rounded(&painter, progress_rect, tokens::RADIUS_XL, theme.card());
            widgets::stroke_rounded(
                &painter,
                progress_rect,
                tokens::RADIUS_XL,
                theme.border().gamma_multiply(0.8),
                1.0,
            );
            let title =
                if progress.running || progress.stage == "started" || progress.stage == "running" {
                    "规则正在执行"
                } else if progress.stage == "failed" {
                    "本次执行异常结束"
                } else if progress.stage == "completed" {
                    "本次执行已完成"
                } else {
                    "规则执行进度"
                };
            let description = if !progress.current_rel_path.trim().is_empty() {
                format!("当前图片：{}", progress.current_rel_path)
            } else if !progress.message.trim().is_empty() {
                progress.message.clone()
            } else if progress.total_count > 0 {
                format!("准备处理 {} 张图片", progress.total_count)
            } else {
                "等待开始".to_owned()
            };
            let percent = if progress.total_count == 0 {
                0
            } else {
                ((progress.processed_count as f32 / progress.total_count as f32) * 100.0)
                    .round()
                    .clamp(0.0, 100.0) as u32
            };
            painter.text(
                egui::pos2(progress_rect.left() + 16.0, progress_rect.top() + 20.0),
                Align2::LEFT_CENTER,
                title,
                fonts::bold(13.0),
                theme.fg(),
            );
            let description_galley = widgets::single_line(
                &painter,
                &description,
                fonts::regular(11.0),
                theme.muted_fg(),
                progress_rect.width() - 160.0,
            );
            painter.galley(
                egui::pos2(progress_rect.left() + 16.0, progress_rect.top() + 34.0),
                description_galley,
                theme.muted_fg(),
            );
            painter.text(
                egui::pos2(progress_rect.right() - 16.0, progress_rect.top() + 22.0),
                Align2::RIGHT_CENTER,
                format!(
                    "{} / {} · {}%",
                    progress.processed_count, progress.total_count, percent
                ),
                fonts::mono(11.0),
                theme.muted_fg(),
            );
            let bar_rect = Rect::from_min_size(
                egui::pos2(progress_rect.left() + 16.0, progress_rect.top() + 54.0),
                Vec2::new(progress_rect.width() - 32.0, 8.0),
            );
            widgets::fill_rounded(&painter, bar_rect, 4.0, theme.muted());
            if percent > 0 {
                let fill_w = bar_rect.width() * (percent as f32 / 100.0);
                widgets::fill_rounded(
                    &painter,
                    Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height())),
                    4.0,
                    theme.primary(),
                );
            }
            let mut meta = format!(
                "命中 {} · 更新 {} · 失败 {}",
                progress.matched_count, progress.updated_count, progress.error_count
            );
            if !progress.current_rule_name.trim().is_empty() {
                meta.push_str(&format!(" · 当前规则 {}", progress.current_rule_name));
            }
            painter.text(
                egui::pos2(progress_rect.left() + 16.0, progress_rect.top() + 74.0),
                Align2::LEFT_CENTER,
                meta,
                fonts::regular(10.5),
                theme.muted_fg(),
            );
            search_y += 86.0 + 12.0;
        }
        let status_w = 150.0;
        let reset_w = 76.0;
        let search_rect = Rect::from_min_size(
            egui::pos2(left, search_y),
            Vec2::new((content_w - status_w - reset_w - 24.0).max(160.0), 36.0),
        );
        let reset_rect = Rect::from_min_size(
            egui::pos2(right - status_w - 12.0 - reset_w, search_y),
            Vec2::new(reset_w, 36.0),
        );
        let status_rect = Rect::from_min_size(
            egui::pos2(right - status_w, search_y),
            Vec2::new(status_w, 36.0),
        );
        widgets::fill_rounded(&painter, search_rect, 12.0, theme.secondary());
        widgets::stroke_rounded(
            &painter,
            search_rect,
            12.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        self.paint_icon(
            ctx,
            &painter,
            "Search",
            Rect::from_center_size(
                egui::pos2(search_rect.left() + 18.0, search_rect.center().y),
                Vec2::splat(14.0),
            ),
            theme.muted_fg(),
        );
        let mut search_child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    egui::pos2(search_rect.left() + 32.0, search_rect.top() + 8.0),
                    egui::pos2(search_rect.right() - 10.0, search_rect.bottom() - 8.0),
                ))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        search_child.add(
            egui::TextEdit::singleline(&mut self.rules_search)
                .id(Id::unique("rules-search"))
                .frame(egui::Frame::NONE)
                .desired_width(f32::INFINITY)
                .font(fonts::regular(13.0))
                .text_color(theme.fg())
                .hint_text(egui::RichText::new("搜索规则名、条件或动作").color(theme.muted_fg())),
        );
        let status_options = vec![
            "全部规则".to_owned(),
            "已启用".to_owned(),
            "已停用".to_owned(),
            "最近失败".to_owned(),
        ];
        let status_label = match self.rules_status_filter.as_str() {
            "enabled" => "已启用",
            "disabled" => "已停用",
            "failed" => "最近失败",
            _ => "全部规则",
        };
        if let Some(selected) = self.searchable_select(
            ctx,
            ui,
            status_rect,
            "rules-status-filter",
            status_label,
            "全部规则",
            &status_options,
            false,
            "",
        ) {
            self.rules_status_filter = match selected.as_str() {
                "已启用" => "enabled",
                "已停用" => "disabled",
                "最近失败" => "failed",
                _ => "all",
            }
            .to_owned();
        }
        if self.rule_button(
            ctx,
            ui,
            reset_rect,
            "重置筛选",
            false,
            true,
            false,
            "reset-filter",
        ) {
            self.rules_search.clear();
            self.rules_status_filter = "all".to_owned();
        }

        let list_rect = Rect::from_min_max(
            egui::pos2(left, search_y + 36.0 + 12.0),
            egui::pos2(right, main_rect.bottom() - 18.0),
        );
        let card_h = 104.0;
        let gap = 12.0;
        let query = self.rules_search.trim().to_lowercase();
        let status_filter = self.rules_status_filter.clone();
        let rules: Vec<AutoRule> = self
            .auto_rules
            .rules
            .iter()
            .filter(|rule| {
                let matches_status = match status_filter.as_str() {
                    "enabled" => rule.enabled,
                    "disabled" => !rule.enabled,
                    "failed" => rule.last_status == "error",
                    _ => true,
                };
                if !matches_status {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                let condition_text = rule
                    .conditions
                    .iter()
                    .map(|condition| {
                        format!(
                            "{} {} {}",
                            condition.field, condition.operator, condition.value
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let action_text = rule
                    .actions
                    .iter()
                    .map(|action| format!("{} {}", action.action_type, action.value))
                    .collect::<Vec<_>>()
                    .join(" ");
                rule.name.to_lowercase().contains(&query)
                    || condition_text.to_lowercase().contains(&query)
                    || action_text.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();
        let content_h = rules.len() as f32 * (card_h + gap);
        let max_scroll = (content_h - list_rect.height()).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if list_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.rules_scroll = (self.rules_scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        self.rules_scroll = self.rules_scroll.clamp(0.0, max_scroll);
        let list_painter = ui.painter().with_clip_rect(list_rect);
        if !rules.is_empty() {
            self.draw_content_glass(&list_painter, list_rect);
        }

        if rules.is_empty() {
            list_painter.text(
                list_rect.center(),
                Align2::CENTER_CENTER,
                if self.auto_rules.rules.is_empty() {
                    "还没有自动规则，点击「新建规则」创建第一条规则。"
                } else {
                    "当前筛选条件下没有规则。"
                },
                fonts::regular(12.5),
                theme.muted_fg(),
            );
            return;
        }

        let mut toggle_rule: Option<(usize, bool)> = None;
        let mut edit_rule: Option<AutoRule> = None;
        let mut delete_rule: Option<AutoRule> = None;
        let content_top = list_rect.top() - self.rules_scroll;
        for (index, rule) in rules.iter().enumerate() {
            let card_rect = Rect::from_min_size(
                egui::pos2(left, content_top + index as f32 * (card_h + gap)),
                Vec2::new(content_w, card_h),
            );
            if card_rect.bottom() < list_rect.top() - 4.0
                || card_rect.top() > list_rect.bottom() + 4.0
            {
                continue;
            }
            widgets::fill_rounded(&list_painter, card_rect, tokens::RADIUS_XL, theme.card());
            widgets::stroke_rounded(
                &list_painter,
                card_rect,
                tokens::RADIUS_XL,
                theme.border().gamma_multiply(0.8),
                1.0,
            );
            let switch_rect = Rect::from_min_size(
                egui::pos2(card_rect.left() + 16.0, card_rect.top() + 18.0),
                Vec2::new(38.0, 20.0),
            );
            if self.rule_switch_painter(
                ctx,
                ui,
                &list_painter,
                switch_rect,
                rule.enabled,
                &format!("rule-{}", rule.id),
                list_rect,
            ) {
                toggle_rule = Some((index, !rule.enabled));
            }
            let name_galley = widgets::single_line(
                &list_painter,
                &rule.name,
                fonts::bold(14.0),
                theme.fg(),
                content_w - 260.0,
            );
            list_painter.galley(
                egui::pos2(card_rect.left() + 64.0, card_rect.top() + 15.0),
                name_galley,
                theme.fg(),
            );
            let status = if rule.last_status.is_empty() {
                "idle"
            } else {
                rule.last_status.as_str()
            };
            let (status_label, status_color) = match status {
                "success" => ("成功", Color32::from_rgb(74, 222, 128)),
                "error" => ("失败", Color32::from_rgb(248, 113, 113)),
                _ => ("待运行", theme.muted_fg()),
            };
            let status_rect = Rect::from_min_size(
                egui::pos2(card_rect.left() + 64.0, card_rect.top() + 36.0),
                Vec2::new(54.0, 18.0),
            );
            widgets::fill_rounded(
                &list_painter,
                status_rect,
                9.0,
                status_color.gamma_multiply(0.16),
            );
            list_painter.text(
                status_rect.center(),
                Align2::CENTER_CENTER,
                status_label,
                fonts::regular(10.0),
                status_color,
            );
            list_painter.text(
                egui::pos2(status_rect.right() + 8.0, status_rect.center().y),
                Align2::LEFT_CENTER,
                match_mode_label(&rule.match_mode),
                fonts::regular(10.5),
                theme.muted_fg(),
            );
            let condition_text = rule
                .conditions
                .iter()
                .map(|condition| {
                    format!(
                        "{} {}「{}」",
                        field_label(&condition.field),
                        operator_label(&condition.operator),
                        condition.value
                    )
                })
                .collect::<Vec<_>>()
                .join(if rule.match_mode == "any" {
                    " 或 "
                } else {
                    " 且 "
                });
            let action_text = rule
                .actions
                .iter()
                .map(|action| format!("{}「{}」", action_label(&action.action_type), action.value))
                .collect::<Vec<_>>()
                .join(" → ");
            let cond_galley = widgets::single_line(
                &list_painter,
                &format!("条件：{condition_text}"),
                fonts::regular(11.5),
                theme.muted_fg(),
                content_w - 260.0,
            );
            list_painter.galley(
                egui::pos2(card_rect.left() + 64.0, card_rect.top() + 60.0),
                cond_galley,
                theme.muted_fg(),
            );
            let action_galley = widgets::single_line(
                &list_painter,
                &format!("动作：{action_text}"),
                fonts::regular(11.5),
                theme.fg().gamma_multiply(0.85),
                content_w - 260.0,
            );
            list_painter.galley(
                egui::pos2(card_rect.left() + 64.0, card_rect.top() + 79.0),
                action_galley,
                theme.fg(),
            );

            let delete_rect = Rect::from_min_size(
                egui::pos2(card_rect.right() - 16.0 - 58.0, card_rect.top() + 16.0),
                Vec2::new(58.0, 28.0),
            );
            let edit_rect = Rect::from_min_size(
                egui::pos2(delete_rect.left() - 8.0 - 58.0, card_rect.top() + 16.0),
                Vec2::new(58.0, 28.0),
            );
            if self.rule_button_painter(
                ctx,
                ui,
                &list_painter,
                edit_rect,
                "编辑",
                false,
                true,
                false,
                &format!("edit-{}", rule.id),
                list_rect,
            ) {
                edit_rule = Some(rule.clone());
            }
            if self.rule_button_painter(
                ctx,
                ui,
                &list_painter,
                delete_rect,
                "删除",
                false,
                true,
                true,
                &format!("delete-{}", rule.id),
                list_rect,
            ) {
                delete_rule = Some(rule.clone());
            }
            let last_text = if rule.last_run_at.is_empty() {
                "尚未运行".to_owned()
            } else {
                format!(
                    "上次运行 {} · 匹配 {} 张",
                    short_time(&rule.last_run_at),
                    rule.last_match_count
                )
            };
            list_painter.text(
                egui::pos2(card_rect.right() - 16.0, card_rect.top() + 66.0),
                Align2::RIGHT_CENTER,
                last_text,
                fonts::regular(10.5),
                theme.muted_fg(),
            );
            if !rule.last_error.is_empty() {
                let err_galley = widgets::single_line(
                    &list_painter,
                    &rule.last_error,
                    fonts::regular(10.0),
                    Color32::from_rgb(248, 113, 113),
                    content_w - 260.0,
                );
                list_painter.galley(
                    egui::pos2(card_rect.left() + 64.0, card_rect.top() + 96.0 - 8.0),
                    err_galley,
                    Color32::from_rgb(248, 113, 113),
                );
            }
        }

        if let Some((index, enabled)) = toggle_rule {
            if let Some(rule) = self.auto_rules.rules.get_mut(index) {
                rule.enabled = enabled;
            }
            if let Err(error) = save_auto_rules_store(&self.data_dir, &self.auto_rules) {
                self.set_status(format!("保存自动规则失败：{error}"));
            }
            ctx.request_repaint();
        }
        if let Some(rule) = edit_rule {
            self.modal = Some(rule_editor_modal(&rule));
        }
        if let Some(rule) = delete_rule {
            self.modal = Some(Modal::ConfirmDeleteRule {
                id: rule.id,
                name: rule.name,
            });
        }
    }

    pub(crate) fn start_auto_rules_run(&mut self, ctx: &Context) {
        if self.auto_rules_running {
            return;
        }
        let Some(root) = self.root_dir.clone() else {
            self.set_status("尚未绑定输出目录，无法运行自动规则");
            return;
        };
        let data_dir = self.data_dir.clone();
        let images = self.all_items.clone();
        let mut store = self.auto_rules.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.auto_rules_run_rx = Some(rx);
        self.auto_rules_running = true;
        self.auto_rules_progress = Some(AutoRulesRunProgress {
            source: "manual".to_owned(),
            stage: "started".to_owned(),
            running: true,
            total_count: images.len(),
            message: "正在准备执行自动规则".to_owned(),
            ..AutoRulesRunProgress::default()
        });
        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let summary = run_auto_rules_with_progress(
                &data_dir,
                &root,
                &images,
                &mut store,
                "manual",
                &mut |progress| {
                    let _ = progress_tx.send(AutoRulesRunEvent::Progress(progress));
                },
            );
            let _ = tx.send(AutoRulesRunEvent::Finished { summary, store });
        });
        ctx.request_repaint();
    }

    pub(crate) fn poll_auto_rules_run(&mut self, ctx: &Context) {
        let mut events: Vec<AutoRulesRunEvent> = Vec::new();
        let mut disconnected = false;
        if let Some(rx) = &self.auto_rules_run_rx {
            loop {
                match rx.try_recv() {
                    Ok(event) => events.push(event),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for event in events {
            match event {
                AutoRulesRunEvent::Progress(progress) => {
                    self.auto_rules_progress = Some(progress);
                }
                AutoRulesRunEvent::Finished { summary, store } => {
                    self.auto_rules = store;
                    self.auto_rules_running = false;
                    self.auto_rules_run_rx = None;
                    self.auto_rules_summary = Some(summary.clone());
                    self.auto_rules_progress = Some(AutoRulesRunProgress {
                        source: "manual".to_owned(),
                        stage: "completed".to_owned(),
                        running: false,
                        total_count: summary.total_count,
                        processed_count: summary.processed_count,
                        matched_count: summary.matched_count,
                        updated_count: summary.updated_count,
                        error_count: summary.error_count,
                        ran_at: summary.ran_at.clone(),
                        ..AutoRulesRunProgress::default()
                    });
                    self.set_status(format!(
                        "自动规则运行完成：处理 {} 张 · 匹配 {} · 更新 {} · 错误 {}",
                        summary.processed_count,
                        summary.matched_count,
                        summary.updated_count,
                        summary.error_count
                    ));
                    self.tags = comfy_core::library::load_tags(&self.data_dir);
                    self.image_tags = comfy_core::library::load_image_tags(&self.data_dir);
                    self.notes = comfy_core::library::load_image_notes(&self.data_dir);
                    self.favorites = comfy_core::library::load_favorite_groups(&self.data_dir);
                    if summary.updated_count > 0 {
                        self.start_scan();
                    }
                    self.stats_dirty = true;
                    ctx.request_repaint();
                }
                AutoRulesRunEvent::Failed(error) => {
                    self.auto_rules_running = false;
                    self.auto_rules_run_rx = None;
                    self.auto_rules_progress = Some(AutoRulesRunProgress {
                        source: "manual".to_owned(),
                        stage: "failed".to_owned(),
                        running: false,
                        message: error.clone(),
                        ..AutoRulesRunProgress::default()
                    });
                    self.set_status(format!("自动规则执行失败：{error}"));
                    ctx.request_repaint();
                }
            }
        }
        if disconnected && self.auto_rules_running {
            self.auto_rules_running = false;
            self.auto_rules_run_rx = None;
        }
        if self.auto_rules_running {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    pub(crate) fn run_auto_rules_now(&mut self, ctx: &Context) {
        if let Some(root) = self.root_dir.clone() {
            let mut store = self.auto_rules.clone();
            let summary = run_auto_rules_with_progress(
                &self.data_dir,
                &root,
                &self.all_items,
                &mut store,
                "manual",
                &mut |_| {},
            );
            self.auto_rules = store;
            self.set_status(format!(
                "自动规则运行完成：处理 {} 张 · 匹配 {} · 更新 {} · 错误 {}",
                summary.processed_count,
                summary.matched_count,
                summary.updated_count,
                summary.error_count
            ));
            self.auto_rules_summary = Some(summary.clone());
            self.auto_rules_progress = Some(AutoRulesRunProgress {
                source: "manual".to_owned(),
                stage: "completed".to_owned(),
                running: false,
                total_count: summary.total_count,
                processed_count: summary.processed_count,
                matched_count: summary.matched_count,
                updated_count: summary.updated_count,
                error_count: summary.error_count,
                ran_at: summary.ran_at.clone(),
                ..AutoRulesRunProgress::default()
            });
            self.tags = comfy_core::library::load_tags(&self.data_dir);
            self.image_tags = comfy_core::library::load_image_tags(&self.data_dir);
            self.notes = comfy_core::library::load_image_notes(&self.data_dir);
            self.favorites = comfy_core::library::load_favorite_groups(&self.data_dir);
            if summary.updated_count > 0 {
                self.start_scan();
            }
            self.stats_dirty = true;
        } else {
            self.set_status("尚未绑定输出目录，无法运行自动规则");
        }
        ctx.request_repaint();
    }

    pub(crate) fn reload_auto_rules(&mut self) {
        self.auto_rules = load_auto_rules_store(&self.data_dir);
    }

    pub(crate) fn delete_rule_by_id(&mut self, id: &str) {
        match delete_auto_rule(&self.data_dir, id) {
            Ok(()) => {
                self.reload_auto_rules();
                self.set_status("已删除自动规则");
            }
            Err(error) => self.set_status(format!("删除自动规则失败：{error}")),
        }
    }
}

pub(crate) fn rule_editor_modal(rule: &AutoRule) -> Modal {
    let condition = rule.conditions.first().cloned().unwrap_or_default();
    let action = rule.actions.first().cloned().unwrap_or_default();
    Modal::AutoRuleEditor {
        id: Some(rule.id.clone()),
        name: rule.name.clone(),
        enabled: rule.enabled,
        match_mode: rule.match_mode.clone(),
        field: condition.field,
        operator: condition.operator,
        value: condition.value,
        action_type: action.action_type,
        action_value: action.value,
        extra_conditions: rule.conditions.iter().skip(1).cloned().collect(),
        extra_actions: rule.actions.iter().skip(1).cloned().collect(),
        error: None,
    }
}

pub(crate) fn default_rule_editor() -> Modal {
    Modal::AutoRuleEditor {
        id: None,
        name: String::new(),
        enabled: true,
        match_mode: "all".to_owned(),
        field: AUTO_RULE_FIELDS[0].to_owned(),
        operator: AUTO_RULE_OPERATORS[0].to_owned(),
        value: String::new(),
        action_type: AUTO_RULE_ACTION_TYPES[0].to_owned(),
        action_value: String::new(),
        extra_conditions: Vec::new(),
        extra_actions: Vec::new(),
        error: None,
    }
}

pub(crate) struct RuleEditorInput {
    pub(crate) id: Option<String>,
    pub(crate) name: String,
    pub(crate) enabled: bool,
    pub(crate) match_mode: String,
    pub(crate) field: String,
    pub(crate) operator: String,
    pub(crate) value: String,
    pub(crate) action_type: String,
    pub(crate) action_value: String,
    pub(crate) extra_conditions: Vec<AutoRuleCondition>,
    pub(crate) extra_actions: Vec<AutoRuleAction>,
}

pub(crate) fn build_rule_from_editor(input: RuleEditorInput) -> AutoRule {
    let mut conditions = vec![AutoRuleCondition {
        field: input.field,
        operator: input.operator,
        value: input.value,
    }];
    conditions.extend(input.extra_conditions);
    let mut actions = vec![AutoRuleAction {
        action_type: input.action_type,
        value: input.action_value,
    }];
    actions.extend(input.extra_actions);
    AutoRule {
        id: input.id.unwrap_or_default(),
        name: input.name,
        enabled: input.enabled,
        match_mode: input.match_mode,
        conditions,
        actions,
        ..AutoRule::default()
    }
}
