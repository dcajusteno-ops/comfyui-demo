use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use comfy_core::paths::{normalize_rel_path, resolve_root_path};
use md5::{Digest, Md5};

pub const THUMB_MAX_DIMENSION: u32 = 640;
pub const PREVIEW_MAX_DIMENSION: u32 = 1600;
pub const WALLPAPER_MAX_DIMENSION: u32 = 2560;
pub const WALLPAPER_BLUR_MAX_DIMENSION: u32 = 1280;
pub const AVATAR_MAX_DIMENSION: u32 = 256;

pub fn max_dimension(kind: &str) -> Option<u32> {
    match kind {
        "thumb" => Some(THUMB_MAX_DIMENSION),
        "preview" => Some(PREVIEW_MAX_DIMENSION),
        _ => None,
    }
}

/// Mirrors Go `imageVariantFilename`: md5("{kind}:{normalizedRelPath}") + ".png".
pub fn variant_filename(kind: &str, rel_path: &str) -> String {
    let normalized = normalize_rel_path(rel_path);
    let mut hasher = Md5::new();
    hasher.update(format!("{kind}:{normalized}").as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(32);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    format!("{hex}.png")
}

pub fn variant_dir(data_dir: &Path, kind: &str) -> PathBuf {
    data_dir.join("image-variants").join(kind)
}

pub fn variant_path(data_dir: &Path, kind: &str, rel_path: &str) -> PathBuf {
    variant_dir(data_dir, kind).join(variant_filename(kind, rel_path))
}

/// Mirrors Go `scaledDimensions`: never upscales, rounds to nearest pixel, min 1px.
pub fn scaled_dimensions(width: u32, height: u32, max_dimension: u32) -> (u32, u32) {
    if width == 0 || height == 0 || max_dimension == 0 {
        return (width, height);
    }
    if width <= max_dimension && height <= max_dimension {
        return (width, height);
    }
    if width >= height {
        let scaled_height = ((height as f64 * max_dimension as f64) / width as f64).round() as u32;
        (max_dimension, scaled_height.max(1))
    } else {
        let scaled_width = ((width as f64 * max_dimension as f64) / height as f64).round() as u32;
        (scaled_width.max(1), max_dimension)
    }
}

/// Ensures a resized PNG variant exists for `rel_path`. Returns the variant path.
/// Reuses the cached variant when it is newer than the source image.
pub fn ensure_variant(
    data_dir: &Path,
    root_dir: &Path,
    kind: &str,
    rel_path: &str,
) -> Result<PathBuf> {
    let source_rel = normalize_rel_path(rel_path);
    if source_rel.is_empty() {
        bail!("empty relative path");
    }
    let Some(max_dim) = max_dimension(kind) else {
        bail!("unsupported variant kind: {kind}");
    };
    let source_path = resolve_root_path(root_dir, &source_rel)?;
    let source_meta =
        fs::metadata(&source_path).with_context(|| format!("stat {}", source_path.display()))?;
    let source_modified = source_meta.modified()?;

    let target = variant_path(data_dir, kind, &source_rel);
    if let Ok(target_meta) = fs::metadata(&target) {
        if target_meta
            .modified()
            .map(|modified| modified >= source_modified)
            .unwrap_or(false)
        {
            return Ok(target);
        }
    }

    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }

    let decoded = image::ImageReader::open(&source_path)
        .with_context(|| format!("open {}", source_path.display()))?
        .with_guessed_format()
        .context("guess image format")?
        .decode()
        .with_context(|| format!("decode {}", source_path.display()))?;
    let (target_width, target_height) =
        scaled_dimensions(decoded.width(), decoded.height(), max_dim);
    let filter = if kind == "thumb" {
        image::imageops::FilterType::Triangle
    } else {
        image::imageops::FilterType::CatmullRom
    };
    let resized = image::imageops::resize(&decoded, target_width, target_height, filter);
    drop(decoded);

    let mut temp_name = target
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    temp_name.push(format!(".{}.tmp", std::process::id()));
    let temp_path = target.with_file_name(temp_name);
    let save_result = resized.save_with_format(&temp_path, image::ImageFormat::Png);
    drop(resized);
    if let Err(error) = save_result {
        let _ = fs::remove_file(&temp_path);
        return Err(error).with_context(|| format!("write {}", target.display()));
    }
    if let Ok(file) = fs::File::options().write(true).open(&temp_path) {
        let _ = file.set_modified(source_modified);
    }
    if let Err(error) = fs::rename(&temp_path, &target) {
        let _ = fs::remove_file(&temp_path);
        return Err(error).with_context(|| format!("rename {}", target.display()));
    }
    Ok(target)
}

