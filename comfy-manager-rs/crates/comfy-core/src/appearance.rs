use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::paths::{is_sub_path, normalize_rel_path};
use crate::settings::{load_settings, save_settings};

pub const WALLPAPER_ASSET_PREFIX: &str = "__wallpaper__/";
pub const PROFILE_ASSET_PREFIX: &str = "__profile__/";
pub const WALLPAPER_FILE_STEM: &str = "wallpaper";
pub const PROFILE_FILE_STEM: &str = "profile-image";
pub const DEFAULT_WALLPAPER_FIT: &str = "cover";
pub const DEFAULT_WALLPAPER_DIM: f64 = 0.35;
pub const DEFAULT_WALLPAPER_SURFACE_ALPHA: f64 = 0.72;
pub const MIN_WALLPAPER_SURFACE_ALPHA: f64 = 0.3;
pub const MAX_WALLPAPER_SURFACE_ALPHA: f64 = 1.0;
pub const MIN_WALLPAPER_DIM: f64 = 0.0;
pub const MAX_WALLPAPER_DIM: f64 = 1.0;
pub const MAX_WALLPAPER_IMAGE_BYTES: u64 = 32 * 1024 * 1024;

pub const DEFAULT_PROFILE_DISPLAY_NAME: &str = "灵动图库用户";
pub const DEFAULT_PROFILE_HEADLINE: &str = "把作品整理成稳定、清爽的图库";
pub const DEFAULT_PROFILE_BIO: &str =
    "这里保存你的出图节奏、偏好设置和常用入口，让工作流保持顺手。";
pub const DEFAULT_PROFILE_DAILY_GOAL: i64 = 12;
pub const DEFAULT_PROFILE_START_PAGE: &str = "dashboard";
pub const PROFILE_START_PAGES: &[&str] = &[
    "dashboard",
    "statistics",
    "profile",
    "favorites",
    "documentation",
    "output",
];

fn is_zero_f64(value: &f64) -> bool {
    *value == 0.0
}

fn is_zero_i64(value: &i64) -> bool {
    *value == 0
}

/// Mirrors Go `WallpaperConfig` (camelCase, omitempty on all but `enabled`).
/// Defaults to zero values so missing JSON fields behave like Go's zero values before
/// `normalize_wallpaper_config` fills in the real defaults.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WallpaperConfig {
    pub enabled: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub image_path: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fit: String,
    #[serde(skip_serializing_if = "is_zero_f64")]
    pub dim: f64,
    #[serde(skip_serializing_if = "is_zero_f64")]
    pub surface_alpha: f64,
    #[serde(skip_serializing_if = "is_false")]
    pub blur: bool,
    #[serde(skip_serializing_if = "is_zero_i64")]
    pub version: i64,
}

fn is_false(value: &bool) -> bool {
    !*value
}

pub fn default_wallpaper_config() -> WallpaperConfig {
    WallpaperConfig {
        enabled: false,
        image_path: String::new(),
        fit: DEFAULT_WALLPAPER_FIT.to_owned(),
        dim: DEFAULT_WALLPAPER_DIM,
        surface_alpha: DEFAULT_WALLPAPER_SURFACE_ALPHA,
        blur: false,
        version: 0,
    }
}

fn is_wallpaper_config_empty(config: &WallpaperConfig) -> bool {
    config.image_path.is_empty()
        && config.fit.is_empty()
        && config.dim == 0.0
        && config.surface_alpha == 0.0
        && !config.blur
        && !config.enabled
}

fn clamp_f64(value: f64, min: f64, max: f64) -> f64 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

pub fn normalize_wallpaper_config(config: WallpaperConfig) -> WallpaperConfig {
    let defaults = default_wallpaper_config();
    if is_wallpaper_config_empty(&config) {
        return defaults;
    }

    let mut config = config;
    config.image_path = normalize_rel_path(config.image_path.trim());
    let fit = config.fit.trim().to_ascii_lowercase();
    config.fit = match fit.as_str() {
        "cover" | "contain" | "auto" => fit,
        _ => defaults.fit,
    };
    config.dim = clamp_f64(config.dim, MIN_WALLPAPER_DIM, MAX_WALLPAPER_DIM);
    config.surface_alpha = clamp_f64(
        config.surface_alpha,
        MIN_WALLPAPER_SURFACE_ALPHA,
        MAX_WALLPAPER_SURFACE_ALPHA,
    );
    if config.image_path.is_empty() {
        config.enabled = false;
    }
    config
}

