use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::library::{
    load_favorite_groups, load_image_tags, save_favorite_groups, save_image_tags,
};
use crate::paths::{collect_managed_images, managed_image_roots, normalize_rel_path};
use crate::types::{CustomRoot, FavoriteGroup, ImageTagsMap};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct DirectoryHealthIssue {
    pub key: String,
    pub level: String,
    pub title: String,
    pub description: String,
    pub count: usize,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub action: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct DirectoryHealthSummary {
    pub total_images: usize,
    pub empty_folder_count: usize,
    pub invalid_tag_reference_count: usize,
    pub invalid_favorite_reference_count: usize,
    pub thumb_cache_count: usize,
    pub thumb_cache_bytes: i64,
    pub preview_cache_count: usize,
    pub preview_cache_bytes: i64,
    pub issues: Vec<DirectoryHealthIssue>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct CacheClearResult {
    pub deleted_files: usize,
    pub deleted_dirs: usize,
    pub bytes_freed: i64,
}

fn thumb_variants_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("image-variants").join("thumb")
}

fn preview_variants_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("image-variants").join("preview")
}

/// Returns (files, dirs, bytes) under `dir` (recursive). Missing directory yields zeros.
pub fn measure_directory_usage(dir: &Path) -> (usize, usize, i64) {
    let mut files = 0usize;
    let mut dirs = 0usize;
    let mut bytes = 0i64;
    for entry in walkdir::WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        if entry.file_type().is_dir() {
            dirs += 1;
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            files += 1;
            bytes += meta.len() as i64;
        }
    }
    // Do not count the measured root itself.
    dirs = dirs.saturating_sub(1);
    (files, dirs, bytes)
}

fn skipped_folder(name: &str) -> bool {
    matches!(name, "node_modules" | ".git" | ".trash" | "desktop-source")
}

fn folder_is_empty(path: &Path) -> bool {
    let Ok(entries) = fs::read_dir(path) else {
        return false;
    };
    for entry in entries.flatten() {
        if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            return false;
        }
        let upper = entry.file_name().to_string_lossy().to_uppercase();
        if upper != "THUMBS.DB" && upper != ".DS_STORE" && upper != "DESKTOP.INI" {
            return false;
        }
    }
    true
}

pub fn count_empty_folders(output_dir: &Path) -> usize {
    if !output_dir.is_dir() {
        return 0;
    }
    let mut count = 0;
    for entry in walkdir::WalkDir::new(output_dir)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            if !entry.file_type().is_dir() {
                return true;
            }
            !skipped_folder(&entry.file_name().to_string_lossy())
        })
        .flatten()
    {
        if !entry.file_type().is_dir() || entry.path() == output_dir {
            continue;
        }
        if folder_is_empty(entry.path()) {
            count += 1;
        }
    }
    count
}

fn valid_rel_paths(
    root_dir: &Path,
    output_dir: &Path,
    app_dir: Option<&Path>,
    custom_roots: &[CustomRoot],
) -> HashSet<String> {
    let roots = managed_image_roots(root_dir, output_dir, custom_roots);
    collect_managed_images(&roots, root_dir, app_dir)
        .into_iter()
        .map(|file| file.rel_path)
        .collect()
}

