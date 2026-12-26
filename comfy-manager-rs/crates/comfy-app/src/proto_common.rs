use egui::{Align2, Color32, Context, Id, Painter, Rect, Sense, Stroke, Ui, Vec2};

use comfy_ui::fonts;
use comfy_ui::theme::Theme;
use comfy_ui::widgets;

use crate::{GateScreen, PrototypeApp};

/// Center-crop UV rect so a texture fills `target_size` without stretching (object-fit: cover).
pub fn cover_uv(tex_size: Vec2, target_size: Vec2) -> Rect {
    let tex_aspect = (tex_size.x / tex_size.y.max(1.0)).max(0.01);
    let target_aspect = (target_size.x / target_size.y.max(1.0)).max(0.01);
    if tex_aspect > target_aspect {
        let width = (target_aspect / tex_aspect).clamp(0.01, 1.0);
        let x0 = (1.0 - width) / 2.0;
        Rect::from_min_max(egui::pos2(x0, 0.0), egui::pos2(x0 + width, 1.0))
    } else {
        let height = (tex_aspect / target_aspect).clamp(0.01, 1.0);
        let y0 = (1.0 - height) / 2.0;
        Rect::from_min_max(egui::pos2(0.0, y0), egui::pos2(1.0, y0 + height))
    }
}

