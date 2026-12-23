use std::sync::Arc;

use egui::{Context, FontData, FontDefinitions, FontFamily, FontId};
use memmap2::Mmap;

pub const BOLD_FAMILY: &str = "comfy-bold";

/// System fonts preferred on Windows. Microsoft YaHei is loaded from the OS at runtime
/// (it cannot be redistributed); egui's bundled fonts stay as fallback.
const SYSTEM_FONTS: &[(&str, &str, u32)] = &[
    ("comfy-yahei", r"C:\Windows\Fonts\msyh.ttc", 0),
    ("comfy-yahei-bold", r"C:\Windows\Fonts\msyhbd.ttc", 0),
    ("comfy-segoe", r"C:\Windows\Fonts\segoeui.ttf", 0),
    ("comfy-consolas", r"C:\Windows\Fonts\consola.ttf", 0),
];

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD_FAMILY.into()))
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Registers the system fonts and returns the names that were actually loaded.
pub fn install(ctx: &Context) -> Vec<String> {
    let mut fonts = FontDefinitions::default();
    let mut loaded = Vec::new();

    for (name, path, index) in SYSTEM_FONTS {
        // Memory-map system fonts instead of copying them into the heap: only the pages
        // actually touched by glyph rasterization become resident.
        match std::fs::File::open(path)
            .ok()
            .and_then(|file| unsafe { Mmap::map(&file) }.ok())
        {
            Some(mmap) => {
                let blob: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(mmap);
                fonts.font_data.insert(
                    (*name).to_owned(),
                    Arc::new(FontData::from_blob(blob, *index)),
                );
                loaded.push((*name).to_owned());
            }
            None => {
                tracing_missing(path);
            }
        }
    }

    let defaults_for = |fonts: &FontDefinitions, family: FontFamily| -> Vec<String> {
        fonts.families.get(&family).cloned().unwrap_or_default()
    };

    let proportional_defaults = defaults_for(&fonts, FontFamily::Proportional);
    let monospace_defaults = defaults_for(&fonts, FontFamily::Monospace);

    let build_family = |preferred: &[&str], fallback: &[String]| -> Vec<String> {
        let mut family: Vec<String> = Vec::new();
        for name in preferred {
            if fonts.font_data.contains_key(*name) && !family.iter().any(|item| item == name) {
                family.push((*name).to_owned());
            }
        }
        for name in fallback {
            if !family.contains(name) {
                family.push(name.clone());
            }
        }
        family
    };

    let proportional = build_family(&["comfy-yahei", "comfy-segoe"], &proportional_defaults);
    let monospace = build_family(&["comfy-consolas", "comfy-yahei"], &monospace_defaults);
    let bold_family = build_family(
        &["comfy-yahei-bold", "comfy-yahei", "comfy-segoe"],
        &proportional_defaults,
    );

    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    fonts.families.insert(FontFamily::Monospace, monospace);
    fonts
        .families
        .insert(FontFamily::Name(BOLD_FAMILY.into()), bold_family);

    ctx.set_fonts(fonts);
    loaded
}

fn tracing_missing(path: &str) {
    // Keep the prototype quiet; Phase 1 wires `tracing`.
    let _ = path;
}
