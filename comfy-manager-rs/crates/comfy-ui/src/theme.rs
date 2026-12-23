use egui::{Color32, Context, CornerRadius, Stroke, Visuals};

use crate::color::Rgba;
use crate::fonts;
use crate::tokens::{self, Tokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub mode: ThemeMode,
    pub tokens: Tokens,
    pub has_wallpaper: bool,
    /// `--wp-surface-pct` (0.3..=1.0), panels opacity when wallpaper is enabled.
    pub surface_alpha: f32,
    /// `--wp-page-pct`, page background opacity when wallpaper is enabled.
    pub page_alpha: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    pub fn light() -> Self {
        Self {
            mode: ThemeMode::Light,
            tokens: tokens::LIGHT,
            has_wallpaper: false,
            surface_alpha: 1.0,
            page_alpha: 1.0,
        }
    }

    pub fn dark() -> Self {
        Self {
            mode: ThemeMode::Dark,
            tokens: tokens::DARK,
            has_wallpaper: false,
            surface_alpha: 1.0,
            page_alpha: 1.0,
        }
    }

    pub fn toggle(&mut self) {
        *self = match self.mode {
            ThemeMode::Light => Self::dark(),
            ThemeMode::Dark => Self::light(),
        };
    }

    pub fn is_dark(&self) -> bool {
        self.mode == ThemeMode::Dark
    }

    pub fn background(&self) -> Color32 {
        self.surface(self.tokens.background_base, self.page_alpha)
    }

    pub fn card(&self) -> Color32 {
        self.surface(self.tokens.card_base, self.surface_alpha)
    }

    pub fn popover(&self) -> Color32 {
        self.surface(self.tokens.popover_base, self.surface_alpha)
    }

    pub fn sidebar(&self) -> Color32 {
        self.surface(self.tokens.sidebar_base, self.surface_alpha)
    }

    /// Applies the wallpaper transparency formula from `wallpaper.js`:
    /// default = opaque base, wallpaper on = base alpha * pct.
    fn surface(&self, base: Rgba, pct: f32) -> Color32 {
        if self.has_wallpaper {
            base.with_alpha_factor(pct.clamp(0.0, 1.0))
        } else {
            base.to_color32()
        }
    }

    pub fn fg(&self) -> Color32 {
        self.tokens.foreground.to_color32()
    }

    pub fn muted_fg(&self) -> Color32 {
        self.tokens.muted_foreground.to_color32()
    }

    pub fn border(&self) -> Color32 {
        self.tokens.border.to_color32()
    }

    pub fn control_border(&self) -> Color32 {
        self.tokens.control_border.to_color32()
    }

    pub fn primary(&self) -> Color32 {
        self.tokens.primary.to_color32()
    }

    pub fn primary_fg(&self) -> Color32 {
        self.tokens.primary_foreground.to_color32()
    }

    pub fn muted(&self) -> Color32 {
        self.tokens.muted.to_color32()
    }

    pub fn secondary(&self) -> Color32 {
        self.tokens.secondary.to_color32()
    }

    pub fn accent(&self) -> Color32 {
        self.tokens.accent.to_color32()
    }

    pub fn destructive(&self) -> Color32 {
        self.tokens.destructive.to_color32()
    }

    /// Applies colors, spacing and typography to an egui context.
    pub fn apply(&self, ctx: &Context) {
        let mut visuals = if self.is_dark() {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        let fg = self.fg();
        let muted_fg = self.muted_fg();
        let border = self.border();
        let control_border = self.control_border();
        let primary = self.primary();
        let primary_fg = self.primary_fg();
        let radius_xl = CornerRadius::same(tokens::RADIUS_XL as u8);
        let radius_md = CornerRadius::same(tokens::RADIUS_MD as u8);

        visuals.panel_fill = self.background();
        visuals.window_fill = self.popover();
        visuals.window_stroke = Stroke::new(1.0, border);
        visuals.window_corner_radius = CornerRadius::same(tokens::RADIUS_XL as u8);
        visuals.menu_corner_radius = radius_md;
        visuals.extreme_bg_color = if self.is_dark() {
            Color32::from_rgb(10, 10, 10)
        } else {
            Color32::from_rgb(255, 255, 255)
        };
        visuals.faint_bg_color = self.muted();
        visuals.override_text_color = Some(fg);
        visuals.weak_text_color = Some(muted_fg);
        visuals.hyperlink_color = primary;
        visuals.selection.bg_fill = primary;
        visuals.selection.stroke = Stroke::new(1.0, primary_fg);

        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = self.card();
        widgets.noninteractive.weak_bg_fill = self.card();
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, border);
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, fg);
        widgets.noninteractive.corner_radius = radius_xl;

        widgets.inactive.bg_fill = self.secondary();
        widgets.inactive.weak_bg_fill = self.secondary();
        widgets.inactive.bg_stroke = Stroke::new(1.0, control_border);
        widgets.inactive.fg_stroke = Stroke::new(1.0, fg);
        widgets.inactive.corner_radius = radius_md;

        widgets.hovered.bg_fill = self.accent();
        widgets.hovered.weak_bg_fill = self.accent();
        widgets.hovered.bg_stroke = Stroke::new(1.0, control_border);
        widgets.hovered.fg_stroke = Stroke::new(1.0, fg);
        widgets.hovered.corner_radius = radius_md;

        widgets.active.bg_fill = self.accent();
        widgets.active.weak_bg_fill = self.accent();
        widgets.active.bg_stroke = Stroke::new(1.0, primary);
        widgets.active.fg_stroke = Stroke::new(1.0, fg);
        widgets.active.corner_radius = radius_md;

        widgets.open.bg_fill = self.accent();
        widgets.open.weak_bg_fill = self.accent();
        widgets.open.bg_stroke = Stroke::new(1.0, border);
        widgets.open.fg_stroke = Stroke::new(1.0, fg);
        widgets.open.corner_radius = radius_md;

        let theme_preference = if self.is_dark() {
            egui::ThemePreference::Dark
        } else {
            egui::ThemePreference::Light
        };
        ctx.set_theme(theme_preference);
        ctx.set_visuals(visuals);

        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(12.0, 6.0);
            style.spacing.interact_size = egui::vec2(36.0, 36.0);
            style.spacing.window_margin = egui::Margin::same(16);
            style
                .text_styles
                .insert(egui::TextStyle::Body, fonts::regular(13.0));
            style
                .text_styles
                .insert(egui::TextStyle::Button, fonts::regular(13.0));
            style
                .text_styles
                .insert(egui::TextStyle::Small, fonts::regular(11.0));
            style
                .text_styles
                .insert(egui::TextStyle::Heading, fonts::bold(18.0));
            style
                .text_styles
                .insert(egui::TextStyle::Monospace, fonts::mono(12.0));
        });
    }
}