/// Mirrors Go `UserProfile` (camelCase, omitempty on every field).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct UserProfile {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub display_name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub headline: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub bio: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub location: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub website: String,
    #[serde(skip_serializing_if = "is_zero_i64")]
    pub daily_goal: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub preferred_start_page: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub image_path: String,
}

pub fn default_user_profile() -> UserProfile {
    UserProfile {
        display_name: DEFAULT_PROFILE_DISPLAY_NAME.to_owned(),
        headline: DEFAULT_PROFILE_HEADLINE.to_owned(),
        bio: DEFAULT_PROFILE_BIO.to_owned(),
        location: String::new(),
        website: String::new(),
        daily_goal: DEFAULT_PROFILE_DAILY_GOAL,
        preferred_start_page: DEFAULT_PROFILE_START_PAGE.to_owned(),
        image_path: String::new(),
    }
}

pub fn normalize_user_profile(profile: UserProfile) -> UserProfile {
    let defaults = default_user_profile();
    let mut profile = profile;
    profile.display_name = profile.display_name.trim().to_owned();
    if profile.display_name.is_empty() {
        profile.display_name = defaults.display_name;
    }
    profile.headline = profile.headline.trim().to_owned();
    if profile.headline.is_empty() {
        profile.headline = defaults.headline;
    }
    profile.bio = profile.bio.trim().to_owned();
    if profile.bio.is_empty() {
        profile.bio = defaults.bio;
    }
    profile.location = profile.location.trim().to_owned();
    profile.website = profile.website.trim().to_owned();
    profile.image_path = normalize_rel_path(profile.image_path.trim());
    if profile.daily_goal <= 0 {
        profile.daily_goal = defaults.daily_goal;
    }
    if profile.daily_goal > 999 {
        profile.daily_goal = 999;
    }
    if !PROFILE_START_PAGES.contains(&profile.preferred_start_page.as_str()) {
        profile.preferred_start_page = defaults.preferred_start_page;
    }
    profile
}

pub fn is_supported_profile_image_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        ".png" | ".jpg" | ".jpeg" | ".webp" | ".gif"
    )
}

pub fn wallpaper_image_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("wallpaper")
}

pub fn profile_image_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("profile")
}

pub fn resolve_wallpaper_asset_path(data_dir: &Path, rel_path: &str) -> Result<PathBuf> {
    let cleaned = normalize_rel_path(rel_path.trim().trim_start_matches(WALLPAPER_ASSET_PREFIX));
    if cleaned.is_empty() {
        bail!("wallpaper asset path is empty");
    }
    let base = wallpaper_image_dir(data_dir);
    let abs_path = base.join(cleaned.replace('/', std::path::MAIN_SEPARATOR_STR));
    if !is_sub_path(&base, &abs_path) {
        bail!("wallpaper asset path is invalid");
    }
    Ok(abs_path)
}

pub fn resolve_profile_asset_path(data_dir: &Path, rel_path: &str) -> Result<PathBuf> {
    let cleaned = normalize_rel_path(rel_path.trim().trim_start_matches(PROFILE_ASSET_PREFIX));
    if cleaned.is_empty() {
        bail!("profile asset path is empty");
    }
    let base = profile_image_dir(data_dir);
    let abs_path = base.join(cleaned.replace('/', std::path::MAIN_SEPARATOR_STR));
    if !is_sub_path(&base, &abs_path) {
        bail!("profile asset path is invalid");
    }
    Ok(abs_path)
}

fn remove_files_with_prefix(dir: &Path, stem: &str) -> Result<()> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error).with_context(|| format!("read {}", dir.display())),
    };
    let prefix = format!("{stem}.");
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(&prefix) {
            let path = entry.path();
            if let Err(error) = fs::remove_file(&path) {
                if error.kind() != std::io::ErrorKind::NotFound {
                    return Err(error).with_context(|| format!("remove {}", path.display()));
                }
            }
        }
    }
    Ok(())
}

