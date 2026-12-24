use std::collections::HashMap;
use std::path::PathBuf;

use egui::{Color32, ColorImage};

use comfy_core::gallery::GalleryImage;
use comfy_core::types::ImageMetadata;

pub const DEMO_PREFIX: &str = "demo/";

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
const DAYS: [&str; 12] = [
    "23", "23", "22", "22", "21", "21", "20", "20", "19", "19", "18", "18",
];

pub fn accent_for(seed: u32) -> Color32 {
    let hue = ((seed as f32 * 67.0) % 360.0) / 360.0;
    egui::ecolor::Hsva::new(hue, 0.72, 0.92, 1.0).into()
}

pub fn seed_from_key(key: &str) -> u32 {
    let mut hash: u32 = 2_166_136_261;
    for byte in key.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// Procedurally generated abstract "AI output" preview so the demo mode does not depend on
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

            let band = (1.0 - (v - horizon).abs() * 9.0).max(0.0);
            color = lerp(color, warm, band * 0.28);

            for (bx, by, radius, blob_color) in &blobs {
                let dx = (u - bx) * aspect;
                let dy = v - by;
                let distance = (dx * dx + dy * dy).sqrt();
                let falloff = (1.0 - distance / radius).clamp(0.0, 1.0).powf(2.1);
                color = lerp(color, *blob_color, falloff * 0.72);
            }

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

pub struct DemoData {
    pub items: Vec<GalleryImage>,
    pub thumbs: Vec<(String, ColorImage)>,
    pub details: HashMap<String, ImageMetadata>,
}

/// Builds 12 demo entries that use the exact same view-model as real scanned images.
pub fn build_demo() -> DemoData {
    let mut items = Vec::with_capacity(FILES.len());
    let mut thumbs = Vec::with_capacity(FILES.len());
    let mut details = HashMap::new();
    for (index, file_name) in FILES.iter().enumerate() {
        let seed = index as u32 + 1;
        let rel_path = format!("{DEMO_PREFIX}{file_name}");
        let model = MODELS[index % MODELS.len()].to_owned();
        let lora = LORAS[(index * 5 + 1) % LORAS.len()].to_owned();
        let sampler = SAMPLERS[index % SAMPLERS.len()].to_owned();
        let scheduler = SCHEDULERS[index % SCHEDULERS.len()].to_owned();
        let positive = PROMPTS[index % PROMPTS.len()].to_owned();
        let negative = NEGATIVES[index % NEGATIVES.len()].to_owned();
        let seed_text = format!("{}", 100_000_000 + index * 137_911 % 899_999_999);
        let steps = ["28", "30", "24", "32"][index % 4].to_owned();
        let cfg = ["5.5", "7.0", "4.5", "6.0"][index % 4].to_owned();
        let size = 2_410_000 + index as i64 * 73_219;
        let mod_time = format!("2026-12-{}T12:{:02}:00Z", DAYS[index], 41 + index % 20);

        let metadata = ImageMetadata {
            rel_path: rel_path.clone(),
            format: "png".to_owned(),
            width: 960,
            height: 1280,
            has_metadata: true,
            positive: positive.clone(),
            negative: negative.clone(),
            model: model.clone(),
            sampler: sampler.clone(),
            scheduler: scheduler.clone(),
            seed: seed_text.clone(),
            steps: steps.clone(),
            cfg: cfg.clone(),
            loras: vec![lora.clone()],
            node_count: 0,
            workflow: String::new(),
            prompt: String::new(),
            extra_fields: Default::default(),
            prompt_debug: None,
        };
        let item = GalleryImage {
            name: (*file_name).to_owned(),
            rel_path: rel_path.clone(),
            abs_path: PathBuf::new(),
            mod_time,
            size,
            width: 960,
            height: 1280,
            prompt: positive,
            negative,
            model,
            sampler,
            loras: vec![lora],
            search_text: format!("{file_name} {seed_text}"),
            has_metadata: true,
            has_workflow: false,
            metadata_scanned: true,
            ..GalleryImage::default()
        };
        items.push(item);
        details.insert(rel_path.clone(), metadata);
        thumbs.push((rel_path, make_image(300, 400, seed)));
    }
    DemoData {
        items,
        thumbs,
        details,
    }
}