/// Decodes an image into straight RGBA8 bytes (for GPU texture upload).
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub fn decode_rgba(path: &Path) -> Result<DecodedImage> {
    let image = image::ImageReader::open(path)
        .with_context(|| format!("open {}", path.display()))?
        .with_guessed_format()
        .context("guess image format")?
        .decode()
        .with_context(|| format!("decode {}", path.display()))?;
    let rgba = image.to_rgba8();
    Ok(DecodedImage {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

/// Decodes and downscales an image to at most `max_dimension` on its longest side.
/// Used for wallpapers/avatars so a 4K/8K source does not stay resident as a huge texture.
pub fn decode_scaled_rgba(
    path: &Path,
    max_dimension: u32,
    filter: image::imageops::FilterType,
) -> Result<DecodedImage> {
    let image = image::ImageReader::open(path)
        .with_context(|| format!("open {}", path.display()))?
        .with_guessed_format()
        .context("guess image format")?
        .decode()
        .with_context(|| format!("decode {}", path.display()))?;
    let (width, height) = scaled_dimensions(image.width(), image.height(), max_dimension);
    let resized = if width == image.width() && height == image.height() {
        image.to_rgba8()
    } else {
        image::imageops::resize(&image, width, height, filter)
    };
    Ok(DecodedImage {
        width: resized.width(),
        height: resized.height(),
        rgba: resized.into_raw(),
    })
}

/// Downscales an already decoded image and applies a single Gaussian blur pass.
pub fn blur_decoded(decoded: &DecodedImage) -> Result<DecodedImage> {
    let (width, height) =
        scaled_dimensions(decoded.width, decoded.height, WALLPAPER_BLUR_MAX_DIMENSION);
    let buffer = image::RgbaImage::from_raw(decoded.width, decoded.height, decoded.rgba.clone())
        .context("wallpaper rgba buffer")?;
    let resized = if width == decoded.width && height == decoded.height {
        buffer
    } else {
        image::imageops::resize(
            &buffer,
            width,
            height,
            image::imageops::FilterType::Triangle,
        )
    };
    let blurred = image::imageops::blur(&resized, 10.0);
    Ok(DecodedImage {
        width: blurred.width(),
        height: blurred.height(),
        rgba: blurred.into_raw(),
    })
}

/// Decodes a wallpaper for the UI. When `blur` is enabled the wallpaper is downscaled and
/// blurred once (the plan's single-blur approximation of CSS backdrop-filter on panels).
pub fn decode_wallpaper(path: &Path, blur: bool) -> Result<DecodedImage> {
    let max_dimension = if blur {
        WALLPAPER_BLUR_MAX_DIMENSION
    } else {
        WALLPAPER_MAX_DIMENSION
    };
    let filter = if blur {
        image::imageops::FilterType::Triangle
    } else {
        image::imageops::FilterType::CatmullRom
    };
    let decoded = decode_scaled_rgba(path, max_dimension, filter)?;
    if !blur {
        return Ok(decoded);
    }
    blur_decoded(&decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_filename_matches_go_hash_shape() {
        let name = variant_filename("thumb", "2026-12-23\\a.png");
        assert_eq!(name.len(), 32 + 4);
        assert!(name.ends_with(".png"));
        assert_eq!(name, variant_filename("thumb", "2026-12-23/a.png"));
        assert_ne!(name, variant_filename("preview", "2026-12-23/a.png"));
    }

    #[test]
    fn scaled_dimensions_keep_aspect_and_do_not_upscale() {
        assert_eq!(scaled_dimensions(400, 300, 640), (400, 300));
        assert_eq!(scaled_dimensions(1280, 720, 640), (640, 360));
        assert_eq!(scaled_dimensions(720, 1280, 640), (360, 640));
        assert_eq!(scaled_dimensions(100, 4000, 640), (16, 640));
    }

    #[test]
    fn decode_wallpaper_scales_and_blurs() {
        let base = std::env::temp_dir().join(format!(
            "comfy-wallpaper-decode-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&base).unwrap();
        let source = base.join("wallpaper.png");
        let image = image::RgbaImage::from_pixel(3000, 1500, image::Rgba([10, 20, 30, 255]));
        image.save(&source).unwrap();

        let normal = decode_wallpaper(&source, false).unwrap();
        assert_eq!((normal.width, normal.height), (2560, 1280));
        assert_eq!(normal.rgba.len(), 2560 * 1280 * 4);

        let blurred = decode_wallpaper(&source, true).unwrap();
        assert_eq!((blurred.width, blurred.height), (1280, 640));
        assert_eq!(blurred.rgba.len(), 1280 * 640 * 4);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn ensure_variant_resizes_and_caches() {
        let base = std::env::temp_dir().join(format!("comfy-variant-test-{}", std::process::id()));
        let root = base.join("root");
        let data = base.join("data");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        let source = root.join("big.png");
        let image = image::RgbaImage::from_pixel(1280, 720, image::Rgba([10, 20, 30, 255]));
        image.save(&source).unwrap();

        let thumb = ensure_variant(&data, &root, "thumb", "big.png").unwrap();
        assert!(thumb.exists());
        let (width, height) = image::image_dimensions(&thumb).unwrap();
        assert_eq!((width, height), (640, 360));

        let first_modified = std::fs::metadata(&thumb).unwrap().modified().unwrap();
        let again = ensure_variant(&data, &root, "thumb", "big.png").unwrap();
        assert_eq!(again, thumb);
        assert_eq!(
            std::fs::metadata(&again).unwrap().modified().unwrap(),
            first_modified
        );

        let decoded = decode_rgba(&thumb).unwrap();
        assert_eq!(decoded.width, 640);
        assert_eq!(decoded.rgba.len(), 640 * 360 * 4);
        let _ = std::fs::remove_dir_all(&base);
    }
}
