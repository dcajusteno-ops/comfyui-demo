use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{bail, Context, Result};
use chrono::{DateTime, Local, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use crate::paths::{normalize_rel_path, resolve_root_path};
use crate::store::{read_json, write_json_atomic};

pub const TRASH_ASSET_PREFIX: &str = "__trash__/";

pub type TrashMetadataMap = BTreeMap<String, TrashMetadata>;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct TrashMetadata {
    pub original_path: String,
    pub deleted_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct TrashItem {
    pub filename: String,
    pub original_path: String,
    pub deleted_at: String,
    pub path: String,
}

pub fn trash_dir(app_dir: &Path) -> PathBuf {
    app_dir.join(".trash")
}

pub fn trash_metadata_file(data_dir: &Path) -> PathBuf {
    data_dir.join("trash-metadata.json")
}

pub fn trash_rel_path(filename: &str) -> String {
    let cleaned = normalize_rel_path(filename);
    if cleaned.is_empty() {
        String::new()
    } else {
        format!("{TRASH_ASSET_PREFIX}{cleaned}")
    }
}

fn now_rfc3339() -> String {
    Local::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}

fn format_rfc3339(time: SystemTime) -> String {
    let local: DateTime<Local> = time.into();
    local.to_rfc3339_opts(SecondsFormat::Secs, false)
}

fn timestamp_suffix() -> String {
    Local::now().format("%Y%m%d_%H%M%S").to_string()
}

fn split_name(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(index) if index > 0 => (&name[..index], &name[index..]),
        _ => (name, ""),
    }
}

pub fn load_trash_metadata_raw(data_dir: &Path) -> TrashMetadataMap {
    read_json::<TrashMetadataMap>(&trash_metadata_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub fn save_trash_metadata(data_dir: &Path, metadata: &TrashMetadataMap) -> Result<()> {
    write_json_atomic(&trash_metadata_file(data_dir), metadata)
}

/// Loads trash metadata and reconciles it with the actual contents of `<app_dir>/.trash`.
pub fn load_trash_metadata(app_dir: &Path, data_dir: &Path) -> TrashMetadataMap {
    let mut metadata = load_trash_metadata_raw(data_dir);
    let mut changed = false;
    if let Ok(entries) = fs::read_dir(trash_dir(app_dir)) {
        let mut existing: std::collections::HashSet<String> = Default::default();
        for entry in entries.flatten() {
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            existing.insert(name.clone());
            if !metadata.contains_key(&name) {
                let modified = entry
                    .metadata()
                    .and_then(|meta| meta.modified())
                    .unwrap_or(SystemTime::now());
                let local: DateTime<Local> = modified.into();
                let date_folder = local.format("%Y-%m-%d").to_string();
                metadata.insert(
                    name.clone(),
                    TrashMetadata {
                        original_path: format!("{date_folder}/{name}"),
                        deleted_at: format_rfc3339(modified),
                    },
                );
                changed = true;
            }
        }
        let stale: Vec<String> = metadata
            .keys()
            .filter(|name| !existing.contains(*name))
            .cloned()
            .collect();
        for name in stale {
            metadata.remove(&name);
            changed = true;
        }
    } else if !metadata.is_empty() {
        metadata.clear();
        changed = true;
    }
    if changed {
        let _ = save_trash_metadata(data_dir, &metadata);
    }
    metadata
}

fn unique_trash_filename(name: &str, existing: &std::collections::HashSet<String>) -> String {
    if !existing.contains(name) {
        return name.to_owned();
    }
    let (base, ext) = split_name(name);
    let timestamp = timestamp_suffix();
    let candidate = format!("{base}_{timestamp}{ext}");
    if !existing.contains(&candidate) {
        return candidate;
    }
    let mut index = 1;
    loop {
        let candidate = format!("{base}_{timestamp}_{index}{ext}");
        if !existing.contains(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

pub fn move_file(source: &Path, dest: &Path) -> Result<()> {
    if fs::rename(source, dest).is_ok() {
        return Ok(());
    }
    fs::copy(source, dest).with_context(|| format!("copy {}", source.display()))?;
    fs::remove_file(source).with_context(|| format!("remove {}", source.display()))?;
    Ok(())
}

fn existing_trash_names(app_dir: &Path) -> std::collections::HashSet<String> {
    let mut existing = std::collections::HashSet::new();
    if let Ok(entries) = fs::read_dir(trash_dir(app_dir)) {
        for entry in entries.flatten() {
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                continue;
            }
            existing.insert(entry.file_name().to_string_lossy().into_owned());
        }
    }
    existing
}

/// Moves a managed image into the trash directory and records metadata.
/// Returns the filename inside the trash directory.
pub fn delete_image(
    app_dir: &Path,
    data_dir: &Path,
    root_dir: &Path,
    rel_path: &str,
) -> Result<String> {
    let rel = normalize_rel_path(rel_path);
    if rel.is_empty() {
        bail!("invalid filename");
    }
    let target_path = resolve_root_path(root_dir, &rel)?;
    let meta = fs::metadata(&target_path).with_context(|| "file not found")?;
    if !meta.is_file() {
        bail!("file not found");
    }
    let Some(file_name) = target_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
    else {
        bail!("invalid filename");
    };

    let mut trash_meta = load_trash_metadata(app_dir, data_dir);
    let existing = existing_trash_names(app_dir);
    let trash_name = unique_trash_filename(&file_name, &existing);
    let target_dir = trash_dir(app_dir);
    fs::create_dir_all(&target_dir).with_context(|| format!("create {}", target_dir.display()))?;
    let trash_path = target_dir.join(&trash_name);
    move_file(&target_path, &trash_path).context("failed to move to trash")?;
    trash_meta.insert(
        trash_name.clone(),
        TrashMetadata {
            original_path: rel,
            deleted_at: now_rfc3339(),
        },
    );
    save_trash_metadata(data_dir, &trash_meta)?;
    Ok(trash_name)
}

pub fn list_trash(app_dir: &Path, data_dir: &Path) -> Vec<TrashItem> {
    let metadata = load_trash_metadata(app_dir, data_dir);
    let mut items: Vec<TrashItem> = metadata
        .into_iter()
        .map(|(filename, item_meta)| TrashItem {
            path: trash_rel_path(&filename),
            filename,
            original_path: item_meta.original_path,
            deleted_at: item_meta.deleted_at,
        })
        .collect();
    items.sort_by(|left, right| right.deleted_at.cmp(&left.deleted_at));
    items
}

fn restore_target_path(root_dir: &Path, original_rel: &str) -> PathBuf {
    let normalized = normalize_rel_path(original_rel);
    let mut path = root_dir.to_path_buf();
    if !normalized.is_empty() {
        path = path.join(normalized.replace('/', std::path::MAIN_SEPARATOR_STR));
    }
    if path.exists() {
        let parent = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let name = path
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (base, ext) = split_name(&name);
        let timestamp = timestamp_suffix();
        let mut candidate = parent.join(format!("{base}_{timestamp}{ext}"));
        let mut index = 1;
        while candidate.exists() {
            candidate = parent.join(format!("{base}_{timestamp}_{index}{ext}"));
            index += 1;
        }
        path = candidate;
    }
    path
}

/// Restores a trashed file back to its original root-relative path under `root_dir`.
/// Returns the absolute restore path.
pub fn restore_trash(
    app_dir: &Path,
    data_dir: &Path,
    root_dir: &Path,
    filename: &str,
) -> Result<PathBuf> {
    let mut metadata = load_trash_metadata(app_dir, data_dir);
    let Some(item_meta) = metadata.get(filename).cloned() else {
        bail!("file not found in trash");
    };
    let trash_path = trash_dir(app_dir).join(filename);
    let restore_path = restore_target_path(root_dir, &item_meta.original_path);
    if let Some(parent) = restore_path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    move_file(&trash_path, &restore_path)?;
    metadata.remove(filename);
    save_trash_metadata(data_dir, &metadata)?;
    Ok(restore_path)
}

pub fn batch_restore_trash(
    app_dir: &Path,
    data_dir: &Path,
    root_dir: &Path,
    filenames: &[String],
) -> usize {
    let mut restored = 0;
    for filename in filenames {
        if restore_trash(app_dir, data_dir, root_dir, filename).is_ok() {
            restored += 1;
        }
    }
    restored
}

pub fn delete_trash_item(app_dir: &Path, data_dir: &Path, filename: &str) -> Result<()> {
    let trash_path = trash_dir(app_dir).join(filename);
    match fs::remove_file(&trash_path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(error).with_context(|| format!("remove {}", trash_path.display()))
        }
    }
    let mut metadata = load_trash_metadata(app_dir, data_dir);
    if metadata.remove(filename).is_some() {
        save_trash_metadata(data_dir, &metadata)?;
    }
    Ok(())
}

pub fn batch_delete_trash(app_dir: &Path, data_dir: &Path, filenames: &[String]) -> usize {
    let mut deleted = 0;
    for filename in filenames {
        if delete_trash_item(app_dir, data_dir, filename).is_ok() {
            deleted += 1;
        }
    }
    deleted
}

pub fn empty_trash(app_dir: &Path, data_dir: &Path) -> Result<usize> {
    let dir = trash_dir(app_dir);
    let mut deleted = 0;
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
            let removed = if is_dir {
                fs::remove_dir_all(entry.path()).is_ok()
            } else {
                fs::remove_file(entry.path()).is_ok()
            };
            if removed {
                deleted += 1;
            }
        }
    }
    if deleted > 0 {
        save_trash_metadata(data_dir, &TrashMetadataMap::new())?;
    }
    Ok(deleted)
}

/// Removes trash items whose `deletedAt` is older than `retention_days`.
pub fn clean_expired_trash(app_dir: &Path, data_dir: &Path, retention_days: i64) -> Result<usize> {
    let days = if retention_days <= 0 {
        30
    } else {
        retention_days
    };
    let cutoff = Utc::now() - chrono::Duration::days(days);
    let mut metadata = load_trash_metadata(app_dir, data_dir);
    let mut expired: Vec<String> = Vec::new();
    for (filename, item) in &metadata {
        if let Ok(parsed) = DateTime::parse_from_rfc3339(&item.deleted_at) {
            if parsed.with_timezone(&Utc) < cutoff {
                expired.push(filename.clone());
            }
        }
    }
    let mut deleted = 0;
    for filename in expired {
        let trash_path = trash_dir(app_dir).join(&filename);
        match fs::remove_file(&trash_path) {
            Ok(()) => {
                metadata.remove(&filename);
                deleted += 1;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                metadata.remove(&filename);
                deleted += 1;
            }
            Err(_) => {}
        }
    }
    if deleted > 0 {
        save_trash_metadata(data_dir, &metadata)?;
    }
    Ok(deleted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_env(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("comfy-trash-{tag}-{}", std::process::id()));
        let app_dir = base.join("app");
        let data_dir = base.join("data");
        let root_dir = base.join("root");
        fs::create_dir_all(&app_dir).unwrap();
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(root_dir.join("output/2026-12-23")).unwrap();
        (app_dir, data_dir, root_dir)
    }

    #[test]
    fn delete_records_metadata_and_moves_file() {
        let (app_dir, data_dir, root_dir) = temp_env("delete");
        let file = root_dir.join("output/2026-12-23/a.png");
        fs::write(&file, b"image-bytes").unwrap();

        let trash_name =
            delete_image(&app_dir, &data_dir, &root_dir, "output/2026-12-23/a.png").unwrap();
        assert_eq!(trash_name, "a.png");
        assert!(!file.exists());
        assert!(trash_dir(&app_dir).join("a.png").exists());

        let meta = load_trash_metadata(&app_dir, &data_dir);
        assert_eq!(meta["a.png"].original_path, "output/2026-12-23/a.png");
        assert!(!meta["a.png"].deleted_at.is_empty());

        let items = list_trash(&app_dir, &data_dir);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, "__trash__/a.png");

        // Deleting another file with the same name must not overwrite the trashed one.
        fs::write(&file, b"second").unwrap();
        let second =
            delete_image(&app_dir, &data_dir, &root_dir, "output/2026-12-23/a.png").unwrap();
        assert_ne!(second, "a.png");
        assert!(second.starts_with("a_"));
        assert_eq!(list_trash(&app_dir, &data_dir).len(), 2);
        let _ = fs::remove_dir_all(app_dir.parent().unwrap());
    }

    #[test]
    fn restore_returns_file_and_clears_metadata() {
        let (app_dir, data_dir, root_dir) = temp_env("restore");
        let file = root_dir.join("output/2026-12-23/b.png");
        fs::write(&file, b"b").unwrap();
        let trash_name =
            delete_image(&app_dir, &data_dir, &root_dir, "output/2026-12-23/b.png").unwrap();
        let restored = restore_trash(&app_dir, &data_dir, &root_dir, &trash_name).unwrap();
        assert_eq!(restored, file);
        assert!(file.exists());
        assert_eq!(fs::read(&file).unwrap(), b"b");
        assert!(list_trash(&app_dir, &data_dir).is_empty());
        let _ = fs::remove_dir_all(app_dir.parent().unwrap());
    }

    #[test]
    fn expires_old_trash_items() {
        let (app_dir, data_dir, _root_dir) = temp_env("expire");
        let trash = trash_dir(&app_dir);
        fs::create_dir_all(&trash).unwrap();
        fs::write(trash.join("old.png"), b"old").unwrap();
        fs::write(trash.join("new.png"), b"new").unwrap();
        let mut meta = TrashMetadataMap::new();
        meta.insert(
            "old.png".into(),
            TrashMetadata {
                original_path: "output/old.png".into(),
                deleted_at: (Utc::now() - chrono::Duration::days(40)).to_rfc3339(),
            },
        );
        meta.insert(
            "new.png".into(),
            TrashMetadata {
                original_path: "output/new.png".into(),
                deleted_at: Utc::now().to_rfc3339(),
            },
        );
        save_trash_metadata(&data_dir, &meta).unwrap();
        let removed = clean_expired_trash(&app_dir, &data_dir, 30).unwrap();
        assert_eq!(removed, 1);
        assert!(!trash.join("old.png").exists());
        assert!(trash.join("new.png").exists());
        let meta = load_trash_metadata(&app_dir, &data_dir);
        assert!(!meta.contains_key("old.png"));
        assert!(meta.contains_key("new.png"));
        let _ = fs::remove_dir_all(app_dir.parent().unwrap());
    }

    #[test]
    fn empty_trash_removes_files_and_metadata() {
        let (app_dir, data_dir, root_dir) = temp_env("empty");
        fs::write(root_dir.join("output/2026-12-23/c.png"), b"c").unwrap();
        delete_image(&app_dir, &data_dir, &root_dir, "output/2026-12-23/c.png").unwrap();
        let removed = empty_trash(&app_dir, &data_dir).unwrap();
        assert_eq!(removed, 1);
        assert!(list_trash(&app_dir, &data_dir).is_empty());
        assert!(!trash_dir(&app_dir).join("c.png").exists());
        let _ = fs::remove_dir_all(app_dir.parent().unwrap());
    }
}
