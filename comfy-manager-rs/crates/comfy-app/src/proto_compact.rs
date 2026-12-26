use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, NaiveDate};
use egui::{Align2, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2};

use comfy_core::gallery::{image_date_key, GalleryImage};
use comfy_core::types::Tag;
use comfy_ui::fonts;
use comfy_ui::widgets;

use crate::proto_common::{cover_uv, parse_tag_color};
use crate::{format_size, GateScreen, PromptEditorTab, PrototypeApp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompactViewMode {
    Recent,
    Favorites,
    Notes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompactDateFilter {
    All,
    Today,
    Week,
    Month,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompactSort {
    Newest,
    Oldest,
    SizeDesc,
    SizeAsc,
    Name,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompactDisplayMode {
    List,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompactConfirmAction {
    BatchDelete,
    ClearCache,
}

#[derive(Debug, Clone)]
pub struct CompactConfirm {
    pub title: String,
    pub message: String,
    pub confirm_text: String,
    pub danger: bool,
    pub action: CompactConfirmAction,
}

#[derive(Debug, Clone)]
pub struct CompactFolderRow {
    pub id: String,
    pub label: String,
    pub lineage: String,
    pub depth: usize,
    pub count: usize,
}

fn compact_folder_label(segment: &str) -> String {
    if segment.len() == 2 && segment.chars().all(|ch| ch.is_ascii_digit()) {
        format!("{segment}月")
    } else {
        segment.to_owned()
    }
}

fn compact_time_label(mod_time: &str) -> String {
    let trimmed = mod_time.trim();
    if trimmed.len() >= 16 {
        let month = &trimmed[5..7];
        let day = &trimmed[8..10];
        let hour = &trimmed[11..13];
        let minute = &trimmed[14..16];
        if month.chars().all(|ch| ch.is_ascii_digit())
            && day.chars().all(|ch| ch.is_ascii_digit())
            && hour.chars().all(|ch| ch.is_ascii_digit())
            && minute.chars().all(|ch| ch.is_ascii_digit())
        {
            return format!("{month}-{day} {hour}:{minute}");
        }
    }
    trimmed.to_owned()
}

impl PrototypeApp {
    pub(crate) fn compact_window_size(ctx: &Context) -> Vec2 {
        let monitor = ctx
            .input(|input| input.viewport().monitor_size)
            .unwrap_or(Vec2::new(1920.0, 1080.0));
        let width = (monitor.x * 0.3).clamp(440.0, 560.0);
        let height = (monitor.y * 0.5).clamp(520.0, 680.0);
        Vec2::new(width.round(), height.round())
    }

    fn place_compact_bottom_right(&self, ctx: &Context, width: f32, height: f32) {
        let (monitor, offset) = ctx.input(|input| {
            let viewport = input.viewport();
            let monitor = viewport.monitor_size.unwrap_or(Vec2::new(1920.0, 1080.0));
            let offset = match (viewport.outer_rect, viewport.inner_rect) {
                (Some(outer), Some(inner)) => inner.min - outer.min,
                _ => Vec2::ZERO,
            };
            (monitor, offset)
        });
        let x = (monitor.x - width - 22.0 - offset.x).max(0.0);
        let y = (monitor.y - height - 72.0 - offset.y).max(0.0);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
    }

    pub(crate) fn enter_compact_window(&mut self, ctx: &Context) {
        self.compact_mode = true;
        self.compact_entered = true;
        self.compact_selected_image = None;
        self.compact_confirm = None;
        self.compact_delete_armed = None;
        self.compact_controls_open = false;
        self.compact_folder_panel_open = false;
        self.compact_tag_menu_open = false;
        self.compact_scroll = 0.0;
        self.compact_detail_scroll = 0.0;
        self.compact_zoom = 1.0;
        self.compact_zoom_offset = Vec2::ZERO;
        self.compact_zoom_dragging = false;
        self.compact_note_rel.clear();
        self.preview = None;
        self.preview_request = None;
        let size = Self::compact_window_size(ctx);
        if std::env::var_os("COMFY_DIAG").is_some() {
            eprintln!(
                "[diag] compact monitor={:?} size={:?}",
                ctx.input(|input| input.viewport().monitor_size),
                size
            );
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(320.0, 260.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::AlwaysOnTop,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        self.place_compact_bottom_right(ctx, size.x, size.y);
        self.compact_snap_at = Some(Instant::now() + Duration::from_millis(80));
        self.compact_snap_stage = 0;
        self.set_status("已切换到右下角小窗");
    }

    pub(crate) fn restore_main_window(&mut self, ctx: &Context) {
        self.compact_mode = false;
        self.compact_entered = false;
        self.compact_confirm = None;
        self.compact_selected_image = None;
        self.compact_delete_armed = None;
        self.compact_tag_menu_open = false;
        self.preview = None;
        self.preview_request = None;
        self.compact_snap_at = None;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(900.0, 600.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(1440.0, 900.0)));
        let level = if self.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        if let Some(command) = egui::ViewportCommand::center_on_screen(ctx) {
            ctx.send_viewport_cmd(command);
        }
    }

    pub(crate) fn poll_compact_snap(&mut self, ctx: &Context) {
        if !self.compact_mode {
            return;
        }
        let Some(deadline) = self.compact_snap_at else {
            return;
        };
        if Instant::now() < deadline {
            ctx.request_repaint_after(Duration::from_millis(40));
            return;
        }
        let size = ctx
            .input(|input| input.viewport().inner_rect)
            .map(|rect| rect.size())
            .filter(|size| size.x > 0.0 && size.y > 0.0)
            .unwrap_or_else(|| Self::compact_window_size(ctx));
        self.place_compact_bottom_right(ctx, size.x, size.y);
        if self.compact_snap_stage == 0 {
            self.compact_snap_stage = 1;
            self.compact_snap_at = Some(Instant::now() + Duration::from_millis(180));
        } else {
            self.compact_snap_at = None;
        }
    }

    fn compact_folder_rows(&self) -> Vec<CompactFolderRow> {
        let mut rows = vec![CompactFolderRow {
            id: "all".to_owned(),
            label: "全部图库".to_owned(),
            lineage: "全部图库".to_owned(),
            depth: 0,
            count: self.all_items.len(),
        }];
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for item in &self.all_items {
            let parts: Vec<&str> = item.rel_path.split('/').collect();
            if parts.len() < 2 {
                continue;
            }
            let mut prefix = String::new();
            for part in &parts[..parts.len() - 1] {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(part);
                *counts.entry(prefix.clone()).or_insert(0) += 1;
            }
        }
        for (path, count) in counts {
            let depth = path.matches('/').count();
            let label = compact_folder_label(path.rsplit('/').next().unwrap_or(&path));
            let lineage = path
                .split('/')
                .map(compact_folder_label)
                .collect::<Vec<_>>()
                .join(" / ");
            rows.push(CompactFolderRow {
                id: path,
                label,
                lineage,
                depth,
                count,
            });
        }
        rows
    }

    pub(crate) fn compact_visible_rels(&self) -> Vec<String> {
        let page_size = self.compact_page_size.max(1);
        let total = self.compact_filtered.len();
        let total_pages = if total == 0 {
            1
        } else {
            total.div_ceil(page_size)
        };
        let page = self.compact_page.clamp(1, total_pages.max(1));
        let start = (page - 1) * page_size;
        self.compact_filtered
            .iter()
            .skip(start)
            .take(page_size)
            .map(|item| item.rel_path.clone())
            .collect()
    }

    pub(crate) fn compact_filtered_images(&mut self) -> Vec<GalleryImage> {
        let favorites_count: usize = self.favorites.iter().map(|group| group.paths.len()).sum();
        let key = format!(
            "{}|{:?}|{:?}|{:?}|{}|{}|{}|{}|{}|{}",
            self.compact_query,
            self.compact_view_mode,
            self.compact_date_filter,
            self.compact_sort,
            self.compact_selected_folder,
            self.all_items.len(),
            favorites_count,
            self.notes.len(),
            self.image_tags.len(),
            self.tags.len()
        );
        if key == self.compact_filter_key && !self.compact_filtered.is_empty() {
            return self.compact_filtered.clone();
        }
        self.compact_filter_key = key;
        let today = Local::now().date_naive();
        let week_start = today - chrono::Duration::days(6);
        let month_start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
        let mut today_count = 0usize;
        let mut week_count = 0usize;
        for item in &self.all_items {
            let date_key = image_date_key(item);
            if let Ok(date) = NaiveDate::parse_from_str(&date_key, "%Y-%m-%d") {
                if date == today {
                    today_count += 1;
                }
                if date >= week_start && date <= today {
                    week_count += 1;
                }
            }
        }
        self.compact_today_count = today_count;
        self.compact_week_count = week_count;
        let query = self.compact_query.trim().to_lowercase();
        let tokens: Vec<&str> = query.split_whitespace().collect();
        let tag_names: BTreeMap<&str, &str> = self
            .tags
            .iter()
            .map(|tag| (tag.id.as_str(), tag.name.as_str()))
            .collect();
        let mut filtered: Vec<GalleryImage> = Vec::new();
        for item in &self.all_items {
            if self.compact_selected_folder != "all" {
                let folder = self.compact_selected_folder.as_str();
                if item.rel_path != folder && !item.rel_path.starts_with(&format!("{folder}/")) {
                    continue;
                }
            }
            match self.compact_view_mode {
                CompactViewMode::Recent => {}
                CompactViewMode::Favorites => {
                    if !self.is_favorite(&item.rel_path) {
                        continue;
                    }
                }
                CompactViewMode::Notes => {
                    let has_note = self
                        .notes
                        .get(&item.rel_path)
                        .map(|note| !note.trim().is_empty())
                        .unwrap_or(false);
                    if !has_note {
                        continue;
                    }
                }
            }
            if self.compact_date_filter != CompactDateFilter::All {
                let date_key = image_date_key(item);
                let Ok(date) = NaiveDate::parse_from_str(&date_key, "%Y-%m-%d") else {
                    continue;
                };
                let keep = match self.compact_date_filter {
                    CompactDateFilter::All => true,
                    CompactDateFilter::Today => date == today,
                    CompactDateFilter::Week => date >= week_start && date <= today,
                    CompactDateFilter::Month => date >= month_start && date <= today,
                };
                if !keep {
                    continue;
                }
            }
            if !tokens.is_empty() {
                let note = self
                    .notes
                    .get(&item.rel_path)
                    .map(String::as_str)
                    .unwrap_or("");
                let mut haystack = format!(
                    "{} {} {} {} {} {}",
                    item.name, item.rel_path, item.model, item.prompt, note, item.negative
                );
                if let Some(tag_ids) = self.image_tags.get(&item.rel_path) {
                    for tag_id in tag_ids {
                        if let Some(name) = tag_names.get(tag_id.as_str()) {
                            haystack.push(' ');
                            haystack.push_str(name);
                        }
                    }
                }
                for lora in &item.loras {
                    haystack.push(' ');
                    haystack.push_str(lora);
                }
                let haystack = haystack.to_lowercase();
                if !tokens.iter().all(|token| haystack.contains(token)) {
                    continue;
                }
            }
            filtered.push(item.clone());
        }
        match self.compact_sort {
            CompactSort::Newest => {
                filtered.sort_by(|left, right| right.mod_time.cmp(&left.mod_time))
            }
            CompactSort::Oldest => {
                filtered.sort_by(|left, right| left.mod_time.cmp(&right.mod_time))
            }
            CompactSort::SizeDesc => filtered.sort_by_key(|left| std::cmp::Reverse(left.size)),
            CompactSort::SizeAsc => filtered.sort_by_key(|left| left.size),
            CompactSort::Name => filtered.sort_by_key(|left| left.name.to_lowercase()),
        }
        self.compact_filtered = filtered;
        self.compact_filtered.clone()
    }

    #[allow(clippy::too_many_arguments)]
    fn compact_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        icon: Option<&str>,
        primary: bool,
        danger: bool,
        active: bool,
        enabled: bool,
        id: &str,
    ) -> bool {
        let theme = self.theme.clone();
        let response = ui.interact(rect, Id::unique(("compact-btn", id)), Sense::click());
        let hovered = enabled && response.hovered();
        if hovered {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let painter = ui.painter().clone();
        let (bg, fg, border) = if !enabled {
            (
                theme.secondary().gamma_multiply(0.6),
                theme.muted_fg().gamma_multiply(0.6),
                theme.border().gamma_multiply(0.6),
            )
        } else if danger {
            (
                Color32::from_rgb(168, 54, 54),
                Color32::WHITE,
                Color32::from_rgb(196, 74, 74),
            )
        } else if primary {
            (theme.primary(), theme.primary_fg(), theme.primary())
        } else if active {
            (theme.accent(), theme.fg(), theme.primary())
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
        widgets::fill_rounded(&painter, rect, 7.0, bg);
        widgets::stroke_rounded(&painter, rect, 7.0, border, 1.0);
        if let Some(icon_name) = icon {
            self.paint_icon(
                ctx,
                &painter,
                icon_name,
                Rect::from_center_size(
                    egui::pos2(rect.left() + 14.0, rect.center().y),
                    Vec2::splat(13.0),
                ),
                fg,
            );
            let galley = widgets::single_line(
                &painter,
                label,
                fonts::bold(11.0),
                fg,
                (rect.width() - 28.0).max(10.0),
            );
            painter.galley(
                egui::pos2(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0),
                galley,
                fg,
            );
        } else {
            let galley = widgets::single_line(
                &painter,
                label,
                fonts::bold(11.0),
                fg,
                (rect.width() - 8.0).max(10.0),
            );
            painter.galley(
                egui::pos2(
                    rect.center().x - galley.size().x / 2.0,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                fg,
            );
        }
        enabled && response.clicked()
    }

    #[allow(clippy::too_many_arguments)]
    fn compact_icon_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        icon: &str,
        active: bool,
        enabled: bool,
        id: &str,
    ) -> bool {
        let theme = self.theme.clone();
        let response = ui.interact(rect, Id::unique(("compact-icon", id)), Sense::click());
        let hovered = enabled && response.hovered();
        if hovered {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let painter = ui.painter().clone();
        if hovered {
            widgets::fill_rounded(&painter, rect, 6.0, theme.accent());
        } else if active {
            widgets::fill_rounded(&painter, rect, 6.0, theme.primary().gamma_multiply(0.18));
        }
        let color = if !enabled {
            theme.muted_fg().gamma_multiply(0.4)
        } else if active {
            theme.primary()
        } else if hovered {
            theme.fg()
        } else {
            theme.muted_fg()
        };
        self.paint_icon(
            ctx,
            &painter,
            icon,
            Rect::from_center_size(rect.center(), Vec2::splat(14.0)),
            color,
        );
        enabled && response.clicked()
    }

    fn compact_input(
        ui: &mut Ui,
        rect: Rect,
        value: &mut String,
        placeholder: &str,
        id: &str,
        theme: &comfy_ui::theme::Theme,
    ) {
        let frame = egui::Frame::NONE
            .fill(theme.background())
            .stroke(egui::Stroke::new(1.0, theme.tokens.input.to_color32()))
            .corner_radius(7.0)
            .inner_margin(egui::Margin::symmetric(8, 4));
        widgets::put_fitted(
            ui,
            rect,
            egui::TextEdit::singleline(value)
                .id(Id::unique(("compact-input", id)))
                .frame(frame)
                .desired_width(f32::INFINITY)
                .font(fonts::regular(11.5))
                .text_color(theme.fg())
                .hint_text(egui::RichText::new(placeholder).color(theme.muted_fg())),
        );
    }

    fn compact_select(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        id: &str,
    ) -> bool {
        let theme = self.theme.clone();
        let response = ui.interact(rect, Id::unique(("compact-select", id)), Sense::click());
        let hovered = response.hovered();
        if hovered {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let painter = ui.painter().clone();
        widgets::fill_rounded(
            &painter,
            rect,
            7.0,
            if hovered {
                theme.accent()
            } else {
                theme.secondary()
            },
        );
        widgets::stroke_rounded(&painter, rect, 7.0, theme.tokens.input.to_color32(), 1.0);
        let galley = widgets::single_line(
            &painter,
            label,
            fonts::regular(11.0),
            theme.fg(),
            (rect.width() - 28.0).max(10.0),
        );
        painter.galley(
            egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0),
            galley,
            theme.fg(),
        );
        self.paint_icon(
            ctx,
            &painter,
            "ChevronDown",
            Rect::from_center_size(
                egui::pos2(rect.right() - 12.0, rect.center().y),
                Vec2::splat(12.0),
            ),
            theme.muted_fg(),
        );
        response.clicked()
    }

    fn draw_compact_header(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        header: Rect,
        theme: &comfy_ui::theme::Theme,
    ) {
        let painter = ui.painter().with_clip_rect(header);
        widgets::fill_rounded(&painter, header, 0.0, theme.secondary());
        painter.line_segment(
            [
                egui::pos2(header.left(), header.bottom()),
                egui::pos2(header.right(), header.bottom()),
            ],
            Stroke::new(1.0, theme.border()),
        );
        self.paint_icon(
            ctx,
            &painter,
            "Sparkles",
            Rect::from_center_size(
                egui::pos2(header.left() + 18.0, header.center().y),
                Vec2::splat(16.0),
            ),
            theme.primary(),
        );
        painter.text(
            egui::pos2(header.left() + 34.0, header.center().y - 8.0),
            Align2::LEFT_CENTER,
            "灵动图库",
            fonts::bold(13.5),
            theme.fg(),
        );
        painter.text(
            egui::pos2(header.left() + 34.0, header.center().y + 9.0),
            Align2::LEFT_CENTER,
            format!(
                "今日 {} · 7天 {}",
                self.compact_today_count, self.compact_week_count
            ),
            fonts::regular(10.5),
            theme.muted_fg(),
        );
        let button_size = 30.0;
        let gap = 2.0;
        let restore_rect = Rect::from_min_size(
            egui::pos2(
                header.right() - 10.0 - button_size,
                header.center().y - button_size / 2.0,
            ),
            Vec2::splat(button_size),
        );
        let refresh_rect = Rect::from_min_size(
            egui::pos2(restore_rect.left() - gap - button_size, restore_rect.top()),
            Vec2::splat(button_size),
        );
        let pin_rect = Rect::from_min_size(
            egui::pos2(refresh_rect.left() - gap - button_size, restore_rect.top()),
            Vec2::splat(button_size),
        );
        if self.compact_icon_button(
            ctx,
            ui,
            pin_rect,
            if self.always_on_top { "Pin" } else { "PinOff" },
            self.always_on_top,
            true,
            "compact-pin",
        ) {
            self.always_on_top = !self.always_on_top;
            let on = self.always_on_top;
            match comfy_core::settings::update_settings(&self.data_dir, |settings| {
                settings.always_on_top = on
            }) {
                Ok(_) => self.set_status(if on {
                    "已开启窗口置顶"
                } else {
                    "已取消窗口置顶"
                }),
                Err(error) => self.set_status(format!("保存设置失败：{error}")),
            }
            let level = if on {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
        }
        if self.compact_icon_button(
            ctx,
            ui,
            refresh_rect,
            "RefreshCw",
            false,
            true,
            "compact-refresh",
        ) {
            if self.root_dir.is_some() && self.output_dir.is_some() {
                self.start_scan();
            } else {
                self.refresh_page(ctx);
            }
            self.compact_filter_key.clear();
            self.set_status("正在刷新图库");
        }
        if self.compact_icon_button(
            ctx,
            ui,
            restore_rect,
            "Maximize2",
            false,
            true,
            "compact-restore",
        ) {
            self.restore_main_window(ctx);
        }
    }

    pub(crate) fn draw_compact(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let theme = self.theme.clone();
        let painter = ui.painter().with_clip_rect(area);
        painter.rect_filled(area, 0.0, theme.background());
        let header = Rect::from_min_size(area.min, Vec2::new(area.width(), 48.0));
        self.draw_compact_header(ctx, ui, header, &theme);
        let body = Rect::from_min_max(egui::pos2(area.left(), header.bottom()), area.max);
        let selected = self.compact_selected_image.clone();
        if let Some(rel_path) = selected {
            if self.all_items.iter().any(|item| item.rel_path == rel_path) {
                self.draw_compact_detail(ctx, ui, body, &theme, &rel_path);
            } else {
                self.compact_selected_image = None;
                self.preview = None;
                self.draw_compact_list(ctx, ui, body, &theme);
            }
        } else {
            self.draw_compact_list(ctx, ui, body, &theme);
        }
        self.draw_compact_confirm(ctx, ui, area, &theme);
        self.draw_compact_toast(ctx, ui, area, &theme);
    }

    fn draw_compact_list(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        body: Rect,
        theme: &comfy_ui::theme::Theme,
    ) {
        let pad = 8.0;
        let gap = 6.0;
        let mut y = body.top() + pad;
        let top_h = 32.0;
        let avail = body.width() - pad * 2.0;
        let filter_w = 32.0;
        let rest = (avail - filter_w - gap * 2.0).max(120.0);
        let folder_w = (rest * 0.95 / 2.1).max(80.0);
        let search_w = rest - folder_w;
        let folder_rect =
            Rect::from_min_size(egui::pos2(body.left() + pad, y), Vec2::new(folder_w, top_h));
        let search_rect = Rect::from_min_size(
            egui::pos2(folder_rect.right() + gap, y),
            Vec2::new(search_w, top_h),
        );
        let filter_rect = Rect::from_min_size(
            egui::pos2(search_rect.right() + gap, y),
            Vec2::new(filter_w, top_h),
        );
        let folder_rows = self.compact_folder_rows();
        let active_folder = folder_rows
            .iter()
            .find(|row| row.id == self.compact_selected_folder)
            .cloned()
            .unwrap_or_else(|| folder_rows[0].clone());
        if self.compact_select(
            ctx,
            ui,
            folder_rect,
            &active_folder.lineage,
            "compact-folder",
        ) {
            self.compact_folder_panel_open = !self.compact_folder_panel_open;
        }
        let search_icon_rect = Rect::from_center_size(
            egui::pos2(search_rect.left() + 12.0, search_rect.center().y),
            Vec2::splat(13.0),
        );
        let search_painter = ui.painter().clone();
        self.paint_icon(
            ctx,
            &search_painter,
            "Search",
            search_icon_rect,
            theme.muted_fg(),
        );
        let inner_search = Rect::from_min_max(
            egui::pos2(search_rect.left() + 22.0, search_rect.top()),
            search_rect.max,
        );
        let before_query = self.compact_query.clone();
        Self::compact_input(
            ui,
            inner_search,
            &mut self.compact_query,
            "搜索文件、模型、标签",
            "compact-search",
            theme,
        );
        if self.compact_query != before_query {
            self.compact_page = 1;
            self.compact_selected.clear();
            self.compact_scroll = 0.0;
        }
        if self.compact_icon_button(
            ctx,
            ui,
            filter_rect,
            "SlidersHorizontal",
            self.compact_controls_open,
            true,
            "compact-controls",
        ) {
            self.compact_controls_open = !self.compact_controls_open;
        }
        y += top_h + gap;

        if self.compact_folder_panel_open {
            let panel_h = 178.0;
            let panel =
                Rect::from_min_size(egui::pos2(body.left() + pad, y), Vec2::new(avail, panel_h));
            let painter = ui.painter().with_clip_rect(panel);
            widgets::fill_rounded(&painter, panel, 8.0, theme.card());
            widgets::stroke_rounded(&painter, panel, 8.0, theme.border(), 1.0);
            let search_box = Rect::from_min_size(
                egui::pos2(panel.left() + 8.0, panel.top() + 8.0),
                Vec2::new(panel.width() - 16.0, 28.0),
            );
            let folder_search_icon = Rect::from_center_size(
                egui::pos2(search_box.left() + 12.0, search_box.center().y),
                Vec2::splat(12.0),
            );
            self.paint_icon(
                ctx,
                &painter,
                "Search",
                folder_search_icon,
                theme.muted_fg(),
            );
            let folder_search_inner = Rect::from_min_max(
                egui::pos2(search_box.left() + 22.0, search_box.top()),
                search_box.max,
            );
            Self::compact_input(
                ui,
                folder_search_inner,
                &mut self.compact_folder_search,
                "搜索目录",
                "compact-folder-search",
                theme,
            );
            let list_rect = Rect::from_min_size(
                egui::pos2(panel.left() + 8.0, search_box.bottom() + 6.0),
                Vec2::new(panel.width() - 16.0, 128.0),
            );
            let term = self.compact_folder_search.trim().to_lowercase();
            let rows: Vec<CompactFolderRow> = folder_rows
                .iter()
                .filter(|row| term.is_empty() || row.lineage.to_lowercase().contains(&term))
                .cloned()
                .collect();
            let row_h = 28.0;
            let content_h = rows.len() as f32 * row_h + 4.0;
            let max_scroll = (content_h - list_rect.height()).max(0.0);
            if let Some(pointer) = ctx.pointer_hover_pos() {
                if list_rect.contains(pointer) {
                    let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                    if delta.abs() > 0.0 {
                        self.compact_folder_scroll =
                            (self.compact_folder_scroll - delta).clamp(0.0, max_scroll);
                    }
                }
            }
            self.compact_folder_scroll = self.compact_folder_scroll.clamp(0.0, max_scroll);
            let list_painter = ui.painter().with_clip_rect(list_rect);
            let mut select_folder: Option<String> = None;
            for (index, row) in rows.iter().enumerate() {
                let row_rect = Rect::from_min_size(
                    egui::pos2(
                        list_rect.left(),
                        list_rect.top() + 2.0 + index as f32 * row_h - self.compact_folder_scroll,
                    ),
                    Vec2::new(list_rect.width(), row_h - 2.0),
                );
                if row_rect.bottom() < list_rect.top() || row_rect.top() > list_rect.bottom() {
                    continue;
                }
                let response = ui.interact(
                    row_rect,
                    Id::unique(("compact-folder-row", row.id.as_str())),
                    Sense::click(),
                );
                let selected = row.id == self.compact_selected_folder;
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if selected {
                    widgets::fill_rounded(&list_painter, row_rect, 6.0, theme.accent());
                } else if response.hovered() {
                    widgets::fill_rounded(
                        &list_painter,
                        row_rect,
                        6.0,
                        theme.muted().gamma_multiply(0.5),
                    );
                }
                let indent = 8.0 + (row.depth.min(5) as f32) * 12.0;
                self.paint_icon(
                    ctx,
                    &list_painter,
                    "FolderOpen",
                    Rect::from_center_size(
                        egui::pos2(row_rect.left() + indent + 6.0, row_rect.center().y),
                        Vec2::splat(12.0),
                    ),
                    if selected {
                        theme.primary()
                    } else {
                        theme.muted_fg()
                    },
                );
                let label_galley = widgets::single_line(
                    &list_painter,
                    &row.label,
                    fonts::regular(11.0),
                    if selected {
                        theme.primary()
                    } else {
                        theme.fg()
                    },
                    (row_rect.width() - indent - 48.0).max(20.0),
                );
                list_painter.galley(
                    egui::pos2(
                        row_rect.left() + indent + 18.0,
                        row_rect.center().y - label_galley.size().y / 2.0,
                    ),
                    label_galley,
                    theme.fg(),
                );
                list_painter.text(
                    egui::pos2(row_rect.right() - 8.0, row_rect.center().y),
                    Align2::RIGHT_CENTER,
                    row.count.to_string(),
                    fonts::regular(10.5),
                    theme.muted_fg(),
                );
                if response.clicked() {
                    select_folder = Some(row.id.clone());
                }
            }
            if let Some(id) = select_folder {
                self.compact_selected_folder = id;
                self.compact_folder_panel_open = false;
                self.compact_page = 1;
                self.compact_selected.clear();
                self.compact_scroll = 0.0;
                if let Some(selected_rel) = &self.compact_selected_image {
                    let keep = if self.compact_selected_folder == "all" {
                        true
                    } else {
                        selected_rel == &self.compact_selected_folder
                            || selected_rel
                                .starts_with(&format!("{}/", self.compact_selected_folder))
                    };
                    if !keep {
                        self.compact_selected_image = None;
                        self.preview = None;
                    }
                }
            }
            y += panel_h + gap;
        }

        let scoped_items: Vec<&GalleryImage> = self
            .all_items
            .iter()
            .filter(|item| {
                self.compact_selected_folder == "all"
                    || item.rel_path == self.compact_selected_folder
                    || item
                        .rel_path
                        .starts_with(&format!("{}/", self.compact_selected_folder))
            })
            .collect();
        let scoped_count = scoped_items.len();
        let favorite_count = scoped_items
            .iter()
            .filter(|item| self.is_favorite(&item.rel_path))
            .count();
        let note_count = scoped_items
            .iter()
            .filter(|item| {
                self.notes
                    .get(&item.rel_path)
                    .map(|note| !note.trim().is_empty())
                    .unwrap_or(false)
            })
            .count();

        if self.compact_controls_open {
            let panel_h = 120.0;
            let panel =
                Rect::from_min_size(egui::pos2(body.left() + pad, y), Vec2::new(avail, panel_h));
            let painter = ui.painter().with_clip_rect(panel);
            widgets::fill_rounded(&painter, panel, 8.0, theme.card());
            widgets::stroke_rounded(&painter, panel, 8.0, theme.border(), 1.0);
            let tabs_rect = Rect::from_min_size(
                egui::pos2(panel.left() + 8.0, panel.top() + 8.0),
                Vec2::new(panel.width() - 16.0, 28.0),
            );
            widgets::fill_rounded(&painter, tabs_rect, 7.0, theme.muted().gamma_multiply(0.5));
            let tab_w = (tabs_rect.width() - 4.0) / 3.0;
            let tabs = [
                (CompactViewMode::Recent, format!("最近 {scoped_count}")),
                (CompactViewMode::Favorites, format!("收藏 {favorite_count}")),
                (CompactViewMode::Notes, format!("备注 {note_count}")),
            ];
            for (index, (mode, label)) in tabs.iter().enumerate() {
                let tab_rect = Rect::from_min_size(
                    egui::pos2(
                        tabs_rect.left() + 2.0 + index as f32 * tab_w,
                        tabs_rect.top() + 2.0,
                    ),
                    Vec2::new(tab_w - 2.0, tabs_rect.height() - 4.0),
                );
                let active = self.compact_view_mode == *mode;
                let response =
                    ui.interact(tab_rect, Id::unique(("compact-tab", index)), Sense::click());
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if active {
                    widgets::fill_rounded(&painter, tab_rect, 5.0, theme.background());
                }
                painter.text(
                    tab_rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    if active {
                        fonts::bold(10.5)
                    } else {
                        fonts::regular(10.5)
                    },
                    if active { theme.fg() } else { theme.muted_fg() },
                );
                if response.clicked() && !active {
                    self.compact_view_mode = *mode;
                    self.compact_page = 1;
                    self.compact_selected.clear();
                    self.compact_scroll = 0.0;
                }
            }
            let row2_y = tabs_rect.bottom() + 6.0;
            let half_w = (panel.width() - 16.0 - 6.0) / 2.0;
            let date_rect = Rect::from_min_size(
                egui::pos2(panel.left() + 8.0, row2_y),
                Vec2::new(half_w, 32.0),
            );
            let sort_rect = Rect::from_min_size(
                egui::pos2(date_rect.right() + 6.0, row2_y),
                Vec2::new(half_w, 32.0),
            );
            let date_label = match self.compact_date_filter {
                CompactDateFilter::All => "全部时间",
                CompactDateFilter::Today => "今天",
                CompactDateFilter::Week => "最近 7 天",
                CompactDateFilter::Month => "本月",
            };
            if self.compact_select(ctx, ui, date_rect, date_label, "compact-date") {
                self.compact_date_filter = match self.compact_date_filter {
                    CompactDateFilter::All => CompactDateFilter::Today,
                    CompactDateFilter::Today => CompactDateFilter::Week,
                    CompactDateFilter::Week => CompactDateFilter::Month,
                    CompactDateFilter::Month => CompactDateFilter::All,
                };
                self.compact_page = 1;
                self.compact_selected.clear();
                self.compact_scroll = 0.0;
            }
            let sort_label = match self.compact_sort {
                CompactSort::Newest => "最新优先",
                CompactSort::Oldest => "最旧优先",
                CompactSort::SizeDesc => "体积从大到小",
                CompactSort::SizeAsc => "体积从小到大",
                CompactSort::Name => "文件名",
            };
            if self.compact_select(ctx, ui, sort_rect, sort_label, "compact-sort") {
                self.compact_sort = match self.compact_sort {
                    CompactSort::Newest => CompactSort::Oldest,
                    CompactSort::Oldest => CompactSort::SizeDesc,
                    CompactSort::SizeDesc => CompactSort::SizeAsc,
                    CompactSort::SizeAsc => CompactSort::Name,
                    CompactSort::Name => CompactSort::Newest,
                };
                self.compact_page = 1;
                self.compact_selected.clear();
                self.compact_scroll = 0.0;
            }
            let row3_y = row2_y + 32.0 + 6.0;
            let icon_w = 32.0;
            let page_size_w = (panel.width() - 16.0 - icon_w * 2.0 - 12.0).max(80.0);
            let page_size_rect = Rect::from_min_size(
                egui::pos2(panel.left() + 8.0, row3_y),
                Vec2::new(page_size_w, 32.0),
            );
            let output_rect = Rect::from_min_size(
                egui::pos2(page_size_rect.right() + 6.0, row3_y),
                Vec2::new(icon_w, 32.0),
            );
            let cache_rect = Rect::from_min_size(
                egui::pos2(output_rect.right() + 6.0, row3_y),
                Vec2::new(icon_w, 32.0),
            );
            if self.compact_select(
                ctx,
                ui,
                page_size_rect,
                &format!("{} / 页", self.compact_page_size),
                "compact-page-size",
            ) {
                self.compact_page_size = match self.compact_page_size {
                    60 => 120,
                    120 => 240,
                    _ => 60,
                };
                self.compact_page = 1;
                self.compact_scroll = 0.0;
            }
            if self.compact_icon_button(
                ctx,
                ui,
                output_rect,
                "FolderOpen",
                false,
                true,
                "compact-output",
            ) {
                if let Some(output) = self.output_dir.clone() {
                    if comfy_platform::open_path(&output) {
                        self.set_status(format!("已打开输出目录：{}", output.display()));
                    } else {
                        self.set_status("打开输出目录失败");
                    }
                } else {
                    self.set_status("尚未绑定输出目录");
                }
            }
            if self.compact_icon_button(ctx, ui, cache_rect, "Eraser", false, true, "compact-cache")
            {
                self.compact_confirm = Some(CompactConfirm {
                    title: "清空预览缓存".to_owned(),
                    message: "确定清空预览缓存吗？下次查看图片时会重新生成。".to_owned(),
                    confirm_text: "清空缓存".to_owned(),
                    danger: false,
                    action: CompactConfirmAction::ClearCache,
                });
            }
            y += panel_h + gap;
        }

        if self.compact_selection_mode {
            let bar_h = 70.0;
            let bar =
                Rect::from_min_size(egui::pos2(body.left() + pad, y), Vec2::new(avail, bar_h));
            let painter = ui.painter().with_clip_rect(bar);
            widgets::fill_rounded(&painter, bar, 8.0, theme.card());
            widgets::stroke_rounded(&painter, bar, 8.0, theme.border(), 1.0);
            painter.text(
                egui::pos2(bar.left() + 10.0, bar.top() + 14.0),
                Align2::LEFT_CENTER,
                format!("已选 {} 张", self.compact_selected.len()),
                fonts::regular(10.5),
                theme.muted_fg(),
            );
            let clear_rect = Rect::from_min_size(
                egui::pos2(bar.right() - 44.0, bar.top() + 4.0),
                Vec2::new(36.0, 20.0),
            );
            let clear_response = ui.interact(
                clear_rect,
                Id::unique("compact-clear-selection"),
                Sense::click(),
            );
            if clear_response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            painter.text(
                clear_rect.center(),
                Align2::CENTER_CENTER,
                "清空",
                fonts::regular(10.5),
                if clear_response.hovered() {
                    theme.fg()
                } else {
                    theme.muted_fg()
                },
            );
            if clear_response.clicked() {
                self.compact_selected.clear();
            }
            let btn_gap = 6.0;
            let btn_w = (bar.width() - 16.0 - btn_gap * 3.0) / 4.0;
            let btn_y = bar.top() + 30.0;
            let has_selection = !self.compact_selected.is_empty();
            let paths: Vec<String> = self.compact_selected.iter().cloned().collect();
            let btn_rects: Vec<Rect> = (0..4)
                .map(|index| {
                    Rect::from_min_size(
                        egui::pos2(bar.left() + 8.0 + index as f32 * (btn_w + btn_gap), btn_y),
                        Vec2::new(btn_w, 32.0),
                    )
                })
                .collect();
            if self.compact_button(
                ctx,
                ui,
                btn_rects[0],
                "路径",
                None,
                false,
                false,
                false,
                has_selection,
                "compact-copy-paths",
            ) {
                ctx.copy_text(paths.join("\n"));
                self.set_status(format!("已复制 {} 条路径", paths.len()));
            }
            if self.compact_button(
                ctx,
                ui,
                btn_rects[1],
                "收藏",
                None,
                false,
                false,
                false,
                has_selection,
                "compact-batch-fav",
            ) {
                match comfy_core::library::batch_favorites(&self.data_dir, &paths, "add") {
                    Ok(_) => {
                        self.favorites = comfy_core::library::load_favorite_groups(&self.data_dir);
                        self.compact_filter_key.clear();
                        self.set_status("已批量收藏");
                    }
                    Err(error) => self.set_status(format!("批量收藏失败：{error}")),
                }
            }
            if self.compact_button(
                ctx,
                ui,
                btn_rects[2],
                "取消",
                None,
                false,
                false,
                false,
                has_selection,
                "compact-batch-unfav",
            ) {
                match comfy_core::library::batch_favorites(&self.data_dir, &paths, "remove") {
                    Ok(_) => {
                        self.favorites = comfy_core::library::load_favorite_groups(&self.data_dir);
                        self.compact_filter_key.clear();
                        self.set_status("已批量取消收藏");
                    }
                    Err(error) => self.set_status(format!("批量取消收藏失败：{error}")),
                }
            }
            if self.compact_button(
                ctx,
                ui,
                btn_rects[3],
                "删除",
                None,
                false,
                true,
                false,
                has_selection,
                "compact-batch-delete",
            ) {
                self.compact_confirm = Some(CompactConfirm {
                    title: "移至回收站".to_owned(),
                    message: format!(
                        "确定将选中的 {} 张图片移至回收站吗？",
                        self.compact_selected.len()
                    ),
                    confirm_text: "移至回收站".to_owned(),
                    danger: true,
                    action: CompactConfirmAction::BatchDelete,
                });
            }
            y += bar_h + gap;
        }

        let filtered = self.compact_filtered_images();
        let total = filtered.len();
        let page_size = self.compact_page_size.max(1);
        let total_pages = total.div_ceil(page_size).max(1);
        if self.compact_page > total_pages {
            self.compact_page = total_pages;
            self.compact_scroll = 0.0;
        }
        if self.compact_page < 1 {
            self.compact_page = 1;
        }
        let start = (self.compact_page - 1) * page_size;
        let end = (start + page_size).min(total);
        let visible: Vec<GalleryImage> = if start < end {
            filtered[start..end].to_vec()
        } else {
            Vec::new()
        };

        let card = Rect::from_min_max(
            egui::pos2(body.left() + pad, y),
            egui::pos2(body.right() - pad, body.bottom() - pad),
        );
        if card.height() < 60.0 {
            return;
        }
        let painter = ui.painter().with_clip_rect(card);
        widgets::fill_rounded(&painter, card, 8.0, theme.card());
        widgets::stroke_rounded(&painter, card, 8.0, theme.border(), 1.0);
        let header_rect = Rect::from_min_size(card.min, Vec2::new(card.width(), 36.0));
        painter.line_segment(
            [
                egui::pos2(header_rect.left(), header_rect.bottom()),
                egui::pos2(header_rect.right(), header_rect.bottom()),
            ],
            Stroke::new(1.0, theme.border()),
        );
        let list_title = match self.compact_view_mode {
            CompactViewMode::Recent => "最近作品",
            CompactViewMode::Favorites => "收藏作品",
            CompactViewMode::Notes => "备注作品",
        };
        let title_galley = widgets::single_line(
            &painter,
            list_title,
            fonts::bold(11.5),
            theme.fg(),
            (card.width() - 220.0).max(40.0),
        );
        painter.galley(
            egui::pos2(
                header_rect.left() + 10.0,
                header_rect.center().y - title_galley.size().y / 2.0,
            ),
            title_galley,
            theme.fg(),
        );
        let icon_size = 24.0;
        let icon_gap = 2.0;
        let grid_rect = Rect::from_min_size(
            egui::pos2(
                header_rect.right() - 8.0 - icon_size,
                header_rect.center().y - icon_size / 2.0,
            ),
            Vec2::splat(icon_size),
        );
        let list_rect = Rect::from_min_size(
            egui::pos2(grid_rect.left() - icon_gap - icon_size, grid_rect.top()),
            Vec2::splat(icon_size),
        );
        let select_rect = Rect::from_min_size(
            egui::pos2(list_rect.left() - icon_gap - icon_size, grid_rect.top()),
            Vec2::splat(icon_size),
        );
        if self.compact_icon_button(
            ctx,
            ui,
            select_rect,
            "CheckSquare",
            self.compact_selection_mode,
            true,
            "compact-selection-toggle",
        ) {
            self.compact_selection_mode = !self.compact_selection_mode;
            if !self.compact_selection_mode {
                self.compact_selected.clear();
            }
        }
        if self.compact_icon_button(
            ctx,
            ui,
            list_rect,
            "List",
            self.compact_display_mode == CompactDisplayMode::List,
            true,
            "compact-list-mode",
        ) {
            self.compact_display_mode = CompactDisplayMode::List;
        }
        if self.compact_icon_button(
            ctx,
            ui,
            grid_rect,
            "Grid2X2",
            self.compact_display_mode == CompactDisplayMode::Grid,
            true,
            "compact-grid-mode",
        ) {
            self.compact_display_mode = CompactDisplayMode::Grid;
        }
        let page_group_right = select_rect.left() - 6.0;
        let page_group_left = page_group_right - 104.0;
        let prev_rect = Rect::from_min_size(
            egui::pos2(page_group_left, header_rect.center().y - 12.0),
            Vec2::splat(24.0),
        );
        let next_rect = Rect::from_min_size(
            egui::pos2(page_group_right - 24.0, header_rect.center().y - 12.0),
            Vec2::splat(24.0),
        );
        if self.compact_icon_button(
            ctx,
            ui,
            prev_rect,
            "ChevronLeft",
            false,
            self.compact_page > 1,
            "compact-prev-page",
        ) {
            self.compact_page -= 1;
            self.compact_scroll = 0.0;
        }
        if self.compact_icon_button(
            ctx,
            ui,
            next_rect,
            "ChevronRight",
            false,
            self.compact_page < total_pages,
            "compact-next-page",
        ) {
            self.compact_page += 1;
            self.compact_scroll = 0.0;
        }
        painter.text(
            egui::pos2(
                (prev_rect.right() + next_rect.left()) / 2.0,
                header_rect.center().y,
            ),
            Align2::CENTER_CENTER,
            format!("{} / {}", self.compact_page, total_pages),
            fonts::regular(10.5),
            theme.muted_fg(),
        );

        let content_rect = Rect::from_min_max(
            egui::pos2(card.left() + 1.0, header_rect.bottom() + 1.0),
            egui::pos2(card.right() - 1.0, card.bottom() - 1.0),
        );
        let content_painter = ui.painter().with_clip_rect(content_rect);
        if visible.is_empty() {
            let message = if self.scanning && self.all_items.is_empty() {
                "加载中"
            } else if !self.compact_query.trim().is_empty() {
                "没有匹配的图片"
            } else {
                "暂无图片"
            };
            content_painter.text(
                content_rect.center(),
                Align2::CENTER_CENTER,
                message,
                fonts::regular(12.0),
                theme.muted_fg(),
            );
            return;
        }
        let pointer = ctx.pointer_hover_pos();
        let wheel_delta = ctx.input(|input| input.smooth_scroll_delta.y);
        let mut open_detail: Option<String> = None;
        let mut toggle_selection: Option<String> = None;
        match self.compact_display_mode {
            CompactDisplayMode::List => {
                let row_h = 76.0;
                let content_h = visible.len() as f32 * row_h + 8.0;
                let max_scroll = (content_h - content_rect.height()).max(0.0);
                if let Some(pointer) = pointer {
                    if content_rect.contains(pointer) && wheel_delta.abs() > 0.0 {
                        self.compact_scroll =
                            (self.compact_scroll - wheel_delta).clamp(0.0, max_scroll);
                    }
                }
                self.compact_scroll = self.compact_scroll.clamp(0.0, max_scroll);
                for (index, item) in visible.iter().enumerate() {
                    let row_rect = Rect::from_min_size(
                        egui::pos2(
                            content_rect.left() + 4.0,
                            content_rect.top() + 4.0 + index as f32 * row_h - self.compact_scroll,
                        ),
                        Vec2::new(content_rect.width() - 8.0, row_h - 4.0),
                    );
                    if row_rect.bottom() < content_rect.top()
                        || row_rect.top() > content_rect.bottom()
                    {
                        continue;
                    }
                    let response = ui.interact(
                        row_rect,
                        Id::unique(("compact-row", item.rel_path.as_str())),
                        Sense::click(),
                    );
                    if response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let selected = self.compact_selected.contains(&item.rel_path);
                    if selected {
                        widgets::fill_rounded(&content_painter, row_rect, 6.0, theme.accent());
                    } else if response.hovered() {
                        widgets::fill_rounded(
                            &content_painter,
                            row_rect,
                            6.0,
                            theme.muted().gamma_multiply(0.45),
                        );
                    }
                    self.request_thumb(ctx, &item.rel_path);
                    let thumb_rect = Rect::from_min_size(
                        egui::pos2(row_rect.left() + 6.0, row_rect.center().y - 32.0),
                        Vec2::splat(64.0),
                    );
                    let texture = self
                        .thumbs
                        .get(&item.rel_path)
                        .map(|handle| (handle.id(), handle.resolution_vec2()));
                    if let Some((thumb_id, thumb_size)) = texture {
                        let uv = cover_uv(thumb_size, thumb_rect.size());
                        content_painter.image(thumb_id, thumb_rect, uv, Color32::WHITE);
                    } else {
                        widgets::fill_rounded(&content_painter, thumb_rect, 6.0, theme.muted());
                        self.paint_icon(
                            ctx,
                            &content_painter,
                            "ImageIcon",
                            Rect::from_center_size(thumb_rect.center(), Vec2::splat(22.0)),
                            theme.muted_fg(),
                        );
                    }
                    let text_left = thumb_rect.right() + 10.0;
                    let text_right = row_rect.right() - 40.0;
                    let name_galley = widgets::single_line(
                        &content_painter,
                        &item.name,
                        fonts::bold(11.5),
                        theme.fg(),
                        (text_right - text_left).max(20.0),
                    );
                    content_painter.galley(
                        egui::pos2(text_left, row_rect.top() + 14.0),
                        name_galley,
                        theme.fg(),
                    );
                    let meta = if item.model.trim().is_empty() {
                        compact_time_label(&item.mod_time)
                    } else {
                        format!("{} · {}", compact_time_label(&item.mod_time), item.model)
                    };
                    let meta_galley = widgets::single_line(
                        &content_painter,
                        &meta,
                        fonts::regular(10.5),
                        theme.muted_fg(),
                        (text_right - text_left).max(20.0),
                    );
                    content_painter.galley(
                        egui::pos2(text_left, row_rect.top() + 34.0),
                        meta_galley,
                        theme.muted_fg(),
                    );
                    let has_note = self
                        .notes
                        .get(&item.rel_path)
                        .map(|note| !note.trim().is_empty())
                        .unwrap_or(false);
                    if has_note {
                        self.paint_icon(
                            ctx,
                            &content_painter,
                            "StickyNote",
                            Rect::from_center_size(
                                egui::pos2(row_rect.right() - 62.0, row_rect.center().y),
                                Vec2::splat(13.0),
                            ),
                            Color32::from_rgb(217, 119, 6),
                        );
                    }
                    if self.compact_selection_mode {
                        let checked = self.compact_selected.contains(&item.rel_path);
                        self.paint_icon(
                            ctx,
                            &content_painter,
                            if checked { "CheckSquare" } else { "Square" },
                            Rect::from_center_size(
                                egui::pos2(row_rect.right() - 18.0, row_rect.center().y),
                                Vec2::splat(15.0),
                            ),
                            if checked {
                                theme.primary()
                            } else {
                                theme.muted_fg()
                            },
                        );
                    } else {
                        let favorite = self.is_favorite(&item.rel_path);
                        self.paint_icon(
                            ctx,
                            &content_painter,
                            "Heart",
                            Rect::from_center_size(
                                egui::pos2(row_rect.right() - 18.0, row_rect.center().y),
                                Vec2::splat(14.0),
                            ),
                            if favorite {
                                Color32::from_rgb(244, 63, 94)
                            } else {
                                theme.muted_fg()
                            },
                        );
                    }
                    if response.clicked() {
                        if self.compact_selection_mode {
                            toggle_selection = Some(item.rel_path.clone());
                        } else {
                            open_detail = Some(item.rel_path.clone());
                        }
                    }
                }
            }
            CompactDisplayMode::Grid => {
                let gap = 8.0;
                let inner_w = content_rect.width() - 16.0;
                let columns = (((inner_w + gap) / (104.0 + gap)).floor() as usize).max(1);
                let card_w = ((inner_w - gap * (columns as f32 - 1.0)) / columns as f32).max(60.0);
                let card_h = card_w;
                let rows = visible.len().div_ceil(columns);
                let content_h =
                    8.0 + rows as f32 * card_h + (rows.saturating_sub(1)) as f32 * gap + 8.0;
                let max_scroll = (content_h - content_rect.height()).max(0.0);
                if let Some(pointer) = pointer {
                    if content_rect.contains(pointer) && wheel_delta.abs() > 0.0 {
                        self.compact_scroll =
                            (self.compact_scroll - wheel_delta).clamp(0.0, max_scroll);
                    }
                }
                self.compact_scroll = self.compact_scroll.clamp(0.0, max_scroll);
                for (index, item) in visible.iter().enumerate() {
                    let row = index / columns;
                    let col = index % columns;
                    let card_rect = Rect::from_min_size(
                        egui::pos2(
                            content_rect.left() + 8.0 + col as f32 * (card_w + gap),
                            content_rect.top() + 8.0 + row as f32 * (card_h + gap)
                                - self.compact_scroll,
                        ),
                        Vec2::new(card_w, card_h),
                    );
                    if card_rect.bottom() < content_rect.top()
                        || card_rect.top() > content_rect.bottom()
                    {
                        continue;
                    }
                    let response = ui.interact(
                        card_rect,
                        Id::unique(("compact-grid-card", item.rel_path.as_str())),
                        Sense::click(),
                    );
                    if response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let selected = self.compact_selected.contains(&item.rel_path);
                    self.request_thumb(ctx, &item.rel_path);
                    let texture = self
                        .thumbs
                        .get(&item.rel_path)
                        .map(|handle| (handle.id(), handle.resolution_vec2()));
                    if let Some((thumb_id, thumb_size)) = texture {
                        let uv = cover_uv(thumb_size, card_rect.size());
                        content_painter.image(thumb_id, card_rect, uv, Color32::WHITE);
                    } else {
                        widgets::fill_rounded(&content_painter, card_rect, 6.0, theme.muted());
                        self.paint_icon(
                            ctx,
                            &content_painter,
                            "ImageIcon",
                            Rect::from_center_size(card_rect.center(), Vec2::splat(24.0)),
                            theme.muted_fg(),
                        );
                    }
                    widgets::stroke_rounded(
                        &content_painter,
                        card_rect,
                        6.0,
                        if selected {
                            theme.primary()
                        } else if response.hovered() {
                            theme.control_border()
                        } else {
                            theme.border()
                        },
                        if selected { 2.0 } else { 1.0 },
                    );
                    let overlay = Rect::from_min_size(
                        egui::pos2(card_rect.left(), card_rect.bottom() - 20.0),
                        Vec2::new(card_rect.width(), 20.0),
                    );
                    content_painter.rect_filled(overlay, 0.0, Color32::from_black_alpha(150));
                    let name_galley = widgets::single_line(
                        &content_painter,
                        &item.name,
                        fonts::regular(10.0),
                        Color32::WHITE,
                        (card_rect.width() - 10.0).max(20.0),
                    );
                    content_painter.galley(
                        egui::pos2(
                            overlay.left() + 5.0,
                            overlay.center().y - name_galley.size().y / 2.0,
                        ),
                        name_galley,
                        Color32::WHITE,
                    );
                    if self.compact_selection_mode {
                        let checked = self.compact_selected.contains(&item.rel_path);
                        self.paint_icon(
                            ctx,
                            &content_painter,
                            if checked { "CheckSquare" } else { "Square" },
                            Rect::from_center_size(
                                egui::pos2(card_rect.left() + 14.0, card_rect.top() + 14.0),
                                Vec2::splat(15.0),
                            ),
                            if checked {
                                theme.primary()
                            } else {
                                Color32::WHITE
                            },
                        );
                    }
                    let has_note = self
                        .notes
                        .get(&item.rel_path)
                        .map(|note| !note.trim().is_empty())
                        .unwrap_or(false);
                    if has_note {
                        self.paint_icon(
                            ctx,
                            &content_painter,
                            "StickyNote",
                            Rect::from_center_size(
                                egui::pos2(card_rect.left() + 14.0, card_rect.top() + 34.0),
                                Vec2::splat(13.0),
                            ),
                            Color32::from_rgb(251, 191, 36),
                        );
                    }
                    let favorite = self.is_favorite(&item.rel_path);
                    self.paint_icon(
                        ctx,
                        &content_painter,
                        "Heart",
                        Rect::from_center_size(
                            egui::pos2(card_rect.right() - 14.0, card_rect.top() + 14.0),
                            Vec2::splat(14.0),
                        ),
                        if favorite {
                            Color32::from_rgb(244, 63, 94)
                        } else {
                            Color32::from_white_alpha(200)
                        },
                    );
                    if response.clicked() {
                        if self.compact_selection_mode {
                            toggle_selection = Some(item.rel_path.clone());
                        } else {
                            open_detail = Some(item.rel_path.clone());
                        }
                    }
                }
            }
        }
        if let Some(rel_path) = toggle_selection {
            if !self.compact_selected.remove(&rel_path) {
                self.compact_selected.insert(rel_path);
            }
        }
        if let Some(rel_path) = open_detail {
            self.compact_selected_image = Some(rel_path.clone());
            self.compact_note_rel.clear();
            self.compact_detail_scroll = 0.0;
            self.compact_zoom = 1.0;
            self.compact_zoom_offset = Vec2::ZERO;
            self.compact_delete_armed = None;
            self.compact_tag_menu_open = false;
            self.preview = None;
            self.preview_request = None;
            self.ensure_preview_for(ctx, &rel_path);
            self.ensure_details(&rel_path);
        }
    }

    fn draw_compact_detail(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        body: Rect,
        theme: &comfy_ui::theme::Theme,
        rel_path: &str,
    ) {
        let Some(item) = self
            .all_items
            .iter()
            .find(|item| item.rel_path == rel_path)
            .cloned()
        else {
            self.compact_selected_image = None;
            return;
        };
        self.ensure_preview_for(ctx, rel_path);
        self.ensure_details(rel_path);
        if self.compact_note_rel != rel_path {
            self.compact_note_rel = rel_path.to_owned();
            self.compact_note_draft = self.notes.get(rel_path).cloned().unwrap_or_default();
        }
        let filtered = self.compact_filtered_images();
        let page_size = self.compact_page_size.max(1);
        let total_pages = filtered.len().div_ceil(page_size).max(1);
        if self.compact_page > total_pages {
            self.compact_page = total_pages;
        }
        if self.compact_page < 1 {
            self.compact_page = 1;
        }
        let start = (self.compact_page - 1) * page_size;
        let end = (start + page_size).min(filtered.len());
        let visible: Vec<GalleryImage> = if start < end {
            filtered[start..end].to_vec()
        } else {
            Vec::new()
        };
        let detail_index = visible.iter().position(|entry| entry.rel_path == rel_path);

        let header = Rect::from_min_size(body.min, Vec2::new(body.width(), 40.0));
        let painter = ui.painter().with_clip_rect(header);
        painter.line_segment(
            [
                egui::pos2(header.left(), header.bottom()),
                egui::pos2(header.right(), header.bottom()),
            ],
            Stroke::new(1.0, theme.border()),
        );
        let back_rect = Rect::from_min_size(
            egui::pos2(header.left() + 8.0, header.center().y - 15.0),
            Vec2::splat(30.0),
        );
        if self.compact_icon_button(ctx, ui, back_rect, "ArrowLeft", false, true, "compact-back") {
            self.compact_selected_image = None;
            self.preview = None;
            self.preview_request = None;
            self.compact_zoom = 1.0;
            self.compact_zoom_offset = Vec2::ZERO;
            self.compact_delete_armed = None;
            self.compact_tag_menu_open = false;
            self.compact_note_draft.clear();
            self.compact_note_rel.clear();
            return;
        }
        let next_rect = Rect::from_min_size(
            egui::pos2(header.right() - 8.0 - 30.0, header.center().y - 15.0),
            Vec2::splat(30.0),
        );
        let prev_rect = Rect::from_min_size(
            egui::pos2(next_rect.left() - 2.0 - 30.0, next_rect.top()),
            Vec2::splat(30.0),
        );
        let can_adjacent = visible.len() >= 2 && detail_index.is_some();
        if self.compact_icon_button(
            ctx,
            ui,
            prev_rect,
            "ChevronLeft",
            false,
            can_adjacent,
            "compact-detail-prev",
        ) {
            if let Some(index) = detail_index {
                let next_index = (index + visible.len() - 1) % visible.len();
                let next_rel = visible[next_index].rel_path.clone();
                self.compact_selected_image = Some(next_rel.clone());
                self.compact_note_rel.clear();
                self.compact_detail_scroll = 0.0;
                self.compact_zoom = 1.0;
                self.compact_zoom_offset = Vec2::ZERO;
                self.compact_delete_armed = None;
                self.compact_tag_menu_open = false;
                self.preview = None;
                self.preview_request = None;
                self.ensure_preview_for(ctx, &next_rel);
                self.ensure_details(&next_rel);
                return;
            }
        }
        if self.compact_icon_button(
            ctx,
            ui,
            next_rect,
            "ChevronRight",
            false,
            can_adjacent,
            "compact-detail-next",
        ) {
            if let Some(index) = detail_index {
                let next_index = (index + 1) % visible.len();
                let next_rel = visible[next_index].rel_path.clone();
                self.compact_selected_image = Some(next_rel.clone());
                self.compact_note_rel.clear();
                self.compact_detail_scroll = 0.0;
                self.compact_zoom = 1.0;
                self.compact_zoom_offset = Vec2::ZERO;
                self.compact_delete_armed = None;
                self.compact_tag_menu_open = false;
                self.preview = None;
                self.preview_request = None;
                self.ensure_preview_for(ctx, &next_rel);
                self.ensure_details(&next_rel);
                return;
            }
        }
        let name_galley = widgets::single_line(
            &painter,
            &item.name,
            fonts::bold(11.5),
            theme.fg(),
            (prev_rect.left() - back_rect.right() - 16.0).max(40.0),
        );
        painter.galley(
            egui::pos2(
                back_rect.right() + 6.0,
                header.center().y - name_galley.size().y / 2.0,
            ),
            name_galley,
            theme.fg(),
        );

        let viewport = Rect::from_min_max(egui::pos2(body.left(), header.bottom()), body.max);
        let mut content_ui = ui.new_child(egui::UiBuilder::new().max_rect(viewport));
        content_ui.set_clip_rect(viewport);
        let ui = &mut content_ui;
        let pointer = ctx.pointer_hover_pos();
        let wheel_delta = ctx.input(|input| input.smooth_scroll_delta.y);
        let mut wheel_consumed = false;
        let content_x = viewport.left() + 12.0;
        let content_w = (viewport.width() - 24.0).max(100.0);
        let mut y = viewport.top() + 12.0 - self.compact_detail_scroll;
        let content_painter = ui.painter().with_clip_rect(viewport);

        // preview
        let preview_h = content_w * 0.75;
        let preview_rect =
            Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, preview_h));
        widgets::fill_rounded(&content_painter, preview_rect, 8.0, theme.muted());
        widgets::stroke_rounded(&content_painter, preview_rect, 8.0, theme.border(), 1.0);
        let preview_hit = preview_rect.intersect(viewport);
        let preview_response = ui.interact(
            preview_hit,
            Id::unique(("compact-preview", rel_path)),
            Sense::click_and_drag(),
        );
        if preview_response.hovered() && self.compact_zoom > 1.0 {
            ctx.set_cursor_icon(if preview_response.dragged() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            });
        }
        if let Some(pointer) = pointer {
            if preview_hit.contains(pointer)
                && wheel_delta.abs() > 0.0
                && (self.compact_zoom > 1.0 || wheel_delta > 0.0)
            {
                let factor = (1.0 + wheel_delta * 0.0015).clamp(0.8, 1.25);
                self.compact_zoom = (self.compact_zoom * factor).clamp(1.0, 4.0);
                if self.compact_zoom <= 1.0 {
                    self.compact_zoom = 1.0;
                    self.compact_zoom_offset = Vec2::ZERO;
                }
                wheel_consumed = true;
            }
        }
        if preview_response.dragged() && self.compact_zoom > 1.0 {
            self.compact_zoom_offset += preview_response.drag_delta();
        }
        let preview_painter = ui.painter().with_clip_rect(preview_hit);
        if let Some(preview) = &self.preview {
            let texture_size = preview.handle.resolution_vec2();
            if texture_size.x > 0.0 && texture_size.y > 0.0 {
                let scale = (preview_rect.width() / texture_size.x)
                    .min(preview_rect.height() / texture_size.y);
                let fit_size = texture_size * scale;
                let draw_size = fit_size * self.compact_zoom;
                let max_offset = Vec2::new(
                    ((draw_size.x - preview_rect.width()) / 2.0).max(0.0),
                    ((draw_size.y - preview_rect.height()) / 2.0).max(0.0),
                );
                self.compact_zoom_offset.x = self
                    .compact_zoom_offset
                    .x
                    .clamp(-max_offset.x, max_offset.x);
                self.compact_zoom_offset.y = self
                    .compact_zoom_offset
                    .y
                    .clamp(-max_offset.y, max_offset.y);
                let draw_rect = Rect::from_center_size(
                    preview_rect.center() + self.compact_zoom_offset,
                    draw_size,
                );
                preview_painter.image(
                    preview.handle.id(),
                    draw_rect,
                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        } else {
            self.paint_icon(
                ctx,
                &preview_painter,
                "ImageIcon",
                Rect::from_center_size(preview_rect.center(), Vec2::splat(32.0)),
                theme.muted_fg(),
            );
        }
        if self.compact_zoom != 1.0 {
            let badge = Rect::from_min_size(
                egui::pos2(preview_rect.left() + 8.0, preview_rect.bottom() - 26.0),
                Vec2::new(48.0, 18.0),
            );
            widgets::fill_rounded(
                &preview_painter,
                badge,
                9.0,
                theme.background().gamma_multiply(0.85),
            );
            preview_painter.text(
                badge.center(),
                Align2::CENTER_CENTER,
                format!("{}%", (self.compact_zoom * 100.0).round() as i32),
                fonts::mono(10.0),
                theme.muted_fg(),
            );
        }
        if (self.compact_zoom != 1.0 || self.compact_zoom_offset != Vec2::ZERO)
            && preview_rect.top() + 6.0 >= viewport.top()
        {
            let reset_rect = Rect::from_min_size(
                egui::pos2(preview_rect.right() - 62.0, preview_rect.top() + 6.0),
                Vec2::new(56.0, 24.0),
            );
            if self.compact_button(
                ctx,
                ui,
                reset_rect,
                "重置",
                Some("RotateCcw"),
                false,
                false,
                false,
                true,
                "compact-reset-zoom",
            ) {
                self.compact_zoom = 1.0;
                self.compact_zoom_offset = Vec2::ZERO;
            }
        }
        y += preview_h + 8.0;

        // action buttons
        let action_gap = 6.0;
        let action_w = (content_w - action_gap * 3.0) / 4.0;
        let action_rects: Vec<Rect> = (0..4)
            .map(|index| {
                Rect::from_min_size(
                    egui::pos2(content_x + index as f32 * (action_w + action_gap), y),
                    Vec2::new(action_w, 32.0),
                )
            })
            .collect();
        if self.compact_button(
            ctx,
            ui,
            action_rects[0],
            "打开",
            Some("ExternalLink"),
            false,
            false,
            false,
            true,
            "compact-open-file",
        ) {
            self.open_file(rel_path);
        }
        if self.compact_button(
            ctx,
            ui,
            action_rects[1],
            "位置",
            Some("FolderOpen"),
            false,
            false,
            false,
            true,
            "compact-open-location",
        ) {
            self.open_image_location(rel_path);
        }
        let favorite = self.is_favorite(rel_path);
        if self.compact_button(
            ctx,
            ui,
            action_rects[2],
            "收藏",
            Some("Heart"),
            false,
            false,
            favorite,
            true,
            "compact-toggle-favorite",
        ) {
            self.toggle_favorite(rel_path);
            self.compact_filter_key.clear();
            self.set_status(if favorite {
                "已取消收藏"
            } else {
                "已加入收藏"
            });
        }
        let armed = self
            .compact_delete_armed
            .as_ref()
            .map(|(path, at)| path == rel_path && at.elapsed() < Duration::from_secs(3))
            .unwrap_or(false);
        if self.compact_button(
            ctx,
            ui,
            action_rects[3],
            if armed { "确认" } else { "删除" },
            Some("Trash2"),
            false,
            true,
            false,
            true,
            "compact-delete-image",
        ) {
            if armed {
                self.perform_delete(ctx, rel_path);
                self.compact_selected_image = None;
                self.compact_selected.remove(rel_path);
                self.preview = None;
                self.preview_request = None;
                self.compact_delete_armed = None;
                self.set_status("已移至回收站");
                return;
            }
            self.compact_delete_armed = Some((rel_path.to_owned(), Instant::now()));
            self.set_status("再次点击删除可移至回收站");
        }
        y += 32.0 + 8.0;

        // copy buttons
        let copy_w = (content_w - 6.0) / 2.0;
        let copy_name_rect = Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(copy_w, 30.0));
        let copy_path_rect = Rect::from_min_size(
            egui::pos2(content_x + copy_w + 6.0, y),
            Vec2::new(copy_w, 30.0),
        );
        if self.compact_button(
            ctx,
            ui,
            copy_name_rect,
            "文件名",
            Some("Copy"),
            false,
            false,
            false,
            true,
            "compact-copy-name",
        ) {
            ctx.copy_text(item.name.clone());
            self.set_status("已复制文件名");
        }
        if self.compact_button(
            ctx,
            ui,
            copy_path_rect,
            "路径",
            Some("FileImage"),
            false,
            false,
            false,
            true,
            "compact-copy-path",
        ) {
            ctx.copy_text(item.rel_path.clone());
            self.set_status("已复制路径");
        }
        y += 30.0 + 8.0;

        let metadata = self.metadata_details.get(rel_path).cloned();
        let metadata_loading = self.metadata_requests.contains(rel_path);
        let positive = metadata
            .as_ref()
            .map(|detail| detail.positive.clone())
            .filter(|text| !text.trim().is_empty())
            .or_else(|| {
                if item.prompt.trim().is_empty() {
                    None
                } else {
                    Some(item.prompt.clone())
                }
            });
        let negative = metadata
            .as_ref()
            .map(|detail| detail.negative.clone())
            .filter(|text| !text.trim().is_empty())
            .or_else(|| {
                if item.negative.trim().is_empty() {
                    None
                } else {
                    Some(item.negative.clone())
                }
            });
        if positive.is_some() || negative.is_some() {
            if self.compact_button(
                ctx,
                ui,
                Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, 32.0)),
                "用提示词助手打开",
                Some("Wand2"),
                false,
                false,
                false,
                true,
                "compact-open-prompt",
            ) {
                self.restore_main_window(ctx);
                if let Some(text) = &positive {
                    self.prompt_positive = text.clone();
                }
                if let Some(text) = &negative {
                    self.prompt_negative = text.clone();
                }
                self.prompt_editor = PromptEditorTab::Positive;
                self.prompt_source_path = item.rel_path.clone();
                self.prompt_context_label = item.name.clone();
                self.prompt_context_pending = true;
                self.gate = GateScreen::Prompt;
                self.set_status("已从灵动小窗带入提示词");
                return;
            }
            y += 32.0 + 10.0;
        }

        // facts
        let mut facts: Vec<(String, String)> = Vec::new();
        facts.push(("文件大小".to_owned(), format_size(item.size)));
        facts.push(("修改时间".to_owned(), compact_time_label(&item.mod_time)));
        let width = metadata
            .as_ref()
            .map(|detail| detail.width)
            .filter(|value| *value > 0)
            .unwrap_or(item.width);
        let height = metadata
            .as_ref()
            .map(|detail| detail.height)
            .filter(|value| *value > 0)
            .unwrap_or(item.height);
        if width > 0 && height > 0 {
            facts.push(("尺寸".to_owned(), format!("{width} × {height}")));
        }
        let model = metadata
            .as_ref()
            .map(|detail| detail.model.clone())
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| item.model.clone());
        if !model.trim().is_empty() {
            facts.push(("模型".to_owned(), model));
        }
        if let Some(detail) = &metadata {
            if !detail.sampler.trim().is_empty() {
                facts.push(("采样器".to_owned(), detail.sampler.clone()));
            }
            if !detail.seed.trim().is_empty() {
                facts.push(("Seed".to_owned(), detail.seed.clone()));
            }
            if !detail.steps.trim().is_empty() {
                facts.push(("Steps".to_owned(), detail.steps.clone()));
            }
            if !detail.cfg.trim().is_empty() {
                facts.push(("CFG".to_owned(), detail.cfg.clone()));
            }
        } else if !item.sampler.trim().is_empty() {
            facts.push(("采样器".to_owned(), item.sampler.clone()));
        }
        let fact_gap = 8.0;
        let fact_w = (content_w - fact_gap) / 2.0;
        let fact_h = 44.0;
        for (index, (label, value)) in facts.iter().enumerate() {
            let row = index / 2;
            let col = index % 2;
            let fact_rect = Rect::from_min_size(
                egui::pos2(
                    content_x + col as f32 * (fact_w + fact_gap),
                    y + row as f32 * (fact_h + fact_gap),
                ),
                Vec2::new(fact_w, fact_h),
            );
            widgets::fill_rounded(&content_painter, fact_rect, 7.0, theme.card());
            widgets::stroke_rounded(&content_painter, fact_rect, 7.0, theme.border(), 1.0);
            content_painter.text(
                egui::pos2(fact_rect.left() + 10.0, fact_rect.top() + 13.0),
                Align2::LEFT_CENTER,
                label,
                fonts::regular(10.0),
                theme.muted_fg(),
            );
            let value_galley = widgets::single_line(
                &content_painter,
                value,
                fonts::bold(11.0),
                theme.fg(),
                (fact_rect.width() - 20.0).max(20.0),
            );
            content_painter.galley(
                egui::pos2(fact_rect.left() + 10.0, fact_rect.top() + 26.0),
                value_galley,
                theme.fg(),
            );
        }
        let fact_rows = facts.len().div_ceil(2);
        y += fact_rows as f32 * (fact_h + fact_gap) + 2.0;

        // tags card
        let selected_tag_ids: Vec<String> =
            self.image_tags.get(rel_path).cloned().unwrap_or_default();
        let all_tags = self.tags.clone();
        let selected_tags: Vec<Tag> = selected_tag_ids
            .iter()
            .filter_map(|id| all_tags.iter().find(|tag| &tag.id == id).cloned())
            .collect();
        let available_tags: Vec<Tag> = all_tags
            .iter()
            .filter(|tag| !selected_tag_ids.contains(&tag.id))
            .cloned()
            .collect();
        let tag_card_top = y;
        let tag_pad = 10.0;
        let chip_h = 22.0;
        let chip_gap = 6.0;
        let mut chip_rects: Vec<(Rect, String)> = Vec::new();
        let mut chip_x = content_x + tag_pad;
        let mut chip_y = tag_card_top + 30.0;
        let chip_max_x = content_x + content_w - tag_pad;
        for tag in &selected_tags {
            let text_w = content_painter
                .layout_no_wrap(tag.name.clone(), fonts::regular(10.5), theme.fg())
                .size()
                .x;
            let chip_w = (text_w + 42.0).min(content_w - tag_pad * 2.0);
            if chip_x + chip_w > chip_max_x && chip_x > content_x + tag_pad {
                chip_x = content_x + tag_pad;
                chip_y += chip_h + chip_gap;
            }
            chip_rects.push((
                Rect::from_min_size(egui::pos2(chip_x, chip_y), Vec2::new(chip_w, chip_h)),
                tag.id.clone(),
            ));
            chip_x += chip_w + chip_gap;
        }
        let chip_rows = if selected_tags.is_empty() {
            1
        } else {
            ((chip_y - (tag_card_top + 30.0)) / (chip_h + chip_gap)).round() as usize + 1
        };
        let add_tag_row = !available_tags.is_empty();
        let tag_card_h = tag_pad
            + 18.0
            + 6.0
            + chip_rows as f32 * chip_h
            + (chip_rows.saturating_sub(1)) as f32 * chip_gap
            + if add_tag_row { 34.0 } else { 0.0 }
            + tag_pad;
        let tag_card = Rect::from_min_size(
            egui::pos2(content_x, tag_card_top),
            Vec2::new(content_w, tag_card_h),
        );
        widgets::fill_rounded(&content_painter, tag_card, 7.0, theme.card());
        widgets::stroke_rounded(&content_painter, tag_card, 7.0, theme.border(), 1.0);
        self.paint_icon(
            ctx,
            &content_painter,
            "Tag",
            Rect::from_center_size(
                egui::pos2(
                    tag_card.left() + tag_pad + 6.0,
                    tag_card.top() + tag_pad + 6.0,
                ),
                Vec2::splat(13.0),
            ),
            theme.muted_fg(),
        );
        content_painter.text(
            egui::pos2(
                tag_card.left() + tag_pad + 18.0,
                tag_card.top() + tag_pad + 6.0,
            ),
            Align2::LEFT_CENTER,
            "标签",
            fonts::bold(11.0),
            theme.fg(),
        );
        if selected_tags.is_empty() {
            content_painter.text(
                egui::pos2(tag_card.left() + tag_pad, tag_card.top() + tag_pad + 28.0),
                Align2::LEFT_CENTER,
                "暂无标签",
                fonts::regular(10.5),
                theme.muted_fg(),
            );
        }
        let mut remove_tag: Option<String> = None;
        for (chip_rect, tag_id) in &chip_rects {
            let tag = selected_tags.iter().find(|tag| &tag.id == tag_id);
            let response = ui.interact(
                *chip_rect,
                Id::unique(("compact-tag-chip", tag_id.as_str())),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            widgets::fill_rounded(&content_painter, *chip_rect, 5.0, theme.muted());
            widgets::stroke_rounded(&content_painter, *chip_rect, 5.0, theme.border(), 1.0);
            let color = tag
                .map(|tag| parse_tag_color(&tag.color))
                .unwrap_or(Color32::from_rgb(100, 116, 139));
            content_painter.circle_filled(
                egui::pos2(chip_rect.left() + 10.0, chip_rect.center().y),
                3.0,
                color,
            );
            let name = tag.map(|tag| tag.name.as_str()).unwrap_or("");
            let name_galley = widgets::single_line(
                &content_painter,
                name,
                fonts::regular(10.5),
                theme.fg(),
                (chip_rect.width() - 32.0).max(10.0),
            );
            content_painter.galley(
                egui::pos2(
                    chip_rect.left() + 17.0,
                    chip_rect.center().y - name_galley.size().y / 2.0,
                ),
                name_galley,
                theme.fg(),
            );
            self.paint_icon(
                ctx,
                &content_painter,
                "X",
                Rect::from_center_size(
                    egui::pos2(chip_rect.right() - 10.0, chip_rect.center().y),
                    Vec2::splat(10.0),
                ),
                theme.muted_fg(),
            );
            if response.clicked() {
                remove_tag = Some(tag_id.clone());
            }
        }
        if let Some(tag_id) = remove_tag {
            match comfy_core::library::remove_tag_from_image(&self.data_dir, rel_path, &tag_id) {
                Ok(_) => {
                    self.image_tags = comfy_core::library::load_image_tags(&self.data_dir);
                    self.compact_filter_key.clear();
                    self.set_status("标签已移除");
                }
                Err(error) => self.set_status(format!("移除标签失败：{error}")),
            }
        }
        if add_tag_row {
            let add_rect = Rect::from_min_size(
                egui::pos2(
                    tag_card.left() + tag_pad,
                    tag_card.bottom() - tag_pad - 26.0,
                ),
                Vec2::new(88.0, 26.0),
            );
            if self.compact_button(
                ctx,
                ui,
                add_rect,
                "添加标签",
                Some("Plus"),
                false,
                false,
                self.compact_tag_menu_open,
                true,
                "compact-add-tag",
            ) {
                self.compact_tag_menu_open = !self.compact_tag_menu_open;
                self.compact_tag_scroll = 0.0;
            }
            if self.compact_tag_menu_open {
                let menu_h = (available_tags.len() as f32 * 28.0 + 8.0).min(160.0);
                let mut menu_rect = Rect::from_min_size(
                    egui::pos2(add_rect.left(), add_rect.bottom() + 4.0),
                    Vec2::new(180.0, menu_h),
                );
                if menu_rect.bottom() > viewport.bottom() - 8.0 {
                    menu_rect = Rect::from_min_size(
                        egui::pos2(
                            add_rect.left(),
                            (add_rect.top() - 4.0 - menu_h).max(viewport.top() + 8.0),
                        ),
                        Vec2::new(180.0, menu_h),
                    );
                }
                let menu_painter = ui.painter().with_clip_rect(viewport);
                widgets::soft_shadow(&menu_painter, menu_rect, 10.0, 0.4);
                widgets::fill_glass_rounded(&menu_painter, menu_rect, 8.0, theme.popover());
                widgets::stroke_rounded(&menu_painter, menu_rect, 8.0, theme.border(), 1.0);
                let content_h = available_tags.len() as f32 * 28.0 + 8.0;
                let max_scroll = (content_h - menu_rect.height()).max(0.0);
                if let Some(pointer) = pointer {
                    if menu_rect.contains(pointer) && wheel_delta.abs() > 0.0 {
                        self.compact_tag_scroll =
                            (self.compact_tag_scroll - wheel_delta).clamp(0.0, max_scroll);
                    }
                }
                self.compact_tag_scroll = self.compact_tag_scroll.clamp(0.0, max_scroll);
                let menu_clip = ui.painter().with_clip_rect(menu_rect);
                let mut add_tag: Option<String> = None;
                for (index, tag) in available_tags.iter().enumerate() {
                    let row_rect = Rect::from_min_size(
                        egui::pos2(
                            menu_rect.left() + 4.0,
                            menu_rect.top() + 4.0 + index as f32 * 28.0 - self.compact_tag_scroll,
                        ),
                        Vec2::new(menu_rect.width() - 8.0, 26.0),
                    );
                    if row_rect.bottom() < menu_rect.top() || row_rect.top() > menu_rect.bottom() {
                        continue;
                    }
                    let response = ui.interact(
                        row_rect,
                        Id::unique(("compact-tag-option", tag.id.as_str())),
                        Sense::click(),
                    );
                    if response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        widgets::fill_rounded(&menu_clip, row_rect, 5.0, theme.accent());
                    }
                    menu_clip.circle_filled(
                        egui::pos2(row_rect.left() + 10.0, row_rect.center().y),
                        3.0,
                        parse_tag_color(&tag.color),
                    );
                    let galley = widgets::single_line(
                        &menu_clip,
                        &tag.name,
                        fonts::regular(11.0),
                        theme.fg(),
                        (row_rect.width() - 26.0).max(20.0),
                    );
                    menu_clip.galley(
                        egui::pos2(
                            row_rect.left() + 18.0,
                            row_rect.center().y - galley.size().y / 2.0,
                        ),
                        galley,
                        theme.fg(),
                    );
                    if response.clicked() {
                        add_tag = Some(tag.id.clone());
                    }
                }
                if let Some(tag_id) = add_tag {
                    match comfy_core::library::add_tag_to_image(&self.data_dir, rel_path, &tag_id) {
                        Ok(_) => {
                            self.image_tags = comfy_core::library::load_image_tags(&self.data_dir);
                            self.compact_filter_key.clear();
                            self.compact_tag_menu_open = false;
                            self.set_status("标签已添加");
                        }
                        Err(error) => self.set_status(format!("添加标签失败：{error}")),
                    }
                }
            }
        }
        y += tag_card_h + 10.0;

        // note card
        let note_card_h = 124.0;
        let note_card =
            Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, note_card_h));
        widgets::fill_rounded(&content_painter, note_card, 7.0, theme.card());
        widgets::stroke_rounded(&content_painter, note_card, 7.0, theme.border(), 1.0);
        self.paint_icon(
            ctx,
            &content_painter,
            "StickyNote",
            Rect::from_center_size(
                egui::pos2(
                    note_card.left() + tag_pad + 6.0,
                    note_card.top() + tag_pad + 6.0,
                ),
                Vec2::splat(13.0),
            ),
            theme.muted_fg(),
        );
        content_painter.text(
            egui::pos2(
                note_card.left() + tag_pad + 18.0,
                note_card.top() + tag_pad + 6.0,
            ),
            Align2::LEFT_CENTER,
            "备注",
            fonts::bold(11.0),
            theme.fg(),
        );
        let save_rect = Rect::from_min_size(
            egui::pos2(note_card.right() - tag_pad - 88.0, note_card.top() + 4.0),
            Vec2::new(42.0, 22.0),
        );
        let clear_rect = Rect::from_min_size(
            egui::pos2(note_card.right() - tag_pad - 42.0, note_card.top() + 4.0),
            Vec2::new(42.0, 22.0),
        );
        let note_dirty =
            self.compact_note_draft != self.notes.get(rel_path).cloned().unwrap_or_default();
        let has_note = self
            .notes
            .get(rel_path)
            .map(|note| !note.trim().is_empty())
            .unwrap_or(false);
        if self.compact_button(
            ctx,
            ui,
            save_rect,
            "保存",
            None,
            false,
            false,
            false,
            note_dirty,
            "compact-save-note",
        ) {
            match comfy_core::library::set_image_note(
                &self.data_dir,
                rel_path,
                &self.compact_note_draft,
            ) {
                Ok(_) => {
                    self.notes = comfy_core::library::load_image_notes(&self.data_dir);
                    self.compact_filter_key.clear();
                    self.set_status("备注已保存");
                }
                Err(error) => self.set_status(format!("保存备注失败：{error}")),
            }
        }
        if self.compact_button(
            ctx,
            ui,
            clear_rect,
            "清空",
            None,
            false,
            false,
            false,
            has_note,
            "compact-clear-note",
        ) {
            match comfy_core::library::delete_image_note(&self.data_dir, rel_path) {
                Ok(_) => {
                    self.notes = comfy_core::library::load_image_notes(&self.data_dir);
                    self.compact_note_draft.clear();
                    self.compact_filter_key.clear();
                    self.set_status("备注已清空");
                }
                Err(error) => self.set_status(format!("清空备注失败：{error}")),
            }
        }
        let note_rect = Rect::from_min_size(
            egui::pos2(note_card.left() + tag_pad, note_card.top() + 32.0),
            Vec2::new(note_card.width() - tag_pad * 2.0, 80.0),
        );
        let note_frame = egui::Frame::NONE
            .fill(theme.background())
            .stroke(egui::Stroke::new(1.0, theme.tokens.input.to_color32()))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::symmetric(8, 6));
        widgets::put_fitted(
            ui,
            note_rect,
            egui::TextEdit::multiline(&mut self.compact_note_draft)
                .id(Id::unique(("compact-note", rel_path)))
                .frame(note_frame)
                .desired_width(f32::INFINITY)
                .desired_rows(3)
                .font(fonts::regular(11.0))
                .text_color(theme.fg())
                .hint_text(egui::RichText::new("给这张图写一点备注").color(theme.muted_fg())),
        );
        y += note_card_h + 10.0;

        // loras
        let loras: Vec<String> = metadata
            .as_ref()
            .map(|detail| detail.loras.clone())
            .filter(|list| !list.is_empty())
            .unwrap_or_else(|| item.loras.clone());
        if !loras.is_empty() {
            let lora_pad = 10.0;
            let mut lora_x = content_x + lora_pad;
            let mut lora_y = y + 26.0;
            let mut lora_rects: Vec<(Rect, String)> = Vec::new();
            for lora in &loras {
                let text_w = content_painter
                    .layout_no_wrap(lora.clone(), fonts::regular(10.5), theme.fg())
                    .size()
                    .x;
                let chip_w = (text_w + 16.0).min(content_w - lora_pad * 2.0);
                if lora_x + chip_w > content_x + content_w - lora_pad
                    && lora_x > content_x + lora_pad
                {
                    lora_x = content_x + lora_pad;
                    lora_y += 22.0 + 6.0;
                }
                lora_rects.push((
                    Rect::from_min_size(egui::pos2(lora_x, lora_y), Vec2::new(chip_w, 22.0)),
                    lora.clone(),
                ));
                lora_x += chip_w + 6.0;
            }
            let lora_rows = ((lora_y - (y + 26.0)) / 28.0).round() as usize + 1;
            let lora_card_h = 26.0
                + lora_rows as f32 * 22.0
                + (lora_rows.saturating_sub(1)) as f32 * 6.0
                + lora_pad;
            let lora_card =
                Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, lora_card_h));
            widgets::fill_rounded(&content_painter, lora_card, 7.0, theme.card());
            widgets::stroke_rounded(&content_painter, lora_card, 7.0, theme.border(), 1.0);
            content_painter.text(
                egui::pos2(lora_card.left() + lora_pad, lora_card.top() + 13.0),
                Align2::LEFT_CENTER,
                "LoRA",
                fonts::regular(10.0),
                theme.muted_fg(),
            );
            for (chip_rect, lora) in &lora_rects {
                widgets::fill_rounded(&content_painter, *chip_rect, 5.0, theme.muted());
                widgets::stroke_rounded(&content_painter, *chip_rect, 5.0, theme.border(), 1.0);
                let galley = widgets::single_line(
                    &content_painter,
                    lora,
                    fonts::regular(10.5),
                    theme.fg(),
                    (chip_rect.width() - 12.0).max(10.0),
                );
                content_painter.galley(
                    egui::pos2(
                        chip_rect.left() + 6.0,
                        chip_rect.center().y - galley.size().y / 2.0,
                    ),
                    galley,
                    theme.fg(),
                );
            }
            y += lora_card_h + 10.0;
        }

        // metadata
        if metadata_loading && metadata.is_none() {
            let loading_card =
                Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, 40.0));
            widgets::fill_rounded(&content_painter, loading_card, 7.0, theme.card());
            widgets::stroke_rounded(&content_painter, loading_card, 7.0, theme.border(), 1.0);
            self.paint_icon(
                ctx,
                &content_painter,
                "Loader2",
                Rect::from_center_size(
                    egui::pos2(loading_card.left() + 20.0, loading_card.center().y),
                    Vec2::splat(14.0),
                ),
                theme.muted_fg(),
            );
            content_painter.text(
                egui::pos2(loading_card.left() + 34.0, loading_card.center().y),
                Align2::LEFT_CENTER,
                "正在读取元数据",
                fonts::regular(10.5),
                theme.muted_fg(),
            );
            y += 48.0;
        } else if let Some(detail) = &metadata {
            let mut drew_any = false;
            if !detail.positive.trim().is_empty() {
                drew_any = true;
                let galley = widgets::wrapped(
                    &content_painter,
                    &detail.positive,
                    fonts::regular(10.5),
                    theme.muted_fg(),
                    content_w - 20.0,
                    8,
                );
                let body_h = galley.size().y.min(128.0) + 12.0;
                let card_h = 30.0 + body_h;
                let card_rect =
                    Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, card_h));
                widgets::fill_rounded(&content_painter, card_rect, 7.0, theme.card());
                widgets::stroke_rounded(&content_painter, card_rect, 7.0, theme.border(), 1.0);
                self.paint_icon(
                    ctx,
                    &content_painter,
                    "FileText",
                    Rect::from_center_size(
                        egui::pos2(card_rect.left() + 18.0, card_rect.top() + 15.0),
                        Vec2::splat(13.0),
                    ),
                    theme.muted_fg(),
                );
                content_painter.text(
                    egui::pos2(card_rect.left() + 30.0, card_rect.top() + 15.0),
                    Align2::LEFT_CENTER,
                    "正向 Prompt",
                    fonts::bold(10.5),
                    theme.fg(),
                );
                let copy_rect = Rect::from_min_size(
                    egui::pos2(card_rect.right() - 70.0, card_rect.top() + 4.0),
                    Vec2::new(62.0, 22.0),
                );
                if self.compact_button(
                    ctx,
                    ui,
                    copy_rect,
                    "复制",
                    Some("Copy"),
                    false,
                    false,
                    false,
                    true,
                    "compact-copy-positive",
                ) {
                    ctx.copy_text(detail.positive.clone());
                    self.set_status("已复制正向 Prompt");
                }
                content_painter.galley(
                    egui::pos2(card_rect.left() + 10.0, card_rect.top() + 34.0),
                    galley,
                    theme.muted_fg(),
                );
                y += card_h + 8.0;
            }
            if !detail.negative.trim().is_empty() {
                drew_any = true;
                let galley = widgets::wrapped(
                    &content_painter,
                    &detail.negative,
                    fonts::regular(10.5),
                    theme.muted_fg(),
                    content_w - 20.0,
                    7,
                );
                let body_h = galley.size().y.min(112.0) + 12.0;
                let card_h = 30.0 + body_h;
                let card_rect =
                    Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, card_h));
                widgets::fill_rounded(&content_painter, card_rect, 7.0, theme.card());
                widgets::stroke_rounded(&content_painter, card_rect, 7.0, theme.border(), 1.0);
                self.paint_icon(
                    ctx,
                    &content_painter,
                    "FileText",
                    Rect::from_center_size(
                        egui::pos2(card_rect.left() + 18.0, card_rect.top() + 15.0),
                        Vec2::splat(13.0),
                    ),
                    theme.muted_fg(),
                );
                content_painter.text(
                    egui::pos2(card_rect.left() + 30.0, card_rect.top() + 15.0),
                    Align2::LEFT_CENTER,
                    "反向 Prompt",
                    fonts::bold(10.5),
                    theme.fg(),
                );
                let copy_rect = Rect::from_min_size(
                    egui::pos2(card_rect.right() - 70.0, card_rect.top() + 4.0),
                    Vec2::new(62.0, 22.0),
                );
                if self.compact_button(
                    ctx,
                    ui,
                    copy_rect,
                    "复制",
                    Some("Copy"),
                    false,
                    false,
                    false,
                    true,
                    "compact-copy-negative",
                ) {
                    ctx.copy_text(detail.negative.clone());
                    self.set_status("已复制反向 Prompt");
                }
                content_painter.galley(
                    egui::pos2(card_rect.left() + 10.0, card_rect.top() + 34.0),
                    galley,
                    theme.muted_fg(),
                );
                y += card_h + 8.0;
            }
            if !detail.prompt.trim().is_empty() || !detail.workflow.trim().is_empty() {
                drew_any = true;
                let button_w = (content_w - 6.0) / 2.0;
                let prompt_rect =
                    Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(button_w, 32.0));
                let workflow_rect = Rect::from_min_size(
                    egui::pos2(content_x + button_w + 6.0, y),
                    Vec2::new(button_w, 32.0),
                );
                if !detail.prompt.trim().is_empty()
                    && self.compact_button(
                        ctx,
                        ui,
                        prompt_rect,
                        "Prompt JSON",
                        Some("Copy"),
                        false,
                        false,
                        false,
                        true,
                        "compact-copy-prompt-json",
                    )
                {
                    ctx.copy_text(detail.prompt.clone());
                    self.set_status("已复制 Prompt JSON");
                }
                if !detail.workflow.trim().is_empty()
                    && self.compact_button(
                        ctx,
                        ui,
                        workflow_rect,
                        "Workflow",
                        Some("Copy"),
                        false,
                        false,
                        false,
                        true,
                        "compact-copy-workflow",
                    )
                {
                    ctx.copy_text(detail.workflow.clone());
                    self.set_status("已复制 Workflow");
                }
                y += 32.0 + 8.0;
            }
            if !drew_any {
                let empty_card =
                    Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, 48.0));
                widgets::fill_rounded(&content_painter, empty_card, 7.0, theme.card());
                widgets::stroke_rounded(&content_painter, empty_card, 7.0, theme.border(), 1.0);
                content_painter.text(
                    egui::pos2(empty_card.left() + 10.0, empty_card.center().y),
                    Align2::LEFT_CENTER,
                    "当前图片没有检测到可读取的 PNG 生成元数据。",
                    fonts::regular(10.5),
                    theme.muted_fg(),
                );
                y += 56.0;
            }
        } else if !metadata_loading {
            let empty_card =
                Rect::from_min_size(egui::pos2(content_x, y), Vec2::new(content_w, 48.0));
            widgets::fill_rounded(&content_painter, empty_card, 7.0, theme.card());
            widgets::stroke_rounded(&content_painter, empty_card, 7.0, theme.border(), 1.0);
            content_painter.text(
                egui::pos2(empty_card.left() + 10.0, empty_card.center().y),
                Align2::LEFT_CENTER,
                "当前图片没有检测到可读取的 PNG 生成元数据。",
                fonts::regular(10.5),
                theme.muted_fg(),
            );
            y += 56.0;
        }

        let content_bottom = y + self.compact_detail_scroll;
        let content_h = (content_bottom - viewport.top() + 12.0).max(viewport.height());
        let max_scroll = (content_h - viewport.height()).max(0.0);
        if !wheel_consumed {
            if let Some(pointer) = pointer {
                if viewport.contains(pointer) && wheel_delta.abs() > 0.0 {
                    self.compact_detail_scroll =
                        (self.compact_detail_scroll - wheel_delta).clamp(0.0, max_scroll);
                }
            }
        }
        self.compact_detail_scroll = self.compact_detail_scroll.clamp(0.0, max_scroll);
        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(viewport.right() - 5.0, viewport.top() + 4.0),
                Vec2::new(3.0, viewport.height() - 8.0),
            );
            widgets::fill_rounded(
                &content_painter,
                track,
                1.5,
                theme.muted_fg().gamma_multiply(0.18),
            );
            let thumb_h =
                widgets::scrollbar_thumb_height(track.height(), viewport.height(), content_h, 20.0);
            let thumb_y = track.top()
                + (track.height() - thumb_h)
                    * (self.compact_detail_scroll / max_scroll).clamp(0.0, 1.0);
            let thumb =
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(3.0, thumb_h));
            widgets::fill_rounded(
                &content_painter,
                thumb,
                1.5,
                theme.muted_fg().gamma_multiply(0.55),
            );
        }
    }

    fn draw_compact_confirm(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        area: Rect,
        theme: &comfy_ui::theme::Theme,
    ) {
        let Some(confirm) = self.compact_confirm.clone() else {
            return;
        };
        ui.interact(
            area,
            egui::Id::unique("compact-confirm-backdrop"),
            Sense::click(),
        );
        let painter = ui.painter().with_clip_rect(area);
        painter.rect_filled(area, 0.0, Color32::from_black_alpha(150));
        let card_w = (area.width() - 32.0).min(320.0);
        let card = Rect::from_center_size(area.center(), Vec2::new(card_w, 190.0));
        widgets::dialog_shadow(&painter, card, 10.0);
        widgets::fill_glass_rounded(&painter, card, 10.0, theme.popover());
        widgets::stroke_rounded(&painter, card, 10.0, theme.border(), 1.0);
        painter.text(
            egui::pos2(card.left() + 16.0, card.top() + 24.0),
            Align2::LEFT_CENTER,
            &confirm.title,
            fonts::bold(13.0),
            theme.fg(),
        );
        let message = widgets::wrapped(
            &painter,
            &confirm.message,
            fonts::regular(11.5),
            theme.muted_fg(),
            card.width() - 32.0,
            4,
        );
        painter.galley(
            egui::pos2(card.left() + 16.0, card.top() + 44.0),
            message,
            theme.muted_fg(),
        );
        let cancel_rect = Rect::from_min_size(
            egui::pos2(
                card.right() - 16.0 - 72.0 - 8.0 - 88.0,
                card.bottom() - 46.0,
            ),
            Vec2::new(72.0, 32.0),
        );
        let confirm_rect = Rect::from_min_size(
            egui::pos2(card.right() - 16.0 - 88.0, card.bottom() - 46.0),
            Vec2::new(88.0, 32.0),
        );
        if self.compact_button(
            ctx,
            ui,
            cancel_rect,
            "取消",
            None,
            false,
            false,
            false,
            true,
            "compact-confirm-cancel",
        ) {
            self.compact_confirm = None;
            return;
        }
        if self.compact_button(
            ctx,
            ui,
            confirm_rect,
            &confirm.confirm_text,
            None,
            false,
            confirm.danger,
            false,
            true,
            "compact-confirm-ok",
        ) {
            self.compact_confirm = None;
            match confirm.action {
                CompactConfirmAction::BatchDelete => {
                    let targets: Vec<String> = self.compact_selected.iter().cloned().collect();
                    for rel_path in &targets {
                        self.perform_delete(ctx, rel_path);
                    }
                    self.compact_selected.clear();
                    self.compact_filter_key.clear();
                    self.set_status("已批量移至回收站");
                }
                CompactConfirmAction::ClearCache => {
                    match comfy_core::health::clear_preview_cache(&self.data_dir) {
                        Ok(result) => {
                            self.compact_filter_key.clear();
                            self.set_status(format!(
                                "已清空 {} 个缓存文件，释放 {}",
                                result.deleted_files,
                                format_size(result.bytes_freed)
                            ));
                        }
                        Err(error) => self.set_status(format!("清理失败：{error}")),
                    }
                }
            }
        }
    }

    fn draw_compact_toast(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        area: Rect,
        theme: &comfy_ui::theme::Theme,
    ) {
        let Some((message, at)) = self.status.clone() else {
            return;
        };
        if at.elapsed() >= Duration::from_secs(3) {
            return;
        }
        let painter = ui.painter().with_clip_rect(area);
        let galley = widgets::single_line(
            &painter,
            &message,
            fonts::regular(11.0),
            theme.fg(),
            (area.width() - 48.0).max(80.0),
        );
        let width = (galley.size().x + 24.0).min(area.width() - 24.0);
        let toast = Rect::from_min_size(
            egui::pos2(area.center().x - width / 2.0, area.bottom() - 40.0),
            Vec2::new(width, 28.0),
        );
        widgets::soft_shadow(&painter, toast, 10.0, 0.4);
        widgets::fill_glass_rounded(&painter, toast, 8.0, theme.popover());
        widgets::stroke_rounded(&painter, toast, 8.0, theme.border(), 1.0);
        painter.galley(
            egui::pos2(
                toast.center().x - galley.size().x / 2.0,
                toast.center().y - galley.size().y / 2.0,
            ),
            galley,
            theme.fg(),
        );
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_label_formats_two_digit_month() {
        assert_eq!(compact_folder_label("12"), "12月");
        assert_eq!(compact_folder_label("output"), "output");
    }

    #[test]
    fn time_label_formats_rfc3339_prefix() {
        assert_eq!(
            compact_time_label("2026-12-23T13:45:00+08:00"),
            "12-23 13:45"
        );
        assert_eq!(compact_time_label(""), "");
    }
}