pub fn build_directory_health(
    data_dir: &Path,
    root_dir: &Path,
    output_dir: &Path,
    app_dir: Option<&Path>,
    custom_roots: &[CustomRoot],
    image_tags: &ImageTagsMap,
    favorites: &[FavoriteGroup],
) -> DirectoryHealthSummary {
    let valid_paths = valid_rel_paths(root_dir, output_dir, app_dir, custom_roots);
    let total_images = valid_paths.len();
    let empty_folder_count = count_empty_folders(output_dir);
    let invalid_tag_reference_count = image_tags
        .keys()
        .filter(|rel_path| !valid_paths.contains(*rel_path))
        .count();
    let mut invalid_favorite_reference_count = 0;
    for group in favorites {
        for rel_path in &group.paths {
            if !valid_paths.contains(&normalize_rel_path(rel_path)) {
                invalid_favorite_reference_count += 1;
            }
        }
    }
    let (thumb_cache_count, _, thumb_cache_bytes) =
        measure_directory_usage(&thumb_variants_dir(data_dir));
    let (preview_cache_count, _, preview_cache_bytes) =
        measure_directory_usage(&preview_variants_dir(data_dir));

    let mut issues = Vec::new();
    if empty_folder_count > 0 {
        issues.push(DirectoryHealthIssue {
            key: "empty_folders".into(),
            level: "warning".into(),
            title: "存在空文件夹".into(),
            description: "可以清理无内容目录，减少层级噪音，让图库结构更整洁。".into(),
            count: empty_folder_count,
            action: "clean_empty_folders".into(),
        });
    }
    if invalid_tag_reference_count > 0 {
        issues.push(DirectoryHealthIssue {
            key: "invalid_tag_refs".into(),
            level: "warning".into(),
            title: "存在失效标签引用".into(),
            description: "部分标签仍指向已不存在的图片，可以执行清理来移除这些无效关联。".into(),
            count: invalid_tag_reference_count,
            action: "cleanup_tags".into(),
        });
    }
    if invalid_favorite_reference_count > 0 {
        issues.push(DirectoryHealthIssue {
            key: "invalid_favorite_refs".into(),
            level: "warning".into(),
            title: "存在失效收藏引用".into(),
            description: "部分收藏分组仍引用已不存在的图片，可以执行清理来同步这些失效路径。"
                .into(),
            count: invalid_favorite_reference_count,
            action: "cleanup_favorites".into(),
        });
    }
    let cache_count = thumb_cache_count + preview_cache_count;
    if cache_count > 0 {
        issues.push(DirectoryHealthIssue {
            key: "cache_usage".into(),
            level: "info".into(),
            title: "存在缓存占用".into(),
            description: "可以清理预览缓存以回收空间，缩略图会在后续浏览时重新生成。".into(),
            count: cache_count,
            action: "clear_preview_cache".into(),
        });
    }

    DirectoryHealthSummary {
        total_images,
        empty_folder_count,
        invalid_tag_reference_count,
        invalid_favorite_reference_count,
        thumb_cache_count,
        thumb_cache_bytes,
        preview_cache_count,
        preview_cache_bytes,
        issues,
    }
}

/// Deletes `data/image-variants` and recreates the thumb/preview folders.
pub fn clear_preview_cache(data_dir: &Path) -> Result<CacheClearResult> {
    let variants_dir = data_dir.join("image-variants");
    let mut result = CacheClearResult::default();
    if variants_dir.exists() {
        let (files, dirs, bytes) = measure_directory_usage(&variants_dir);
        result.deleted_files = files;
        result.deleted_dirs = dirs;
        result.bytes_freed = bytes;
        fs::remove_dir_all(&variants_dir)?;
    }
    fs::create_dir_all(thumb_variants_dir(data_dir))?;
    fs::create_dir_all(preview_variants_dir(data_dir))?;
    Ok(result)
}

