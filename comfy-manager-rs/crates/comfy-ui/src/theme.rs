use egui::{Color32, Context, CornerRadius, Stroke, Visuals};

use crate::color::Rgba;
use crate::fonts;
use crate::tokens::{self, Tokens};

/// Light surfaces over a dark wallpaper turn mid-gray, so light mode keeps a readable
/// opacity floor for panels and the page background while a wallpaper is active.
const LIGHT_WALLPAPER_SURFACE_FLOOR: f32 = 0.82;
const LIGHT_WALLPAPER_PAGE_FLOOR: f32 = 0.72;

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

    pub fn set_mode(&mut self, mode: ThemeMode) {
        let has_wallpaper = self.has_wallpaper;
        let surface_alpha = self.surface_alpha;
        let page_alpha = self.page_alpha;
        *self = match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        };
        self.has_wallpaper = has_wallpaper;
        self.surface_alpha = surface_alpha;
        self.page_alpha = page_alpha;
    }

    pub fn toggle(&mut self) {
        self.set_mode(match self.mode {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        });
    }

    /// Applies the wallpaper transparency formula from `wallpaper.js`:
    /// `--wp-surface-pct = surfaceAlpha`, `--wp-page-pct = clamp(surfaceAlpha * 0.45, 0.08, 0.45)`.
    pub fn set_wallpaper(&mut self, active: bool, surface_alpha: f32) {
        self.has_wallpaper = active;
        if active {
            let surface = surface_alpha.clamp(0.3, 1.0);
            self.surface_alpha = surface;
            self.page_alpha = (surface * 0.45).clamp(0.08, 0.45);
        } else {
            self.surface_alpha = 1.0;
            self.page_alpha = 1.0;
        }
    }

    pub fn is_dark(&self) -> bool {
        self.mode == ThemeMode::Dark
    }

    pub fn background(&self) -> Color32 {
        if self.has_wallpaper && !self.is_dark() {
            return self
                .tokens
                .background_base
                .with_alpha_factor(self.page_alpha.max(LIGHT_WALLPAPER_PAGE_FLOOR));
        }
        self.surface(self.tokens.background_base, self.page_alpha)
    }

    pub fn card(&self) -> Color32 {
        self.surface(self.tokens.card_base, self.surface_alpha)
    }

    pub fn popover(&self) -> Color32 {
        self.surface(self.tokens.popover_base, self.surface_alpha)
    }

    /// Floating bars that sit over gallery cards (pagination, batch actions) use `popover()` glass
    /// when the frosted backdrop is active; without it they fall back to this more opaque fill so
    /// the cards behind don't make them unreadable.
    pub fn popover_surface(&self) -> Color32 {
        if self.has_wallpaper {
            self.tokens
                .popover_base
                .with_alpha_factor(self.surface_alpha.max(0.80))
        } else {
            self.popover()
        }
    }

    pub fn sidebar(&self) -> Color32 {
        self.surface(self.tokens.sidebar_base, self.surface_alpha)
    }

    /// Applies the wallpaper transparency formula from `wallpaper.js`:
    /// default = opaque base, wallpaper on = base alpha * pct.
    /// Light mode clamps to a readable opacity floor so dark text keeps contrast.
    fn surface(&self, base: Rgba, pct: f32) -> Color32 {
        if self.has_wallpaper {
            let pct = if self.is_dark() {
                pct
            } else {
                pct.max(LIGHT_WALLPAPER_SURFACE_FLOOR)
            };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallpaper_alpha_formula_matches_wallpaper_js() {
        let mut theme = Theme::dark();
        theme.set_wallpaper(true, 0.72);
        assert!(theme.has_wallpaper);
        assert!((theme.surface_alpha - 0.72).abs() < 1e-6);
        assert!((theme.page_alpha - 0.324).abs() < 1e-6);

        theme.set_wallpaper(true, 0.3);
        assert!((theme.page_alpha - 0.135).abs() < 1e-6);

        theme.set_wallpaper(true, 1.0);
        assert!((theme.page_alpha - 0.45).abs() < 1e-6);

        theme.set_wallpaper(false, 0.72);
        assert!(!theme.has_wallpaper);
        assert_eq!(theme.surface_alpha, 1.0);
        assert_eq!(theme.page_alpha, 1.0);
    }

    #[test]
    fn light_wallpaper_keeps_readable_surface_floor() {
        let mut theme = Theme::light();
        theme.set_wallpaper(true, 0.38);
        assert_eq!(theme.card().a(), 209);
        assert_eq!(theme.sidebar().a(), 209);
        assert_eq!(theme.popover().a(), 209);
        assert_eq!(theme.popover_surface().a(), 204);
        assert_eq!(theme.background().a(), 184);

        let mut dark = Theme::dark();
        dark.set_wallpaper(true, 0.38);
        assert_eq!(dark.card().a(), 97);
        assert_eq!(dark.popover_surface().a(), 204);
        assert_eq!(dark.background().a(), 44);

        theme.set_wallpaper(false, 0.38);
        assert_eq!(theme.card().a(), 255);
        assert_eq!(theme.popover_surface().a(), 255);
        assert_eq!(theme.background().a(), 255);
    }

    #[test]
    fn toggling_theme_preserves_wallpaper_state() {
        let mut theme = Theme::dark();
        theme.set_wallpaper(true, 0.6);
        theme.toggle();
        assert!(!theme.is_dark());
        assert!(theme.has_wallpaper);
        assert!((theme.surface_alpha - 0.6).abs() < 1e-6);
        assert!((theme.page_alpha - 0.27).abs() < 1e-6);
        theme.set_mode(ThemeMode::Dark);
        assert!(theme.is_dark());
        assert!(theme.has_wallpaper);
    }
}
