use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};

pub const SAMPLE_COUNT: usize = 12;

pub struct Sample {
    pub file_name: &'static str,
    pub rel_path: &'static str,
    pub model: &'static str,
    pub lora: &'static str,
    pub sampler: &'static str,
    pub scheduler: &'static str,
    pub seed: String,
    pub steps: &'static str,
    pub cfg: &'static str,
    pub prompt: &'static str,
    pub negative: &'static str,
    pub accent: Color32,
    pub thumb: TextureHandle,
}

const MODELS: [&str; 6] = [
    "illustriousXL_v30",
    "NoobAI-XL-v1.0",
    "Pony Diffusion V6 XL",
    "animagineXL_v3.1",
    "flux1-dev",
    "SDXL Base 1.0",
];

const LORAS: [&str; 6] = [
    "detail_tweaker_xl",
    "flat_color_anime",
    "cinematic_lighting",
    "watercolor_style",
    "film_grain_v2",
    "soft_pastel",
];

const SAMPLERS: [&str; 4] = ["euler_ancestral", "dpmpp_2m", "dpmpp_sde", "uni_pc"];
const SCHEDULERS: [&str; 3] = ["normal", "karras", "exponential"];
const PROMPTS: [&str; 4] = [
    "masterpiece, best quality, 1girl, silver hair, blue eyes, night sky, city lights, cinematic lighting, detailed background",
    "best quality, scenic, mountain lake, sunrise, mist, soft light, ultra detailed, wide angle",
    "masterpiece, 1boy, dark coat, neon city, rain, reflections, cyberpunk, dynamic pose",
    "best quality, still life, flowers in vase, window light, warm tones, painterly, gentle shadows",
];
const NEGATIVES: [&str; 2] = [
    "lowres, bad anatomy, bad hands, missing fingers, extra digit, worst quality, blurry",
    "lowres, watermark, text, signature, bad proportions, deformed, ugly",
];
const FILES: [&str; 12] = [
    "ComfyUI_00042_2026-12-23.png",
    "ComfyUI_00041_2026-12-23.png",
    "ComfyUI_00040_2026-12-22.png",
    "ComfyUI_00039_2026-12-22.png",
    "ComfyUI_00038_2026-12-21.png",
    "ComfyUI_00037_2026-12-21.png",
    "ComfyUI_00036_2026-12-20.png",
    "ComfyUI_00035_2026-12-20.png",
    "ComfyUI_00034_2026-12-19.png",
    "ComfyUI_00033_2026-12-19.png",
    "ComfyUI_00032_2026-12-18.png",
    "ComfyUI_00031_2026-12-18.png",
];

pub fn accent_for(seed: u32) -> Color32 {
    let hue = ((seed as f32 * 67.0) % 360.0) / 360.0;
    egui::ecolor::Hsva::new(hue, 0.72, 0.92, 1.0).into()
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// Procedurally generated abstract "AI output" preview so the prototype does not depend on
/// the user's real output directory.
pub fn make_image(width: usize, height: usize, seed: u32) -> ColorImage {
    let hue = ((seed as f32 * 67.0) % 360.0) / 360.0;
    let bg_top = Color32::from(egui::ecolor::Hsva::new(hue, 0.62, 0.22, 1.0));
    let bg_bottom = Color32::from(egui::ecolor::Hsva::new((hue + 0.08) % 1.0, 0.58, 0.50, 1.0));
    let warm = Color32::from(egui::ecolor::Hsva::new((hue + 0.45) % 1.0, 0.42, 0.98, 1.0));
    let cool = Color32::from(egui::ecolor::Hsva::new((hue + 0.72) % 1.0, 0.55, 0.85, 1.0));

    let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(17);
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / 16_777_216.0
    };

    let blobs: Vec<(f32, f32, f32, Color32)> = (0..5)
        .map(|index| {
            let bx = 0.15 + next() * 0.7;
            let by = 0.18 + next() * 0.64;
            let radius = 0.18 + next() * 0.28;
            let color = if index % 2 == 0 { warm } else { cool };
            (bx, by, radius, color)
        })
        .collect();

    let aspect = width as f32 / height as f32;
    let horizon = 0.62 + next() * 0.12;
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height {
        let v = y as f32 / height as f32;
        for x in 0..width {
            let u = x as f32 / width as f32;
            let mut color = lerp(bg_top, bg_bottom, v);

            // soft horizontal band like a horizon glow
            let band = (1.0 - (v - horizon).abs() * 9.0).max(0.0);
            color = lerp(color, warm, band * 0.28);

            for (bx, by, radius, blob_color) in &blobs {
                let dx = (u - bx) * aspect;
                let dy = v - by;
                let distance = (dx * dx + dy * dy).sqrt();
                let falloff = (1.0 - distance / radius).clamp(0.0, 1.0).powf(2.1);
                color = lerp(color, *blob_color, falloff * 0.72);
            }

            // vignette
            let cx = (u - 0.5) * 1.35;
            let cy = (v - 0.5) * 1.35;
            let vignette = (1.0 - (cx * cx + cy * cy) * 0.55).clamp(0.35, 1.0);
            color = Color32::from_rgb(
                (color.r() as f32 * vignette) as u8,
                (color.g() as f32 * vignette) as u8,
                (color.b() as f32 * vignette) as u8,
            );
            pixels.push(color);
        }
    }
    ColorImage::new([width, height], pixels)
}

pub fn build_samples(ctx: &Context) -> Vec<Sample> {
    (0..SAMPLE_COUNT)
        .map(|index| {
            let seed = index as u32 + 1;
            let thumb_image = make_image(300, 400, seed);
            let thumb = ctx.load_texture(
                format!("sample-thumb-{seed}"),
                thumb_image,
                TextureOptions::LINEAR,
            );
            Sample {
                file_name: FILES[index],
                rel_path: FILES[index],
                model: MODELS[index % MODELS.len()],
                lora: LORAS[(index * 5 + 1) % LORAS.len()],
                sampler: SAMPLERS[index % SAMPLERS.len()],
                scheduler: SCHEDULERS[index % SCHEDULERS.len()],
                seed: format!("{}", 100_000_000 + index * 137_911 % 899_999_999),
                steps: ["28", "30", "24", "32"][index % 4],
                cfg: ["5.5", "7.0", "4.5", "6.0"][index % 4],
                prompt: PROMPTS[index % PROMPTS.len()],
                negative: NEGATIVES[index % NEGATIVES.len()],
                accent: accent_for(seed),
                thumb,
            }
        })
        .collect()
}
