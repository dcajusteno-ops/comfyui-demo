use egui::Color32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn to_color32(self) -> Color32 {
        Color32::from_rgba_unmultiplied(self.r, self.g, self.b, self.a)
    }

    /// Same RGB, alpha scaled by `factor` (0..=1), then combined with the token's own alpha.
    pub fn with_alpha_factor(self, factor: f32) -> Color32 {
        let alpha = (self.a as f32 / 255.0) * factor.clamp(0.0, 1.0);
        Color32::from_rgba_unmultiplied(self.r, self.g, self.b, (alpha * 255.0).round() as u8)
    }

    pub fn opaque(self) -> Color32 {
        Color32::from_rgb(self.r, self.g, self.b)
    }
}

impl From<Rgba> for Color32 {
    fn from(value: Rgba) -> Self {
        value.to_color32()
    }
}

fn clamp01(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Converts an OKLCH color (the format used by `style.css`) to 8-bit sRGB + alpha.
/// Mirrors `oklchToRgba` in `scripts/gen-tokens.mjs`.
pub fn oklch_to_rgba(l: f32, c: f32, h_deg: f32, alpha: f32) -> Rgba {
    let hr = h_deg.to_radians();
    let a = c * hr.cos();
    let b = c * hr.sin();

    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let r = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3;
    let g = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_4 * s3;
    let bl = -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;

    let to_byte =
        |linear: f32| -> u8 { (clamp01(linear_to_srgb(clamp01(linear))) * 255.0).round() as u8 };

    Rgba::new(
        to_byte(r),
        to_byte(g),
        to_byte(bl),
        (clamp01(alpha) * 255.0).round() as u8,
    )
}

/// Parse `oklch(L C H)` or `oklch(L C H / A)` / `oklch(L C H / 30%)`.
pub fn parse_oklch(raw: &str) -> Option<Rgba> {
    let inner = raw.trim().strip_prefix("oklch(")?.strip_suffix(')')?;
    let (main, alpha_part) = match inner.split_once('/') {
        Some((main, alpha)) => (main, Some(alpha.trim())),
        None => (inner, None),
    };
    let parts: Vec<f32> = main
        .split_whitespace()
        .map(|part| part.parse::<f32>())
        .collect::<Result<_, _>>()
        .ok()?;
    if parts.len() < 3 {
        return None;
    }
    let alpha = match alpha_part {
        Some(text) if text.ends_with('%') => {
            text.trim_end_matches('%').parse::<f32>().ok()? / 100.0
        }
        Some(text) => text.parse::<f32>().ok()?,
        None => 1.0,
    };
    Some(oklch_to_rgba(parts[0], parts[1], parts[2], alpha))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_and_black_match_srgb_extremes() {
        assert_eq!(
            oklch_to_rgba(1.0, 0.0, 0.0, 1.0),
            Rgba::new(255, 255, 255, 255)
        );
        assert_eq!(oklch_to_rgba(0.0, 0.0, 0.0, 1.0), Rgba::new(0, 0, 0, 255));
    }

    #[test]
    fn neutral_gray_matches_token_values() {
        // oklch(0.145 0 0) from style.css -> near-black foreground
        assert_eq!(
            oklch_to_rgba(0.145, 0.0, 0.0, 1.0),
            Rgba::new(10, 10, 10, 255)
        );
        // oklch(0.52 0 0) -> muted-foreground
        assert_eq!(
            oklch_to_rgba(0.52, 0.0, 0.0, 1.0),
            Rgba::new(105, 105, 105, 255)
        );
    }

    #[test]
    fn alpha_percentage_is_parsed() {
        let rgba = parse_oklch("oklch(1 0 0 / 25%)").unwrap();
        assert_eq!((rgba.r, rgba.g, rgba.b), (255, 255, 255));
        assert_eq!(rgba.a, 64);
    }

    #[test]
    fn token_module_uses_the_same_math() {
        assert_eq!(
            super::super::tokens::LIGHT.foreground,
            Rgba::new(10, 10, 10, 255)
        );
        assert_eq!(
            super::super::tokens::DARK.muted_foreground,
            Rgba::new(161, 161, 161, 255)
        );
    }
}