pub fn parse_tag_color(value: &str) -> Color32 {
    let hex = value.trim().trim_start_matches('#');
    let parse = |text: &str| u8::from_str_radix(text, 16).ok();
    if hex.len() == 6 {
        if let (Some(r), Some(g), Some(b)) =
            (parse(&hex[0..2]), parse(&hex[2..4]), parse(&hex[4..6]))
        {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::from_rgb(113, 113, 122)
}

struct SidebarItem {
    icon: &'static str,
    label: &'static str,
    target: GateScreen,
}

const SIDEBAR_ITEMS: &[SidebarItem] = &[
    SidebarItem {
        icon: "LayoutDashboard",
        label: "工作台总览",
        target: GateScreen::Home,
    },
    SidebarItem {
        icon: "Calendar",
        label: "日期产出",
        target: GateScreen::DateWorkbench,
    },
];

impl PrototypeApp {
    pub fn paint_icon(
        &mut self,
        ctx: &Context,
        painter: &Painter,
        name: &str,
        rect: Rect,
        color: Color32,
    ) {
        self.icons.draw(ctx, painter, name, rect, color);
    }

    pub fn paint_icon_projected(
        &mut self,
        ctx: &Context,
        painter: &Painter,
        name: &str,
        rect: Rect,
        color: Color32,
        project: impl Fn(egui::Pos2) -> egui::Pos2,
    ) {
        self.icons
            .draw_projected(ctx, painter, name, rect, color, project);
    }

    /// Circular/rounded square icon button matching the 36x36 rounded-xl toolbar buttons.
    pub fn icon_button(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        icon: &str,
        id: impl std::hash::Hash + std::fmt::Debug,
    ) -> bool {
        let response = ui.interact(rect, Id::unique(("icon-btn", id)), Sense::click());
        let hovered = response.hovered();
        if hovered {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let theme = self.theme.clone();
        if hovered {
            let painter = ui.painter();
            widgets::fill_rounded(painter, rect, 10.0, theme.accent());
        }
        let color = if hovered {
            theme.fg()
        } else {
            theme.muted_fg()
        };
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(16.0));
        let painter = ui.painter().clone();
        self.paint_icon(ctx, &painter, icon, icon_rect, color);
        response.clicked()
    }

    /// Search input with leading search icon (real text edit so IME / typing can be verified).
    pub fn search_box(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        placeholder: &str,
        id: impl std::hash::Hash + std::fmt::Debug,
    ) {
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        widgets::fill_rounded(&painter, rect, 12.0, theme.secondary());
        widgets::stroke_rounded(&painter, rect, 12.0, theme.tokens.input.to_color32(), 1.0);
        self.paint_icon(
            ctx,
            &painter,
            "Search",
            Rect::from_center_size(
                egui::pos2(rect.left() + 18.0, rect.center().y),
                Vec2::splat(14.0),
            ),
            theme.muted_fg(),
        );

        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    egui::pos2(rect.left() + 32.0, rect.top() + 8.0),
                    egui::pos2(rect.right() - 10.0, rect.bottom() - 8.0),
                ))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.add(
            egui::TextEdit::singleline(&mut self.search_query)
                .id(Id::unique(("search", id)))
                .frame(egui::Frame::NONE)
                .desired_width(f32::INFINITY)
                .font(fonts::regular(13.0))
                .text_color(theme.fg())
                .hint_text(egui::RichText::new(placeholder).color(theme.muted_fg())),
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn searchable_select(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        id: &str,
        selected: &str,
        placeholder: &str,
        options: &[String],
        searchable: bool,
        search_placeholder: &str,
    ) -> Option<String> {
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        let open = self.select_open.as_deref() == Some(id);
        if open && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.select_open = None;
            return None;
        }
        let response = ui.interact(rect, Id::unique(("select-trigger", id)), Sense::click());
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        widgets::fill_rounded(&painter, rect, 18.0, theme.secondary());
        widgets::stroke_rounded(
            &painter,
            rect,
            18.0,
            if open {
                theme.primary()
            } else if response.hovered() {
                theme.control_border()
            } else {
                theme.tokens.border.to_color32()
            },
            1.0,
        );
        let label = if selected.trim().is_empty() {
            placeholder
        } else {
            selected
        };
        let label_galley = widgets::single_line(
            &painter,
            label,
            fonts::regular(12.0),
            if selected.trim().is_empty() {
                theme.muted_fg()
            } else {
                theme.fg()
            },
            rect.width() - 38.0,
        );
        painter.galley(
            egui::pos2(
                rect.left() + 14.0,
                rect.center().y - label_galley.size().y / 2.0,
            ),
            label_galley,
            theme.fg(),
        );
        self.paint_icon(
            ctx,
            &painter,
            "ChevronDown",
            Rect::from_center_size(
                egui::pos2(rect.right() - 16.0, rect.center().y),
                Vec2::splat(13.0),
            ),
            theme.muted_fg(),
        );
        if response.clicked() {
            if open {
                self.select_open = None;
                return None;
            }
            self.select_open = Some(id.to_owned());
            self.select_query.clear();
            self.select_scroll = 0.0;
            self.select_focus = searchable;
        }
        if !open {
            return None;
        }

        let full = ctx.content_rect();
        let mut backdrop_clicked = false;
        egui::Area::new(Id::unique(("select-backdrop", id)))
            .order(egui::Order::Middle)
            .fixed_pos(full.min)
            .fade_in(false)
            .show(ctx, |ui| {
                let (_, response) = ui.allocate_exact_size(full.size(), Sense::click());
                if response.clicked() {
                    backdrop_clicked = true;
                }
            });
        if backdrop_clicked {
            self.select_open = None;
            return None;
        }

        let mut entries: Vec<(String, String)> = Vec::new();
        if !placeholder.is_empty() && !options.iter().any(|option| option == placeholder) {
            entries.push((String::new(), placeholder.to_owned()));
        }
        for option in options {
            entries.push((option.clone(), option.clone()));
        }
        let query = self.select_query.trim().to_lowercase();
        if searchable && !query.is_empty() {
            entries.retain(|(value, label)| {
                value.to_lowercase().contains(&query) || label.to_lowercase().contains(&query)
            });
        }
        let width = rect.width().max(200.0);
        let row_h = 32.0;
        let search_h = if searchable { 38.0 } else { 0.0 };
        let list_h = (entries.len() as f32 * row_h).clamp(row_h, 256.0);
        let popup_h = 8.0 + search_h + list_h + 8.0;
        let mut popup_pos = egui::pos2(rect.left(), rect.bottom() + 6.0);
        if popup_pos.y + popup_h > full.bottom() - 8.0 {
            popup_pos.y = (rect.top() - 6.0 - popup_h).max(full.top() + 8.0);
        }
        popup_pos.x = popup_pos
            .x
            .min(full.right() - 8.0 - width)
            .max(full.left() + 8.0);
        let popup_rect = Rect::from_min_size(popup_pos, Vec2::new(width, popup_h));
        let mut picked: Option<String> = None;
        egui::Area::new(Id::unique(("select-popup", id)))
            .order(egui::Order::Foreground)
            .fixed_pos(popup_rect.min)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_min_size(popup_rect.size());
                let popup_painter = ui.painter().with_clip_rect(popup_rect);
                widgets::soft_shadow(&popup_painter, popup_rect, 14.0, 0.45);
                widgets::fill_glass_rounded(&popup_painter, popup_rect, 12.0, theme.popover());
                widgets::stroke_rounded(&popup_painter, popup_rect, 12.0, theme.border(), 1.0);
                let mut list_top = popup_rect.top() + 8.0;
                if searchable {
                    let search_rect = Rect::from_min_size(
                        egui::pos2(popup_rect.left() + 8.0, list_top),
                        Vec2::new(width - 16.0, 30.0),
                    );
                    let search_id = Id::unique(("select-search", id));
                    if self.select_focus {
                        ui.memory_mut(|memory| memory.request_focus(search_id));
                        self.select_focus = false;
                    }
                    let frame = egui::Frame::NONE
                        .fill(theme.background())
                        .stroke(Stroke::new(1.0, theme.tokens.input.to_color32()))
                        .corner_radius(8.0)
                        .inner_margin(egui::Margin::symmetric(8, 5));
                    widgets::put_fitted(
                        ui,
                        search_rect,
                        egui::TextEdit::singleline(&mut self.select_query)
                            .id(search_id)
                            .frame(frame)
                            .desired_width(f32::INFINITY)
                            .font(fonts::regular(12.0))
                            .text_color(theme.fg())
                            .hint_text(
                                egui::RichText::new(search_placeholder).color(theme.muted_fg()),
                            ),
                    );
                    list_top = search_rect.bottom() + 4.0;
                }
                let list_rect = Rect::from_min_size(
                    egui::pos2(popup_rect.left() + 4.0, list_top),
                    Vec2::new(width - 8.0, list_h),
                );
                let content_h = entries.len() as f32 * row_h;
                let max_scroll = (content_h - list_rect.height()).max(0.0);
                if let Some(pointer) = ctx.pointer_hover_pos() {
                    if list_rect.contains(pointer) {
                        let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                        if delta.abs() > 0.0 {
                            self.select_scroll =
                                (self.select_scroll - delta).clamp(0.0, max_scroll);
                        }
                    }
                }
                self.select_scroll = self.select_scroll.clamp(0.0, max_scroll);
                let list_painter = ui.painter().with_clip_rect(list_rect);
                if entries.is_empty() {
                    list_painter.text(
                        list_rect.center(),
                        Align2::CENTER_CENTER,
                        "没有匹配项",
                        fonts::regular(11.5),
                        theme.muted_fg(),
                    );
                }
                for (index, (value, label)) in entries.iter().enumerate() {
                    let row = Rect::from_min_size(
                        egui::pos2(
                            list_rect.left(),
                            list_rect.top() + index as f32 * row_h - self.select_scroll,
                        ),
                        Vec2::new(list_rect.width(), row_h),
                    );
                    if row.bottom() < list_rect.top() || row.top() > list_rect.bottom() {
                        continue;
                    }
                    let row_response = ui.interact(
                        row,
                        Id::unique(("select-option", id, index)),
                        Sense::click(),
                    );
                    if row_response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let is_selected = value == selected;
                    if is_selected {
                        widgets::fill_rounded(&list_painter, row, 8.0, theme.accent());
                    } else if row_response.hovered() {
                        widgets::fill_rounded(
                            &list_painter,
                            row,
                            8.0,
                            theme.accent().gamma_multiply(0.6),
                        );
                    }
                    let text_galley = widgets::single_line(
                        &list_painter,
                        label,
                        if is_selected {
                            fonts::bold(12.0)
                        } else {
                            fonts::regular(12.0)
                        },
                        theme.fg(),
                        row.width() - 34.0,
                    );
                    list_painter.galley(
                        egui::pos2(
                            row.left() + 10.0,
                            row.center().y - text_galley.size().y / 2.0,
                        ),
                        text_galley,
                        theme.fg(),
                    );
                    if is_selected {
                        self.paint_icon(
                            ctx,
                            &list_painter,
                            "Check",
                            Rect::from_center_size(
                                egui::pos2(row.right() - 16.0, row.center().y),
                                Vec2::splat(13.0),
                            ),
                            theme.primary(),
                        );
                    }
                    if row_response.clicked() {
                        picked = Some(value.clone());
                    }
                }
                if max_scroll > 0.0 {
                    let track = Rect::from_min_size(
                        egui::pos2(list_rect.right() - 3.0, list_rect.top()),
                        Vec2::new(3.0, list_rect.height()),
                    );
                    widgets::fill_rounded(
                        &list_painter,
                        track,
                        1.5,
                        theme.muted_fg().gamma_multiply(0.2),
                    );
                    let thumb_h = widgets::scrollbar_thumb_height(
                        track.height(),
                        list_rect.height(),
                        content_h,
                        18.0,
                    );
                    let thumb_y = track.top()
                        + (track.height() - thumb_h)
                            * (self.select_scroll / max_scroll).clamp(0.0, 1.0);
                    widgets::fill_rounded(
                        &list_painter,
                        Rect::from_min_size(
                            egui::pos2(track.left(), thumb_y),
                            Vec2::new(3.0, thumb_h),
                        ),
                        1.5,
                        theme.muted_fg().gamma_multiply(0.65),
                    );
                }
            });
        if let Some(value) = picked {
            self.select_open = None;
            return Some(value);
        }
        None
    }

    pub fn sort_dropdown(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        id: &str,
    ) -> Option<(String, String)> {
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        let open = self.select_open.as_deref() == Some(id);
        if open && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.select_open = None;
            return None;
        }
        let response = ui.interact(rect, Id::unique(("sort-trigger", id)), Sense::click());
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        widgets::fill_rounded(&painter, rect, 10.0, theme.secondary());
        widgets::stroke_rounded(
            &painter,
            rect,
            10.0,
            if open {
                theme.primary()
            } else if response.hovered() {
                theme.control_border()
            } else {
                theme.tokens.input.to_color32()
            },
            1.0,
        );
        self.paint_icon(
            ctx,
            &painter,
            "ArrowUpDown",
            Rect::from_center_size(
                egui::pos2(rect.left() + 18.0, rect.center().y),
                Vec2::splat(14.0),
            ),
            theme.muted_fg(),
        );
        let label = match self.sort_by.as_str() {
            "size" => "大小",
            "name" => "名称",
            "dimensions" => "尺寸",
            _ => "时间",
        };
        let label_galley = widgets::single_line(
            &painter,
            label,
            fonts::regular(12.0),
            theme.fg(),
            rect.width() - 66.0,
        );
        painter.galley(
            egui::pos2(
                rect.left() + 32.0,
                rect.center().y - label_galley.size().y / 2.0,
            ),
            label_galley,
            theme.fg(),
        );
        self.paint_icon(
            ctx,
            &painter,
            if self.sort_order == "asc" {
                "ArrowUp"
            } else {
                "ArrowDown"
            },
            Rect::from_center_size(
                egui::pos2(rect.right() - 16.0, rect.center().y),
                Vec2::splat(12.0),
            ),
            theme.muted_fg(),
        );
        if response.clicked() {
            if open {
                self.select_open = None;
                return None;
            }
            self.select_open = Some(id.to_owned());
            self.select_query.clear();
            self.select_scroll = 0.0;
            self.select_focus = false;
        }
        if !open {
            return None;
        }
        let full = ctx.content_rect();
        let mut backdrop_clicked = false;
        egui::Area::new(Id::unique(("sort-backdrop", id)))
            .order(egui::Order::Middle)
            .fixed_pos(full.min)
            .fade_in(false)
            .show(ctx, |ui| {
                let (_, response) = ui.allocate_exact_size(full.size(), Sense::click());
                if response.clicked() {
                    backdrop_clicked = true;
                }
            });
        if backdrop_clicked {
            self.select_open = None;
            return None;
        }
        let width = 196.0;
        let header_h = 24.0;
        let row_h = 32.0;
        let sep_h = 9.0;
        let popup_h = 8.0 + header_h + row_h * 4.0 + sep_h + header_h + row_h * 2.0 + 8.0;
        let mut popup_pos = egui::pos2(rect.right() - width, rect.bottom() + 6.0);
        if popup_pos.y + popup_h > full.bottom() - 8.0 {
            popup_pos.y = (rect.top() - 6.0 - popup_h).max(full.top() + 8.0);
        }
        popup_pos.x = popup_pos
            .x
            .min(full.right() - 8.0 - width)
            .max(full.left() + 8.0);
        let popup_rect = Rect::from_min_size(popup_pos, Vec2::new(width, popup_h));
        let mut picked: Option<(String, String)> = None;
        egui::Area::new(Id::unique(("sort-popup", id)))
            .order(egui::Order::Foreground)
            .fixed_pos(popup_rect.min)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_min_size(popup_rect.size());
                let popup_painter = ui.painter().with_clip_rect(popup_rect);
                widgets::soft_shadow(&popup_painter, popup_rect, 14.0, 0.45);
                widgets::fill_glass_rounded(&popup_painter, popup_rect, 12.0, theme.popover());
                widgets::stroke_rounded(&popup_painter, popup_rect, 12.0, theme.border(), 1.0);
                let mut y = popup_rect.top() + 8.0;
                popup_painter.text(
                    egui::pos2(popup_rect.left() + 12.0, y + header_h / 2.0),
                    Align2::LEFT_CENTER,
                    "排序方式",
                    fonts::bold(10.5),
                    theme.muted_fg(),
                );
                y += header_h;
                let fields = [
                    ("time", "时间", "Clock"),
                    ("size", "大小", "HardDrive"),
                    ("name", "名称", "FileText"),
                    ("dimensions", "尺寸", "Maximize"),
                ];
                for (value, label, icon) in fields {
                    let row = Rect::from_min_size(
                        egui::pos2(popup_rect.left() + 4.0, y),
                        Vec2::new(width - 8.0, row_h),
                    );
                    let row_response =
                        ui.interact(row, Id::unique(("sort-field", value)), Sense::click());
                    if row_response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        widgets::fill_rounded(&popup_painter, row, 8.0, theme.accent());
                    }
                    self.paint_icon(
                        ctx,
                        &popup_painter,
                        icon,
                        Rect::from_center_size(
                            egui::pos2(row.left() + 18.0, row.center().y),
                            Vec2::splat(14.0),
                        ),
                        theme.muted_fg(),
                    );
                    popup_painter.text(
                        egui::pos2(row.left() + 34.0, row.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        fonts::regular(12.0),
                        theme.fg(),
                    );
                    if self.sort_by == value {
                        self.paint_icon(
                            ctx,
                            &popup_painter,
                            "Check",
                            Rect::from_center_size(
                                egui::pos2(row.right() - 16.0, row.center().y),
                                Vec2::splat(13.0),
                            ),
                            theme.primary(),
                        );
                    }
                    if row_response.clicked() {
                        picked = Some((value.to_owned(), self.sort_order.clone()));
                    }
                    y += row_h;
                }
                y += sep_h / 2.0;
                popup_painter.line_segment(
                    [
                        egui::pos2(popup_rect.left() + 8.0, y),
                        egui::pos2(popup_rect.right() - 8.0, y),
                    ],
                    Stroke::new(1.0, theme.border()),
                );
                y += sep_h / 2.0;
                popup_painter.text(
                    egui::pos2(popup_rect.left() + 12.0, y + header_h / 2.0),
                    Align2::LEFT_CENTER,
                    "排序顺序",
                    fonts::bold(10.5),
                    theme.muted_fg(),
                );
                y += header_h;
                let orders = [("asc", "升序", "ArrowUp"), ("desc", "降序", "ArrowDown")];
                for (value, label, icon) in orders {
                    let row = Rect::from_min_size(
                        egui::pos2(popup_rect.left() + 4.0, y),
                        Vec2::new(width - 8.0, row_h),
                    );
                    let row_response =
                        ui.interact(row, Id::unique(("sort-order", value)), Sense::click());
                    if row_response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        widgets::fill_rounded(&popup_painter, row, 8.0, theme.accent());
                    }
                    self.paint_icon(
                        ctx,
                        &popup_painter,
                        icon,
                        Rect::from_center_size(
                            egui::pos2(row.left() + 18.0, row.center().y),
                            Vec2::splat(14.0),
                        ),
                        theme.muted_fg(),
                    );
                    popup_painter.text(
                        egui::pos2(row.left() + 34.0, row.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        fonts::regular(12.0),
                        theme.fg(),
                    );
                    if self.sort_order == value {
                        self.paint_icon(
                            ctx,
                            &popup_painter,
                            "Check",
                            Rect::from_center_size(
                                egui::pos2(row.right() - 16.0, row.center().y),
                                Vec2::splat(13.0),
                            ),
                            theme.primary(),
                        );
                    }
                    if row_response.clicked() {
                        picked = Some((self.sort_by.clone(), value.to_owned()));
                    }
                    y += row_h;
                }
            });
        if let Some(pair) = picked {
            self.select_open = None;
            return Some(pair);
        }
        None
    }

    pub fn sidebar_width(&self) -> f32 {
        let t = self.sidebar_anim.clamp(0.0, 1.0);
        240.0 + (64.0 - 240.0) * t
    }

    pub fn draw_sidebar(&mut self, ctx: &Context, ui: &mut Ui, rect: Rect, active_label: &str) {
        let theme: Theme = self.theme.clone();
        let painter = ui.painter().with_clip_rect(rect);
        widgets::fill_glass_rounded(&painter, rect, 0.0, theme.sidebar());
        painter.line_segment(
            [rect.right_top(), rect.right_bottom()],
            Stroke::new(1.0, theme.tokens.sidebar_border.to_color32()),
        );
        let collapsed = self.sidebar_collapsed;

        // brand row
        if collapsed {
            let expand_rect = Rect::from_min_size(
                egui::pos2(rect.center().x - 18.0, rect.top() + 18.0),
                Vec2::splat(36.0),
            );
            let response = ui.interact(expand_rect, Id::unique("sidebar-expand"), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                widgets::fill_rounded(&painter, expand_rect, 10.0, theme.accent());
            }
            self.paint_icon(
                ctx,
                &painter,
                "PanelLeftOpen",
                Rect::from_center_size(expand_rect.center(), Vec2::splat(18.0)),
                if response.hovered() {
                    theme.fg()
                } else {
                    theme.muted_fg()
                },
            );
            if response.clicked() {
                self.sidebar_collapsed = false;
                self.utility_menu_open = false;
            }
        } else {
            let logo_rect =
                Rect::from_min_size(rect.min + Vec2::new(16.0, 18.0), Vec2::splat(36.0));
            widgets::fill_rounded(&painter, logo_rect, 12.0, theme.primary());
            self.paint_icon(
                ctx,
                &painter,
                "ImageIcon",
                Rect::from_center_size(logo_rect.center(), Vec2::splat(18.0)),
                theme.primary_fg(),
            );
            painter.text(
                egui::pos2(logo_rect.right() + 10.0, logo_rect.center().y),
                Align2::LEFT_CENTER,
                "灵动图库",
                fonts::bold(14.5),
                theme.fg(),
            );
            let collapse_rect = Rect::from_min_size(
                egui::pos2(rect.right() - 30.0, rect.top() + 22.0),
                Vec2::splat(28.0),
            );
            let response = ui.interact(
                collapse_rect,
                Id::unique("sidebar-collapse"),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                widgets::fill_rounded(&painter, collapse_rect, 8.0, theme.accent());
            }
            self.paint_icon(
                ctx,
                &painter,
                "PanelLeftClose",
                Rect::from_center_size(collapse_rect.center(), Vec2::splat(16.0)),
                if response.hovered() {
                    theme.fg()
                } else {
                    theme.muted_fg()
                },
            );
            if response.clicked() {
                self.sidebar_collapsed = true;
                self.utility_menu_open = false;
            }
        }

        // navigation
        let mut y = rect.min.y + 74.0;
        let item_h = 36.0;
        let mut hovered_root: Option<(String, f32)> = None;
        for (index, item) in SIDEBAR_ITEMS.iter().enumerate() {
            let item_rect = Rect::from_min_size(
                egui::pos2(rect.min.x + 10.0, y),
                Vec2::new(rect.width() - 20.0, item_h),
            );
            let response = ui.interact(
                item_rect,
                Id::unique(("sidebar-nav", index)),
                Sense::click(),
            );
            let is_active = item.label == active_label;
            let hovered = response.hovered();
            if collapsed && hovered && (item.label == "默认目录" || item.label == "收藏夹") {
                hovered_root = Some((item.label.to_owned(), item_rect.top()));
            }
            if response.clicked() {
                self.utility_menu_open = false;
                match item.label {
                    "收藏夹" => {
                        self.active_tag_id.clear();
                        self.model_filter.clear();
                        self.lora_filter.clear();
                        self.date_preset.clear();
                        self.date_start.clear();
                        self.date_end.clear();
                        self.select_favorites_root(ctx);
                    }
                    "默认目录" => {
                        self.active_tag_id.clear();
                        self.model_filter.clear();
                        self.lora_filter.clear();
                        self.date_preset.clear();
                        self.search_query.clear();
                        self.last_search_applied.clear();
                        self.select_default_root(ctx);
                    }
                    _ => {
                        self.gate = item.target;
                        if self.gate == GateScreen::Settings {
                            self.reload_trash();
                            self.health = None;
                        }
                        if self.gate == GateScreen::Statistics {
                            self.stats_dirty = true;
                        }
                        if self.gate == GateScreen::AutoRules {
                            self.auto_rules =
                                comfy_core::auto_rules::load_auto_rules_store(&self.data_dir);
                        }
                        if self.gate == GateScreen::Home {
                            self.home_dirty = true;
                        }
                        if self.gate == GateScreen::Documentation {
                            self.doc_scroll = 0.0;
                        }
                        if self.gate == GateScreen::DateWorkbench {
                            self.date_scroll = 0.0;
                        }
                    }
                }
            }
            if hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if is_active {
                widgets::fill_rounded(&painter, item_rect, 10.0, theme.accent());
            } else if hovered {
                widgets::fill_rounded(
                    &painter,
                    item_rect,
                    10.0,
                    theme.accent().gamma_multiply(0.6),
                );
            }
            let fg = if is_active {
                theme.fg()
            } else {
                theme.muted_fg()
            };
            let icon_center = if collapsed {
                item_rect.center()
            } else {
                egui::pos2(item_rect.left() + 18.0, item_rect.center().y)
            };
            self.paint_icon(
                ctx,
                &painter,
                item.icon,
                Rect::from_center_size(icon_center, Vec2::splat(16.0)),
                fg,
            );
            if !collapsed {
                painter.text(
                    egui::pos2(item_rect.left() + 34.0, item_rect.center().y),
                    Align2::LEFT_CENTER,
                    item.label,
                    if is_active {
                        fonts::bold(13.0)
                    } else {
                        fonts::regular(13.0)
                    },
                    fg,
                );
            }
            y += item_h + 2.0;
        }

        if !collapsed {
            self.sidebar_tags_popover_open = false;
            y = self.draw_sidebar_tree(ctx, ui, &painter, rect, y + 2.0);
        } else {
            let mut enabled_roots: Vec<comfy_core::types::CustomRoot> = self
                .custom_roots
                .iter()
                .filter(|root| root.enabled)
                .cloned()
                .collect();
            enabled_roots.sort_by_key(|root| root.order);
            let mut root_y = y + 4.0;
            let pseudo_roots = [
                (
                    "default",
                    "默认目录",
                    "FolderOpen",
                    self.gate == GateScreen::Gallery
                        && !self.favorites_only
                        && (self.gallery_root_label == "默认目录"
                            || self.gallery_root_label.is_empty()),
                ),
                (
                    "favorites",
                    "收藏夹",
                    "Heart",
                    self.gate == GateScreen::Gallery && self.favorites_only,
                ),
            ];
            for (id, label, icon, active) in pseudo_roots {
                if root_y + 36.0 > rect.bottom() - 150.0 {
                    break;
                }
                let row = Rect::from_min_size(
                    egui::pos2(rect.center().x - 18.0, root_y),
                    Vec2::splat(36.0),
                );
                let response = ui.interact(
                    row,
                    Id::unique(("sidebar-collapsed-root", id)),
                    Sense::click(),
                );
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    hovered_root = Some((label.to_owned(), row.top()));
                }
                if active || response.hovered() {
                    widgets::fill_rounded(&painter, row, 10.0, theme.accent());
                }
                self.paint_icon(
                    ctx,
                    &painter,
                    icon,
                    Rect::from_center_size(row.center(), Vec2::splat(16.0)),
                    if active || response.hovered() {
                        theme.fg()
                    } else {
                        theme.muted_fg()
                    },
                );
                if response.clicked() {
                    self.sidebar_hover_root = None;
                    self.sidebar_hover_pinned = false;
                    if id == "default" {
                        self.select_default_root(ctx);
                    } else {
                        self.select_favorites_root(ctx);
                    }
                }
                root_y += 38.0;
            }
            for root in &enabled_roots {
                if root_y + 36.0 > rect.bottom() - 150.0 {
                    break;
                }
                let row = Rect::from_min_size(
                    egui::pos2(rect.center().x - 18.0, root_y),
                    Vec2::splat(36.0),
                );
                let response = ui.interact(
                    row,
                    Id::unique(("sidebar-collapsed-root", &root.id)),
                    Sense::click(),
                );
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    widgets::fill_rounded(&painter, row, 10.0, theme.accent());
                    hovered_root = Some((root.name.clone(), row.top()));
                }
                let icon = if root.icon.is_empty() {
                    "FolderSymlink"
                } else {
                    root.icon.as_str()
                };
                self.paint_icon(
                    ctx,
                    &painter,
                    icon,
                    Rect::from_center_size(row.center(), Vec2::splat(16.0)),
                    if response.hovered() {
                        theme.fg()
                    } else {
                        theme.muted_fg()
                    },
                );
                if response.clicked() {
                    self.sidebar_hover_root = None;
                    self.sidebar_hover_pinned = false;
                    self.select_custom_root(ctx, root);
                }
                root_y += 38.0;
            }
            if !self.tags.is_empty() && root_y + 36.0 <= rect.bottom() - 150.0 {
                let row = Rect::from_min_size(
                    egui::pos2(rect.center().x - 18.0, root_y + 4.0),
                    Vec2::splat(36.0),
                );
                let response =
                    ui.interact(row, Id::unique("sidebar-collapsed-tags"), Sense::click());
                let active = self.sidebar_tags_popover_open || !self.active_tag_id.is_empty();
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    widgets::fill_rounded(&painter, row, 10.0, theme.accent());
                } else if active {
                    widgets::fill_rounded(&painter, row, 10.0, theme.accent().gamma_multiply(0.7));
                }
                self.paint_icon(
                    ctx,
                    &painter,
                    "Tags",
                    Rect::from_center_size(row.center(), Vec2::splat(16.0)),
                    if active {
                        theme.primary()
                    } else {
                        theme.muted_fg()
                    },
                );
                if response.clicked() {
                    self.sidebar_tags_popover_open = !self.sidebar_tags_popover_open;
                    self.sidebar_tags_popover_scroll = 0.0;
                    self.sidebar_hover_root = None;
                    self.sidebar_hover_pinned = false;
                }
                if self.sidebar_tags_popover_open {
                    self.draw_sidebar_tags_popover(ctx, row);
                }
            } else if self.sidebar_tags_popover_open {
                self.sidebar_tags_popover_open = false;
            }
            if let Some((label, top)) = hovered_root {
                if self.sidebar_hover_root.as_deref() != Some(label.as_str()) {
                    self.sidebar_hover_scroll = 0.0;
                }
                self.sidebar_hover_root = Some(label);
                self.sidebar_hover_y = top;
                self.sidebar_hover_pinned = false;
            } else if self.sidebar_hover_root.is_some() && !self.sidebar_hover_pinned {
                let keep = ctx
                    .pointer_hover_pos()
                    .map(|pointer| {
                        pointer.x >= rect.right()
                            && pointer.x <= rect.right() + 224.0
                            && pointer.y >= self.sidebar_hover_y
                            && pointer.y <= self.sidebar_hover_y + 440.0
                    })
                    .unwrap_or(false);
                if !keep {
                    self.sidebar_hover_root = None;
                }
            }
            if let Some(root) = self.sidebar_hover_root.clone() {
                self.draw_sidebar_hover_drawer(
                    ctx,
                    &root,
                    rect.right() + 4.0,
                    self.sidebar_hover_y,
                );
            }
        }

        // tags section
        if !collapsed {
            y += 10.0;
            painter.line_segment(
                [
                    egui::pos2(rect.left() + 16.0, y),
                    egui::pos2(rect.right() - 16.0, y),
                ],
                Stroke::new(1.0, theme.tokens.sidebar_border.to_color32()),
            );
            y += 10.0;
            let manage_rect = Rect::from_min_size(
                egui::pos2(rect.left() + 12.0, y),
                Vec2::new((rect.width() - 24.0).max(40.0), 28.0),
            );
            let manage_response = ui.interact(
                manage_rect,
                Id::unique("sidebar-tag-manage"),
                Sense::click(),
            );
            if manage_response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                widgets::fill_rounded(&painter, manage_rect, 8.0, theme.accent());
            }
            self.paint_icon(
                ctx,
                &painter,
                "Plus",
                Rect::from_center_size(
                    egui::pos2(manage_rect.left() + 16.0, manage_rect.center().y),
                    Vec2::splat(13.0),
                ),
                if manage_response.hovered() {
                    theme.fg()
                } else {
                    theme.muted_fg()
                },
            );
            painter.text(
                egui::pos2(manage_rect.left() + 32.0, manage_rect.center().y),
                Align2::LEFT_CENTER,
                "管理标签",
                fonts::regular(11.5),
                if manage_response.hovered() {
                    theme.fg()
                } else {
                    theme.muted_fg()
                },
            );
            if manage_response.clicked() {
                self.modal = Some(crate::proto_tags::default_tag_manager_modal());
            }
            y += 34.0;
            type SidebarTagRow = (String, String, Color32, usize);
            let mut grouped: std::collections::BTreeMap<String, Vec<SidebarTagRow>> =
                std::collections::BTreeMap::new();
            for tag in &self.tags {
                let count = self
                    .image_tags
                    .values()
                    .filter(|ids| ids.iter().any(|id| id == &tag.id))
                    .count();
                let category = if tag.category.trim().is_empty() {
                    "未分组".to_owned()
                } else {
                    tag.category.clone()
                };
                grouped.entry(category).or_default().push((
                    tag.id.clone(),
                    tag.name.clone(),
                    parse_tag_color(&tag.color),
                    count,
                ));
            }
            let mut categories: Vec<(String, Vec<SidebarTagRow>)> = grouped.into_iter().collect();
            categories.sort_by(|(left, _), (right, _)| {
                if left == "未分组" {
                    std::cmp::Ordering::Greater
                } else if right == "未分组" {
                    std::cmp::Ordering::Less
                } else {
                    left.cmp(right)
                }
            });
            let tag_limit_y = rect.bottom() - 186.0;
            let clear_tag_active = !self.active_tag_id.is_empty();
            let tag_bottom = if clear_tag_active {
                tag_limit_y - 36.0
            } else {
                tag_limit_y
            };
            if categories.is_empty() {
                painter.text(
                    egui::pos2(rect.left() + 18.0, y + 4.0),
                    Align2::LEFT_CENTER,
                    "暂无标签",
                    fonts::regular(11.5),
                    theme.muted_fg(),
                );
            }
            let tag_area = Rect::from_min_max(
                egui::pos2(rect.left() + 10.0, y),
                egui::pos2(rect.right() - 10.0, tag_bottom.max(y + 1.0)),
            );
            let category_h = 20.0;
            let tag_row_h = 28.0;
            let content_h: f32 = categories
                .iter()
                .map(|(_, rows)| category_h + rows.len() as f32 * tag_row_h)
                .sum();
            let max_scroll = (content_h - tag_area.height()).max(0.0);
            if let Some(pointer) = ctx.pointer_hover_pos() {
                if tag_area.contains(pointer) {
                    let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                    if delta.abs() > 0.0 {
                        self.sidebar_tags_scroll =
                            (self.sidebar_tags_scroll - delta).clamp(0.0, max_scroll);
                    }
                }
            }
            self.sidebar_tags_scroll = self.sidebar_tags_scroll.clamp(0.0, max_scroll);
            let tag_painter = painter.with_clip_rect(tag_area);
            let mut tag_toggled = false;
            let mut cursor_y = tag_area.top() - self.sidebar_tags_scroll;
            for (category, rows) in categories {
                if cursor_y + category_h > tag_area.top() && cursor_y < tag_area.bottom() {
                    let category_label = if category.eq_ignore_ascii_case("default") {
                        "DEFAULT".to_owned()
                    } else {
                        category.clone()
                    };
                    tag_painter.text(
                        egui::pos2(rect.left() + 18.0, cursor_y + category_h / 2.0),
                        Align2::LEFT_CENTER,
                        &category_label,
                        fonts::bold(10.0),
                        theme.muted_fg(),
                    );
                }
                cursor_y += category_h;
                for (tag_id, name, dot, count) in rows {
                    let row = Rect::from_min_size(
                        egui::pos2(rect.min.x + 10.0, cursor_y),
                        Vec2::new(rect.width() - 20.0, tag_row_h),
                    );
                    if row.bottom() > tag_area.top() && row.top() < tag_area.bottom() {
                        let response =
                            ui.interact(row, Id::unique(("sidebar-tag", &tag_id)), Sense::click());
                        if response.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let active = self.active_tag_id == tag_id;
                        if active {
                            widgets::fill_rounded(&tag_painter, row, 8.0, theme.accent());
                        } else if response.hovered() {
                            widgets::fill_rounded(
                                &tag_painter,
                                row,
                                8.0,
                                theme.accent().gamma_multiply(0.55),
                            );
                        }
                        tag_painter.circle_filled(
                            egui::pos2(row.left() + 14.0, row.center().y),
                            4.0,
                            dot,
                        );
                        let name_galley = widgets::single_line(
                            &tag_painter,
                            &name,
                            if active {
                                fonts::bold(12.5)
                            } else {
                                fonts::regular(12.5)
                            },
                            theme.fg(),
                            row.width() - 62.0,
                        );
                        tag_painter.galley(
                            egui::pos2(
                                row.left() + 26.0,
                                row.center().y - name_galley.size().y / 2.0,
                            ),
                            name_galley,
                            theme.fg(),
                        );
                        tag_painter.text(
                            egui::pos2(row.right() - 10.0, row.center().y),
                            Align2::RIGHT_CENTER,
                            count.to_string(),
                            fonts::mono(11.0),
                            theme.muted_fg(),
                        );
                        if response.clicked() {
                            self.active_tag_id = if active { String::new() } else { tag_id };
                            self.page = 1;
                            self.gallery_scroll = 0.0;
                            self.gate = GateScreen::Gallery;
                            tag_toggled = true;
                        }
                    }
                    cursor_y += tag_row_h;
                }
            }
            if max_scroll > 0.0 {
                let track = Rect::from_min_size(
                    egui::pos2(rect.right() - 14.0, tag_area.top()),
                    Vec2::new(3.0, tag_area.height()),
                );
                widgets::fill_rounded(
                    &tag_painter,
                    track,
                    1.5,
                    theme.muted_fg().gamma_multiply(0.25),
                );
                let thumb_h = widgets::scrollbar_thumb_height(
                    track.height(),
                    tag_area.height(),
                    content_h,
                    18.0,
                );
                let thumb_y = track.top()
                    + (track.height() - thumb_h)
                        * (self.sidebar_tags_scroll / max_scroll).clamp(0.0, 1.0);
                widgets::fill_rounded(
                    &tag_painter,
                    Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(3.0, thumb_h)),
                    1.5,
                    theme.muted_fg().gamma_multiply(0.7),
                );
            }
            if tag_toggled {
                self.refresh_page(ctx);
            }
            if clear_tag_active {
                let clear_rect = Rect::from_min_size(
                    egui::pos2(rect.left() + 10.0, tag_limit_y - 30.0),
                    Vec2::new(rect.width() - 20.0, 28.0),
                );
                let clear_response = ui.interact(
                    clear_rect,
                    Id::unique("sidebar-clear-tag-filter"),
                    Sense::click(),
                );
                if clear_response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                widgets::fill_rounded(
                    &painter,
                    clear_rect,
                    8.0,
                    if clear_response.hovered() {
                        theme.accent()
                    } else {
                        theme.secondary()
                    },
                );
                widgets::stroke_rounded(
                    &painter,
                    clear_rect,
                    8.0,
                    theme.tokens.input.to_color32(),
                    1.0,
                );
                self.paint_icon(
                    ctx,
                    &painter,
                    "X",
                    Rect::from_center_size(
                        egui::pos2(clear_rect.left() + 16.0, clear_rect.center().y),
                        Vec2::splat(13.0),
                    ),
                    theme.muted_fg(),
                );
                painter.text(
                    egui::pos2(clear_rect.left() + 30.0, clear_rect.center().y),
                    Align2::LEFT_CENTER,
                    "清除标签筛选",
                    fonts::regular(11.5),
                    theme.fg(),
                );
                if clear_response.clicked() {
                    self.active_tag_id.clear();
                    self.page = 1;
                    self.gallery_scroll = 0.0;
                    if self.gate == GateScreen::Gallery {
                        self.refresh_page(ctx);
                    }
                }
            }
        }

        // footer
        if !collapsed {
            let memory_text = format!(
                "RSS {:.1} MB · 纹理 {:.1} MB · {} 字体",
                self.rss_bytes as f64 / 1_048_576.0,
                self.texture_bytes() as f64 / 1_048_576.0,
                self.fonts_loaded.len()
            );
            painter.text(
                egui::pos2(rect.center().x, rect.bottom() - 162.0),
                Align2::CENTER_CENTER,
                memory_text,
                fonts::regular(10.5),
                theme.muted_fg(),
            );
        }
        let profile_rect = Rect::from_min_size(
            egui::pos2(rect.left() + 10.0, rect.bottom() - 142.0),
            Vec2::new(rect.width() - 20.0, 34.0),
        );
        let profile_response =
            ui.interact(profile_rect, Id::unique("sidebar-profile"), Sense::click());
        if profile_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        widgets::fill_rounded(
            &painter,
            profile_rect,
            10.0,
            if profile_response.hovered() {
                theme.accent()
            } else {
                theme.background()
            },
        );
        widgets::stroke_rounded(
            &painter,
            profile_rect,
            10.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        if collapsed {
            self.paint_icon(
                ctx,
                &painter,
                "UserRound",
                Rect::from_center_size(profile_rect.center(), Vec2::splat(16.0)),
                theme.muted_fg(),
            );
        } else {
            self.paint_icon(
                ctx,
                &painter,
                "UserRound",
                Rect::from_center_size(
                    egui::pos2(profile_rect.left() + 18.0, profile_rect.center().y),
                    Vec2::splat(15.0),
                ),
                theme.muted_fg(),
            );
            painter.text(
                egui::pos2(profile_rect.left() + 34.0, profile_rect.center().y),
                Align2::LEFT_CENTER,
                "个人中心",
                fonts::bold(12.5),
                theme.fg(),
            );
        }
        if profile_response.clicked() {
            self.utility_menu_open = false;
            self.gate = GateScreen::Profile;
            self.profile_scroll = 0.0;
        }
        let utility_rect = Rect::from_min_size(
            egui::pos2(rect.left() + 10.0, rect.bottom() - 100.0),
            Vec2::new(rect.width() - 20.0, 34.0),
        );
        let utility_response = ui.interact(
            utility_rect,
            Id::unique("sidebar-utility-menu"),
            Sense::click(),
        );
        if utility_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        widgets::fill_rounded(
            &painter,
            utility_rect,
            10.0,
            if utility_response.hovered() || self.utility_menu_open {
                theme.accent()
            } else {
                theme.background()
            },
        );
        widgets::stroke_rounded(
            &painter,
            utility_rect,
            10.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        if collapsed {
            self.paint_icon(
                ctx,
                &painter,
                "Settings2",
                Rect::from_center_size(utility_rect.center(), Vec2::splat(16.0)),
                theme.muted_fg(),
            );
        } else {
            self.paint_icon(
                ctx,
                &painter,
                "Settings2",
                Rect::from_center_size(
                    egui::pos2(utility_rect.left() + 18.0, utility_rect.center().y),
                    Vec2::splat(15.0),
                ),
                theme.muted_fg(),
            );
            painter.text(
                egui::pos2(utility_rect.left() + 34.0, utility_rect.center().y),
                Align2::LEFT_CENTER,
                "工具菜单",
                fonts::bold(12.5),
                theme.fg(),
            );
            self.paint_icon(
                ctx,
                &painter,
                "ChevronRight",
                Rect::from_center_size(
                    egui::pos2(utility_rect.right() - 16.0, utility_rect.center().y),
                    Vec2::splat(14.0),
                ),
                theme.muted_fg(),
            );
        }
        if utility_response.clicked() {
            self.utility_menu_open = !self.utility_menu_open;
        }
        let batch_rect = Rect::from_min_size(
            egui::pos2(rect.left() + 10.0, rect.bottom() - 58.0),
            Vec2::new(rect.width() - 20.0, 34.0),
        );
        let batch_response =
            ui.interact(batch_rect, Id::unique("sidebar-batch-mode"), Sense::click());
        if batch_response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let batch_active = self.selection_mode;
        let batch_fill = if batch_active {
            theme.primary()
        } else if batch_response.hovered() {
            theme.accent()
        } else {
            theme.secondary()
        };
        let batch_fg = if batch_active {
            theme.primary_fg()
        } else {
            theme.fg()
        };
        widgets::fill_rounded(&painter, batch_rect, 10.0, batch_fill);
        widgets::stroke_rounded(
            &painter,
            batch_rect,
            10.0,
            if batch_active {
                theme.primary()
            } else {
                theme.tokens.input.to_color32()
            },
            1.0,
        );
        if collapsed {
            self.paint_icon(
                ctx,
                &painter,
                "CheckSquare",
                Rect::from_center_size(batch_rect.center(), Vec2::splat(16.0)),
                batch_fg,
            );
        } else {
            self.paint_icon(
                ctx,
                &painter,
                "CheckSquare",
                Rect::from_center_size(
                    egui::pos2(batch_rect.left() + 18.0, batch_rect.center().y),
                    Vec2::splat(15.0),
                ),
                batch_fg,
            );
            painter.text(
                egui::pos2(batch_rect.left() + 34.0, batch_rect.center().y),
                Align2::LEFT_CENTER,
                if batch_active {
                    "退出批量模式"
                } else {
                    "批量模式"
                },
                fonts::bold(12.5),
                batch_fg,
            );
        }
        if batch_response.clicked() {
            self.utility_menu_open = false;
            self.toggle_selection_mode();
        }
        if self.utility_menu_open {
            self.draw_utility_menu(ctx, ui, rect, utility_rect);
        }
    }
}
