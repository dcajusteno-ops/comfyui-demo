use egui::{Align2, Color32, Context, Id, Painter, Rect, Sense, Stroke, Ui, Vec2};

use comfy_ui::fonts;
use comfy_ui::theme::Theme;
use comfy_ui::widgets;

use crate::{GateScreen, PrototypeApp};

struct SidebarItem {
    icon: &'static str,
    label: &'static str,
    target: GateScreen,
}

const SIDEBAR_ITEMS: &[SidebarItem] = &[
    SidebarItem {
        icon: "LayoutDashboard",
        label: "工作台总览",
        target: GateScreen::Gallery,
    },
    SidebarItem {
        icon: "FolderOpen",
        label: "默认目录",
        target: GateScreen::Gallery,
    },
    SidebarItem {
        icon: "Calendar",
        label: "日期产出",
        target: GateScreen::Gallery,
    },
    SidebarItem {
        icon: "Heart",
        label: "收藏夹",
        target: GateScreen::Gallery,
    },
    SidebarItem {
        icon: "LayoutGrid",
        label: "数据视界",
        target: GateScreen::Gallery,
    },
    SidebarItem {
        icon: "MessageCircle",
        label: "提示词助手",
        target: GateScreen::Prompt,
    },
    SidebarItem {
        icon: "Workflow",
        label: "自动规则",
        target: GateScreen::Gallery,
    },
    SidebarItem {
        icon: "Book",
        label: "内置文档",
        target: GateScreen::Gallery,
    },
    SidebarItem {
        icon: "Cog",
        label: "个人中心",
        target: GateScreen::Gallery,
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

    /// Text dropdown pill ("全部模型 ⌄"). Returns true when clicked.
    pub fn select_pill(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        id: impl std::hash::Hash + std::fmt::Debug,
    ) -> bool {
        let response = ui.interact(rect, Id::unique(("select-pill", id)), Sense::click());
        let hovered = response.hovered();
        if hovered {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let theme = self.theme.clone();
        let painter = ui.painter().clone();
        widgets::fill_rounded(&painter, rect, 12.0, theme.secondary());
        widgets::stroke_rounded(
            &painter,
            rect,
            12.0,
            if hovered {
                theme.control_border()
            } else {
                theme.tokens.input.to_color32()
            },
            1.0,
        );
        let galley = widgets::single_line(
            &painter,
            label,
            fonts::regular(12.5),
            theme.fg(),
            rect.width() - 40.0,
        );
        painter.galley(
            egui::pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0),
            galley,
            theme.fg(),
        );
        self.paint_icon(
            ctx,
            &painter,
            "ChevronDown",
            Rect::from_center_size(
                egui::pos2(rect.right() - 16.0, rect.center().y),
                Vec2::splat(14.0),
            ),
            theme.muted_fg(),
        );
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

    pub fn draw_sidebar(&mut self, ctx: &Context, ui: &mut Ui, rect: Rect, active_label: &str) {
        let theme: Theme = self.theme.clone();
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, theme.sidebar());
        painter.line_segment(
            [rect.right_top(), rect.right_bottom()],
            Stroke::new(1.0, theme.tokens.sidebar_border.to_color32()),
        );

        // brand row
        let logo_rect = Rect::from_min_size(rect.min + Vec2::new(16.0, 18.0), Vec2::splat(36.0));
        widgets::fill_rounded(&painter, logo_rect, 12.0, theme.primary());
        self.paint_icon(
            ctx,
            &painter,
            "Sparkles",
            Rect::from_center_size(logo_rect.center(), Vec2::splat(18.0)),
            theme.primary_fg(),
        );
        painter.text(
            logo_rect.right_top() + Vec2::new(10.0, 0.0),
            Align2::LEFT_TOP,
            "Comfy Manager",
            fonts::bold(14.5),
            theme.fg(),
        );
        painter.text(
            logo_rect.right_top() + Vec2::new(10.0, 21.0),
            Align2::LEFT_TOP,
            "v3.3.1 · Rust 原型",
            fonts::regular(11.0),
            theme.muted_fg(),
        );

        // navigation
        let mut y = rect.min.y + 74.0;
        let item_h = 36.0;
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
            if response.clicked() {
                self.gate = item.target;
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
            self.paint_icon(
                ctx,
                &painter,
                item.icon,
                Rect::from_center_size(
                    egui::pos2(item_rect.left() + 18.0, item_rect.center().y),
                    Vec2::splat(16.0),
                ),
                fg,
            );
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
            y += item_h + 2.0;
        }

        // tags section
        y += 14.0;
        painter.line_segment(
            [
                egui::pos2(rect.left() + 16.0, y),
                egui::pos2(rect.right() - 16.0, y),
            ],
            Stroke::new(1.0, theme.tokens.sidebar_border.to_color32()),
        );
        y += 14.0;
        painter.text(
            egui::pos2(rect.left() + 18.0, y),
            Align2::LEFT_CENTER,
            "标签",
            fonts::bold(11.0),
            theme.muted_fg(),
        );
        y += 20.0;
        let tags: [(&str, Color32, &str); 4] = [
            ("精选", Color32::from_rgb(245, 158, 11), "24"),
            ("场景", Color32::from_rgb(59, 130, 246), "18"),
            ("人物", Color32::from_rgb(236, 72, 153), "31"),
            ("未分类", Color32::from_rgb(113, 113, 122), "6"),
        ];
        for (name, dot, count) in tags {
            let row = Rect::from_min_size(
                egui::pos2(rect.min.x + 10.0, y),
                Vec2::new(rect.width() - 20.0, 30.0),
            );
            painter.circle_filled(egui::pos2(row.left() + 14.0, row.center().y), 4.0, dot);
            painter.text(
                egui::pos2(row.left() + 26.0, row.center().y),
                Align2::LEFT_CENTER,
                name,
                fonts::regular(12.5),
                theme.fg(),
            );
            painter.text(
                egui::pos2(row.right() - 10.0, row.center().y),
                Align2::RIGHT_CENTER,
                count,
                fonts::mono(11.0),
                theme.muted_fg(),
            );
            y += 30.0;
        }

        // footer
        painter.text(
            egui::pos2(rect.center().x, rect.bottom() - 18.0),
            Align2::CENTER_CENTER,
            "内存目标：空载 ≤ 60 MB",
            fonts::regular(10.5),
            theme.muted_fg(),
        );
    }
}