fn copy_file(source: &Path, target: &Path) -> Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    fs::copy(source, target)
        .with_context(|| format!("copy {} -> {}", source.display(), target.display()))?;
    Ok(())
}

pub fn wallpaper_for_client(data_dir: &Path, mut config: WallpaperConfig) -> WallpaperConfig {
    config.version = 0;
    if config.image_path.is_empty() {
        return config;
    }
    let Ok(abs_path) = resolve_wallpaper_asset_path(data_dir, &config.image_path) else {
        return config;
    };
    let Ok(metadata) = fs::metadata(&abs_path) else {
        config.image_path.clear();
        config.enabled = false;
        return config;
    };
    config.version = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos() as i64)
        .unwrap_or(0);
    config
}

pub fn load_wallpaper(data_dir: &Path) -> WallpaperConfig {
    let settings = load_settings(data_dir);
    let config = normalize_wallpaper_config(settings.wallpaper);
    wallpaper_for_client(data_dir, config)
}

pub fn save_wallpaper(data_dir: &Path, config: WallpaperConfig) -> Result<WallpaperConfig> {
    let mut settings = load_settings(data_dir);
    let mut next = config;
    next.version = 0;
    next.image_path = settings.wallpaper.image_path.clone();
    settings.wallpaper = normalize_wallpaper_config(next);
    save_settings(data_dir, &settings)?;
    Ok(wallpaper_for_client(data_dir, settings.wallpaper))
}

pub fn select_wallpaper_image(data_dir: &Path, source_path: &Path) -> Result<WallpaperConfig> {
    let mut settings = load_settings(data_dir);
    let ext = source_path
        .extension()
        .map(|value| format!(".{}", value.to_string_lossy().to_ascii_lowercase()))
        .unwrap_or_default();
    if !is_supported_profile_image_ext(&ext) {
        bail!("unsupported image format");
    }
    let metadata =
        fs::metadata(source_path).with_context(|| format!("stat {}", source_path.display()))?;
    if metadata.len() > MAX_WALLPAPER_IMAGE_BYTES {
        bail!(
            "壁纸图片过大（上限 {} MB）",
            MAX_WALLPAPER_IMAGE_BYTES / 1024 / 1024
        );
    }
    let dir = wallpaper_image_dir(data_dir);
    fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    remove_files_with_prefix(&dir, WALLPAPER_FILE_STEM)?;
    let target_name = format!("{WALLPAPER_FILE_STEM}{ext}");
    let target_path = dir.join(&target_name);
    copy_file(source_path, &target_path)?;

    settings.wallpaper.image_path =
        normalize_rel_path(&format!("{WALLPAPER_ASSET_PREFIX}{target_name}"));
    settings.wallpaper.enabled = true;
    settings.wallpaper.version = 0;
    settings.wallpaper = normalize_wallpaper_config(settings.wallpaper);
    save_settings(data_dir, &settings)?;
    Ok(wallpaper_for_client(data_dir, settings.wallpaper))
}

pub fn clear_wallpaper_image(data_dir: &Path) -> Result<WallpaperConfig> {
    let mut settings = load_settings(data_dir);
    let dir = wallpaper_image_dir(data_dir);
    remove_files_with_prefix(&dir, WALLPAPER_FILE_STEM)?;
    settings.wallpaper.image_path.clear();
    settings.wallpaper.enabled = false;
    settings.wallpaper.version = 0;
    settings.wallpaper = normalize_wallpaper_config(settings.wallpaper);
    save_settings(data_dir, &settings)?;
    Ok(wallpaper_for_client(data_dir, settings.wallpaper))
}

pub fn load_user_profile(data_dir: &Path) -> UserProfile {
    let settings = load_settings(data_dir);
    normalize_user_profile(settings.user_profile)
}

pub fn save_user_profile(data_dir: &Path, profile: UserProfile) -> Result<UserProfile> {
    let mut settings = load_settings(data_dir);
    settings.user_profile = normalize_user_profile(profile);
    save_settings(data_dir, &settings)?;
    Ok(settings.user_profile)
}