/// Removes empty directories below `output_dir` (mirrors Go `CleanEmptyFolders`).
pub fn clean_empty_folders(output_dir: &Path) -> Result<usize> {
    if !output_dir.is_dir() {
        return Ok(0);
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    for entry in walkdir::WalkDir::new(output_dir)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            if !entry.file_type().is_dir() {
                return true;
            }
            !skipped_folder(&entry.file_name().to_string_lossy())
        })
        .flatten()
    {
        if entry.file_type().is_dir() && entry.path() != output_dir {
            candidates.push(entry.path().to_path_buf());
        }
    }
    candidates.sort_by_key(|path| std::cmp::Reverse(path.to_string_lossy().len()));
    let mut removed = 0;
    for dir in candidates {
        if folder_is_empty(&dir) && fs::remove_dir_all(&dir).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

pub fn cleanup_tag_references(
    data_dir: &Path,
    root_dir: &Path,
    output_dir: &Path,
    app_dir: Option<&Path>,
    custom_roots: &[CustomRoot],
) -> Result<usize> {
    let valid_paths = valid_rel_paths(root_dir, output_dir, app_dir, custom_roots);
    let image_tags = load_image_tags(data_dir);
    let mut next: ImageTagsMap = Default::default();
    let mut removed = 0;
    for (rel_path, tag_ids) in image_tags {
        if valid_paths.contains(&rel_path) {
            next.insert(rel_path, tag_ids);
        } else {
            removed += 1;
        }
    }
    if removed > 0 {
        save_image_tags(data_dir, &next)?;
    }
    Ok(removed)
}

pub fn cleanup_favorite_references(
    data_dir: &Path,
    root_dir: &Path,
    output_dir: &Path,
    app_dir: Option<&Path>,
    custom_roots: &[CustomRoot],
) -> Result<usize> {
    let valid_paths = valid_rel_paths(root_dir, output_dir, app_dir, custom_roots);
    let groups = load_favorite_groups(data_dir);
    let mut removed = 0;
    let mut changed = false;
    let mut next: Vec<FavoriteGroup> = Vec::with_capacity(groups.len());
    for group in groups {
        let mut filtered: Vec<String> = Vec::new();
        for rel_path in &group.paths {
            let normalized = normalize_rel_path(rel_path);
            if normalized.is_empty() || !valid_paths.contains(&normalized) {
                removed += 1;
                changed = true;
                continue;
            }
            if !filtered.contains(&normalized) {
                filtered.push(normalized);
            }
        }
        if filtered.len() != group.paths.len() {
            changed = true;
        }
        next.push(FavoriteGroup {
            paths: filtered,
            ..group
        });
    }
    if changed {
        save_favorite_groups(data_dir, next)?;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{default_favorite_group, save_favorite_groups};

    #[test]
    fn builds_health_summary_and_cleans_references() {
        let base = std::env::temp_dir().join(format!("comfy-health-test-{}", std::process::id()));
        let app_dir = base.join("app");
        let data_dir = base.join("data");
        let root_dir = base.join("root");
        let output = root_dir.join("output");
        fs::create_dir_all(output.join("2026-12-23")).unwrap();
        fs::create_dir_all(output.join("empty_folder/nested")).unwrap();
        fs::create_dir_all(data_dir.join("image-variants/thumb")).unwrap();
        fs::create_dir_all(data_dir.join("image-variants/preview")).unwrap();
        fs::write(output.join("2026-12-23/a.png"), b"1234").unwrap();
        fs::write(data_dir.join("image-variants/thumb/t.png"), b"thumb-bytes").unwrap();
        fs::write(data_dir.join("image-variants/preview/p.png"), b"preview").unwrap();

        let mut image_tags: ImageTagsMap = Default::default();
        image_tags.insert("output/2026-12-23/a.png".into(), vec!["t1".into()]);
        image_tags.insert("output/missing.png".into(), vec!["t1".into()]);
        let groups = vec![FavoriteGroup {
            id: "default".into(),
            name: "Default Favorites".into(),
            paths: vec![
                "output/2026-12-23/a.png".into(),
                "output/missing.png".into(),
            ],
        }];
        save_favorite_groups(&data_dir, groups.clone()).unwrap();
        crate::library::save_image_tags(&data_dir, &image_tags).unwrap();

        let summary = build_directory_health(
            &data_dir,
            &root_dir,
            &output,
            Some(&app_dir),
            &[],
            &image_tags,
            &groups,
        );
        assert_eq!(summary.total_images, 1);
        assert_eq!(summary.empty_folder_count, 1);
        assert_eq!(summary.invalid_tag_reference_count, 1);
        assert_eq!(summary.invalid_favorite_reference_count, 1);
        assert_eq!(summary.thumb_cache_count, 1);
        assert_eq!(summary.preview_cache_count, 1);
        assert_eq!(summary.thumb_cache_bytes, 11);
        assert_eq!(summary.preview_cache_bytes, 7);
        assert_eq!(summary.issues.len(), 4);

        assert_eq!(
            cleanup_tag_references(&data_dir, &root_dir, &output, Some(&app_dir), &[]).unwrap(),
            1
        );
        assert_eq!(
            cleanup_favorite_references(&data_dir, &root_dir, &output, Some(&app_dir), &[])
                .unwrap(),
            1
        );
        let cleaned = load_favorite_groups(&data_dir);
        assert_eq!(cleaned[0].paths, vec!["output/2026-12-23/a.png"]);

        assert_eq!(clean_empty_folders(&output).unwrap(), 2);
        assert!(!output.join("empty_folder").exists());

        let cleared = clear_preview_cache(&data_dir).unwrap();
        assert_eq!(cleared.deleted_files, 2);
        assert!(data_dir.join("image-variants/thumb").is_dir());
        assert!(data_dir.join("image-variants/preview").is_dir());
        assert!(default_favorite_group().paths.is_empty());
        let _ = fs::remove_dir_all(&base);
    }
}
