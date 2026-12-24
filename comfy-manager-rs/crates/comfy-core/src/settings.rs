use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::appearance::{normalize_user_profile, normalize_wallpaper_config};
use crate::store::{read_json, write_json_atomic};
use crate::types::{Settings, DEFAULT_TRASH_RETENTION_DAYS};

pub fn settings_file(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.json")
}

pub fn load_settings(data_dir: &Path) -> Settings {
    let mut settings: Settings = read_json(&settings_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default();
    if settings.trash_retention_days <= 0 {
        settings.trash_retention_days = DEFAULT_TRASH_RETENTION_DAYS;
    }
    settings.wallpaper = normalize_wallpaper_config(settings.wallpaper);
    settings.user_profile = normalize_user_profile(settings.user_profile);
    settings
}

pub fn save_settings(data_dir: &Path, settings: &Settings) -> Result<()> {
    write_json_atomic(&settings_file(data_dir), settings)
}

/// Loads settings, applies `mutate`, then persists atomically (mirrors Go read-modify-write APIs).
pub fn update_settings(data_dir: &Path, mutate: impl FnOnce(&mut Settings)) -> Result<Settings> {
    let mut settings = load_settings(data_dir);
    mutate(&mut settings);
    if settings.trash_retention_days <= 0 {
        settings.trash_retention_days = DEFAULT_TRASH_RETENTION_DAYS;
    }
    save_settings(data_dir, &settings)?;
    Ok(settings)
}

/// Mirrors Go `GalleryPerformanceSettings` (stored as top-level `gallery*` keys in settings.json).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GalleryPerformanceSettings {
    pub mode: String,
    pub initial_batch_size: i64,
    pub page_size: i64,
    pub thumb_preferred: bool,
    pub background_variant_warmup: bool,
    pub metadata_lazy: bool,
}

impl Default for GalleryPerformanceSettings {
    fn default() -> Self {
        Self {
            mode: "auto".to_owned(),
            initial_batch_size: 60,
            page_size: 50,
            thumb_preferred: true,
            background_variant_warmup: true,
            metadata_lazy: true,
        }
    }
}

impl GalleryPerformanceSettings {
    pub fn normalized(mut self) -> Self {
        let defaults = Self::default();
        let mode = self.mode.trim().to_lowercase();
        self.mode = match mode.as_str() {
            "auto" | "standard" | "performance" => mode,
            _ => defaults.mode,
        };
        if self.initial_batch_size <= 0 {
            self.initial_batch_size = defaults.initial_batch_size;
        }
        self.initial_batch_size = self.initial_batch_size.min(500);
        if self.page_size <= 0 {
            self.page_size = defaults.page_size;
        }
        self.page_size = self.page_size.min(500);
        self
    }
}

impl Settings {
    fn extra_str(&self, key: &str) -> Option<&str> {
        self.extra.get(key).and_then(Value::as_str)
    }

    fn extra_i64(&self, key: &str) -> Option<i64> {
        self.extra.get(key).and_then(Value::as_i64)
    }

    fn extra_bool(&self, key: &str) -> Option<bool> {
        self.extra.get(key).and_then(Value::as_bool)
    }

    pub fn gallery_performance(&self) -> GalleryPerformanceSettings {
        let defaults = GalleryPerformanceSettings::default();
        GalleryPerformanceSettings {
            mode: self
                .extra_str("galleryPerformanceMode")
                .unwrap_or(&defaults.mode)
                .to_owned(),
            initial_batch_size: self
                .extra_i64("galleryInitialBatchSize")
                .unwrap_or(defaults.initial_batch_size),
            page_size: self
                .extra_i64("galleryPageSize")
                .unwrap_or(defaults.page_size),
            thumb_preferred: self
                .extra_bool("galleryThumbPreferred")
                .unwrap_or(defaults.thumb_preferred),
            background_variant_warmup: self
                .extra_bool("galleryBackgroundVariantWarmup")
                .unwrap_or(defaults.background_variant_warmup),
            metadata_lazy: self
                .extra_bool("galleryMetadataLazy")
                .unwrap_or(defaults.metadata_lazy),
        }
        .normalized()
    }

    pub fn apply_gallery_performance(&mut self, performance: &GalleryPerformanceSettings) {
        let performance = performance.clone().normalized();
        self.extra.insert(
            "galleryPerformanceMode".to_owned(),
            Value::String(performance.mode),
        );
        self.extra.insert(
            "galleryInitialBatchSize".to_owned(),
            Value::from(performance.initial_batch_size),
        );
        self.extra.insert(
            "galleryPageSize".to_owned(),
            Value::from(performance.page_size),
        );
        self.extra.insert(
            "galleryThumbPreferred".to_owned(),
            Value::Bool(performance.thumb_preferred),
        );
        self.extra.insert(
            "galleryBackgroundVariantWarmup".to_owned(),
            Value::Bool(performance.background_variant_warmup),
        );
        self.extra.insert(
            "galleryMetadataLazy".to_owned(),
            Value::Bool(performance.metadata_lazy),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn performance_settings_round_trip_through_extra_fields() {
        let mut settings = Settings::default();
        let defaults = settings.gallery_performance();
        assert_eq!(defaults.page_size, 50);
        assert_eq!(defaults.mode, "auto");
        assert!(defaults.metadata_lazy);

        let custom = GalleryPerformanceSettings {
            mode: "performance".into(),
            initial_batch_size: 120,
            page_size: 24,
            thumb_preferred: false,
            background_variant_warmup: false,
            metadata_lazy: false,
        };
        settings.apply_gallery_performance(&custom);
        let read_back = settings.gallery_performance();
        assert_eq!(read_back, custom);

        let json = serde_json::to_value(&settings).unwrap();
        assert_eq!(json["galleryPageSize"], 24);
        assert_eq!(json["galleryPerformanceMode"], "performance");
        let parsed: Settings = serde_json::from_value(json).unwrap();
        assert_eq!(parsed.gallery_performance().page_size, 24);
    }
}