pub fn select_user_profile_image(data_dir: &Path, source_path: &Path) -> Result<UserProfile> {
    let mut settings = load_settings(data_dir);
    let ext = source_path
        .extension()
        .map(|value| format!(".{}", value.to_string_lossy().to_ascii_lowercase()))
        .unwrap_or_default();
    if !is_supported_profile_image_ext(&ext) {
        bail!("unsupported image format");
    }
    let dir = profile_image_dir(data_dir);
    fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    remove_files_with_prefix(&dir, PROFILE_FILE_STEM)?;
    let target_name = format!("{PROFILE_FILE_STEM}{ext}");
    let target_path = dir.join(&target_name);
    copy_file(source_path, &target_path)?;

    settings.user_profile.image_path =
        normalize_rel_path(&format!("{PROFILE_ASSET_PREFIX}{target_name}"));
    settings.user_profile = normalize_user_profile(settings.user_profile);
    save_settings(data_dir, &settings)?;
    Ok(settings.user_profile)
}

pub fn clear_user_profile_image(data_dir: &Path) -> Result<UserProfile> {
    let mut settings = load_settings(data_dir);
    let dir = profile_image_dir(data_dir);
    remove_files_with_prefix(&dir, PROFILE_FILE_STEM)?;
    settings.user_profile.image_path.clear();
    settings.user_profile = normalize_user_profile(settings.user_profile);
    save_settings(data_dir, &settings)?;
    Ok(settings.user_profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        let dir = std::env::temp_dir().join(format!(
            "comfy-appearance-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_png(path: &Path, width: u32, height: u32) {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([30, 120, 220, 255]));
        image.save(path).unwrap();
    }

    #[test]
    fn wallpaper_defaults_and_normalization_match_go() {
        let defaults = default_wallpaper_config();
        assert_eq!(defaults.fit, "cover");
        assert_eq!(defaults.dim, 0.35);
        assert_eq!(defaults.surface_alpha, 0.72);
        assert!(!defaults.enabled);
        assert_eq!(
            normalize_wallpaper_config(WallpaperConfig::default()),
            defaults
        );

        let normalized = normalize_wallpaper_config(WallpaperConfig {
            enabled: true,
            image_path: "  __wallpaper__/wallpaper.png ".to_owned(),
            fit: "CONTAIN".to_owned(),
            dim: 2.0,
            surface_alpha: 0.1,
            blur: true,
            version: 99,
        });
        assert!(normalized.enabled);
        assert_eq!(normalized.image_path, "__wallpaper__/wallpaper.png");
        assert_eq!(normalized.fit, "contain");
        assert_eq!(normalized.dim, 1.0);
        assert_eq!(normalized.surface_alpha, 0.3);
        assert!(normalized.blur);

        let no_image = normalize_wallpaper_config(WallpaperConfig {
            enabled: true,
            fit: "auto".to_owned(),
            dim: 0.0,
            surface_alpha: 0.72,
            ..Default::default()
        });
        assert!(!no_image.enabled);
        assert_eq!(no_image.fit, "auto");
        assert_eq!(no_image.dim, 0.0);
    }

    #[test]
    fn profile_defaults_and_normalization_match_go() {
        let defaults = default_user_profile();
        assert_eq!(defaults.display_name, "灵动图库用户");
        assert_eq!(defaults.daily_goal, 12);
        assert_eq!(defaults.preferred_start_page, "dashboard");
        assert_eq!(normalize_user_profile(UserProfile::default()), defaults);

        let normalized = normalize_user_profile(UserProfile {
            display_name: "  ".to_owned(),
            headline: " 标题 ".to_owned(),
            bio: "".to_owned(),
            location: " 上海 ".to_owned(),
            website: " https://example.com ".to_owned(),
            daily_goal: 5000,
            preferred_start_page: "date-workbench".to_owned(),
            image_path: " __profile__/profile-image.png ".to_owned(),
        });
        assert_eq!(normalized.display_name, defaults.display_name);
        assert_eq!(normalized.headline, "标题");
        assert_eq!(normalized.bio, defaults.bio);
        assert_eq!(normalized.location, "上海");
        assert_eq!(normalized.website, "https://example.com");
        assert_eq!(normalized.daily_goal, 999);
        assert_eq!(normalized.preferred_start_page, "dashboard");
        assert_eq!(normalized.image_path, "__profile__/profile-image.png");
    }

    #[test]
    fn wallpaper_select_save_clear_round_trip() {
        let base = temp_dir("wallpaper");
        let data_dir = base.join("data");
        fs::create_dir_all(&data_dir).unwrap();
        let source = base.join("source.PNG");
        write_png(&source, 32, 20);

        let selected = select_wallpaper_image(&data_dir, &source).unwrap();
        assert!(selected.enabled);
        assert_eq!(selected.image_path, "__wallpaper__/wallpaper.png");
        assert!(selected.version > 0);
        assert!(data_dir.join("wallpaper/wallpaper.png").exists());

        let saved = save_wallpaper(
            &data_dir,
            WallpaperConfig {
                enabled: false,
                fit: "contain".to_owned(),
                dim: 0.5,
                surface_alpha: 0.8,
                blur: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!saved.enabled);
        assert_eq!(saved.image_path, "__wallpaper__/wallpaper.png");
        assert_eq!(saved.fit, "contain");
        assert_eq!(saved.dim, 0.5);
        assert_eq!(saved.surface_alpha, 0.8);
        assert!(saved.blur);
        assert!(saved.version > 0);

        let loaded = load_wallpaper(&data_dir);
        assert_eq!(loaded, saved);

        let cleared = clear_wallpaper_image(&data_dir).unwrap();
        assert!(!cleared.enabled);
        assert!(cleared.image_path.is_empty());
        assert_eq!(cleared.version, 0);
        assert!(!data_dir.join("wallpaper/wallpaper.png").exists());
        assert_eq!(cleared.fit, "contain");
        assert_eq!(cleared.dim, 0.5);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn wallpaper_rejects_bad_ext_and_missing_file_clears_client_config() {
        let base = temp_dir("wallpaper-errors");
        let data_dir = base.join("data");
        fs::create_dir_all(&data_dir).unwrap();
        let source = base.join("source.txt");
        fs::write(&source, "not an image").unwrap();
        let error = select_wallpaper_image(&data_dir, &source).unwrap_err();
        assert!(error.to_string().contains("unsupported image format"));

        let settings = crate::types::Settings {
            wallpaper: WallpaperConfig {
                enabled: true,
                image_path: "__wallpaper__/missing.png".to_owned(),
                fit: "cover".to_owned(),
                dim: 0.35,
                surface_alpha: 0.72,
                blur: false,
                version: 0,
            },
            ..Default::default()
        };
        save_settings(&data_dir, &settings).unwrap();
        let config = load_wallpaper(&data_dir);
        assert!(!config.enabled);
        assert!(config.image_path.is_empty());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn profile_save_and_image_round_trip() {
        let base = temp_dir("profile");
        let data_dir = base.join("data");
        fs::create_dir_all(&data_dir).unwrap();
        let source = base.join("avatar.jpg");
        let image = image::RgbImage::from_pixel(16, 16, image::Rgb([200, 80, 40]));
        image.save(&source).unwrap();

        let saved = save_user_profile(
            &data_dir,
            UserProfile {
                display_name: "秋玖".to_owned(),
                headline: "测试简介".to_owned(),
                bio: "测试说明".to_owned(),
                location: "上海".to_owned(),
                website: "https://example.com".to_owned(),
                daily_goal: 20,
                preferred_start_page: "statistics".to_owned(),
                image_path: String::new(),
            },
        )
        .unwrap();
        assert_eq!(saved.display_name, "秋玖");
        assert_eq!(load_user_profile(&data_dir), saved);

        let with_image = select_user_profile_image(&data_dir, &source).unwrap();
        assert_eq!(with_image.image_path, "__profile__/profile-image.jpg");
        assert!(data_dir.join("profile/profile-image.jpg").exists());
        assert_eq!(with_image.display_name, "秋玖");

        let cleared = clear_user_profile_image(&data_dir).unwrap();
        assert!(cleared.image_path.is_empty());
        assert!(!data_dir.join("profile/profile-image.jpg").exists());
        assert_eq!(cleared.display_name, "秋玖");
        let _ = fs::remove_dir_all(&base);
    }
}
