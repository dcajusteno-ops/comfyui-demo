use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Result};
use chrono::Local;

use crate::auto_rules::move_managed_image_to_folder;
use crate::paths::{
    is_image_ext, is_sub_path, normalize_rel_path, relative_to_root, resolve_root_path,
};

fn has_drive_prefix(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn lexical_clean(path: &Path) -> PathBuf {
    let mut cleaned = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                let can_pop =
                    matches!(cleaned.components().next_back(), Some(Component::Normal(_)));
                if can_pop {
                    cleaned.pop();
                } else if !cleaned.has_root() {
                    cleaned.push(component.as_os_str());
                }
            }
            other => cleaned.push(other.as_os_str()),
        }
    }
    cleaned
}

fn validate_target_folder(root_dir: &Path, target_folder: &str) -> Result<PathBuf> {
    let cleaned_input = target_folder.trim();
    let is_absolute = Path::new(cleaned_input).is_absolute() || has_drive_prefix(cleaned_input);
    let target_path = if is_absolute {
        if cleaned_input.contains(['<', '>', '"', '|', '?', '*']) {
            bail!("folder path contains invalid characters");
        }
        lexical_clean(Path::new(cleaned_input))
    } else {
        let relative = lexical_clean(Path::new(cleaned_input));
        if relative
            .components()
            .any(|component| matches!(component, Component::ParentDir))
        {
            bail!("path is outside the root directory");
        }
        let normalized = normalize_rel_path(&relative.to_string_lossy());
        if normalized.contains(['<', '>', ':', '"', '|', '?', '*']) {
            bail!("folder name contains invalid characters");
        }
        lexical_clean(&root_dir.join(normalized.replace('/', std::path::MAIN_SEPARATOR_STR)))
    };
    if !is_sub_path(root_dir, &target_path) {
        bail!("target folder must stay inside root directory");
    }
    Ok(target_path)
}

/// Moves each managed image into `target_folder` (relative to root, or an absolute folder inside root).
/// Returns the number of images processed successfully, matching Go `BatchMove`.
pub fn batch_move(
    root_dir: &Path,
    data_dir: &Path,
    paths: &[String],
    target_folder: &str,
) -> Result<usize> {
    let target_path = validate_target_folder(root_dir, target_folder)?;
    std::fs::create_dir_all(&target_path)?;
    let target_rel = relative_to_root(root_dir, &target_path).unwrap_or_default();
    let mut success_count = 0usize;
    for rel_path in paths {
        if move_managed_image_to_folder(root_dir, data_dir, rel_path, &target_rel).is_ok() {
            success_count += 1;
        }
    }
    Ok(success_count)
}

/// Copies (or moves) managed images into an arbitrary target directory.
/// Mirrors Go `ExportImages`: no metadata remapping, missing sources are skipped.
pub fn export_images(
    root_dir: &Path,
    paths: &[String],
    target_dir: &str,
    move_files: bool,
) -> Result<usize> {
    let cleaned = target_dir.trim();
    if cleaned.is_empty() {
        bail!("target directory is empty");
    }
    let target_path = PathBuf::from(cleaned);
    std::fs::create_dir_all(&target_path)?;
    let mut success_count = 0usize;
    for rel_path in paths {
        let Ok(source_path) = resolve_root_path(root_dir, rel_path) else {
            continue;
        };
        let Some(file_name) = source_path.file_name() else {
            continue;
        };
        if !source_path.is_file() {
            continue;
        }
        let dest_path = target_path.join(file_name);
        if std::fs::copy(&source_path, &dest_path).is_err() {
            continue;
        }
        if move_files {
            let _ = std::fs::remove_file(&source_path);
        }
        success_count += 1;
    }
    Ok(success_count)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UploadResult {
    pub count: usize,
    pub errors: Vec<String>,
    pub imported_rel_paths: Vec<String>,
}

fn split_name_ext(file_name: &str) -> (&str, &str) {
    match file_name.rfind('.') {
        Some(index) if index > 0 => (&file_name[..index], &file_name[index..]),
        _ => (file_name, ""),
    }
}

/// Copies external image files into the output directory (or a target folder under root).
/// Mirrors Go `UploadImages`: skips directories, rejects non-images, appends a timestamp on collision.
pub fn upload_images(
    root_dir: &Path,
    output_dir: &Path,
    paths: &[PathBuf],
    target_folder: &str,
) -> Result<UploadResult> {
    let target_path = if target_folder.trim().is_empty() {
        output_dir.to_path_buf()
    } else {
        resolve_root_path(root_dir, target_folder)?
    };
    std::fs::create_dir_all(&target_path)?;
    let mut result = UploadResult::default();
    for src_path in paths {
        let file_name = src_path
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_default();
        let meta = match std::fs::metadata(src_path) {
            Ok(meta) => meta,
            Err(_) => {
                result.errors.push(format!("{file_name}: file not found"));
                continue;
            }
        };
        let ext = src_path
            .extension()
            .map(|value| format!(".{}", value.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        if !is_image_ext(&ext) {
            result
                .errors
                .push(format!("{file_name}: not an image file"));
            continue;
        }
        if meta.is_dir() {
            continue;
        }
        let mut dest_path = target_path.join(&file_name);
        if dest_path.exists() {
            let (base, ext_part) = split_name_ext(&file_name);
            let timestamp = Local::now().format("%Y%m%d_%H%M%S").to_string();
            dest_path = target_path.join(format!("{base}_{timestamp}{ext_part}"));
        }
        if std::fs::copy(src_path, &dest_path).is_err() {
            result.errors.push(format!("{file_name}: copy failed"));
            continue;
        }
        result.count += 1;
        if let Some(rel) = relative_to_root(root_dir, &dest_path) {
            result.imported_rel_paths.push(rel);
        }
    }
    Ok(result)
}

/// Moves root-level images in the output directory into `YYYY/MM` (or `YYYY` when mode == "year").
pub fn organize_files(output_dir: &Path, mode: &str) -> Result<usize> {
    let entries = std::fs::read_dir(output_dir)?;
    let mut organized = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        let Some(file_name) = path
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
        else {
            continue;
        };
        let ext = path
            .extension()
            .map(|value| format!(".{}", value.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        if !is_image_ext(&ext) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let mod_time = meta
            .modified()
            .map(chrono::DateTime::<Local>::from)
            .unwrap_or_else(|_| Local::now());
        let year = mod_time.format("%Y").to_string();
        let month = mod_time.format("%m").to_string();
        let target_rel = if mode == "year" {
            year
        } else {
            format!("{year}/{month}")
        };
        let target_dir = output_dir.join(target_rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        std::fs::create_dir_all(&target_dir)?;
        let mut dest_path = target_dir.join(&file_name);
        if dest_path.exists() {
            let (base, ext_part) = split_name_ext(&file_name);
            let timestamp = Local::now().format("%Y%m%d_%H%M%S").to_string();
            dest_path = target_dir.join(format!("{base}_{timestamp}{ext_part}"));
        }
        if std::fs::rename(&path, &dest_path).is_err() {
            if std::fs::copy(&path, &dest_path).is_ok() {
                let _ = std::fs::remove_file(&path);
            } else {
                continue;
            }
        }
        organized += 1;
    }
    Ok(organized)
}

fn strip_verbatim(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(stripped) = text.strip_prefix(r"\\?\") {
        if !stripped.starts_with("UNC\\") {
            return PathBuf::from(stripped);
        }
    }
    path
}

/// Resolves an absolute path to a normalized path relative to the bound root directory.
pub fn get_relative_path(root_dir: &Path, abs_path: &str) -> Result<String> {
    let cleaned = abs_path.trim();
    if cleaned.is_empty() {
        bail!("path is empty");
    }
    let raw = PathBuf::from(cleaned);
    let absolute = if raw.is_absolute() {
        raw
    } else {
        std::env::current_dir()?.join(raw)
    };
    let canonical = std::fs::canonicalize(&absolute).unwrap_or(absolute);
    let canonical = strip_verbatim(canonical);
    if !is_sub_path(root_dir, &canonical) {
        bail!("path is outside the root directory");
    }
    Ok(relative_to_root(root_dir, &canonical).unwrap_or_default())
}

/// Lists immediate sub-folders under `rel_path` (or root when empty), skipping ignored directories.
pub fn get_sub_folders(root_dir: &Path, rel_path: &str) -> Result<Vec<String>> {
    let base = if rel_path.trim().is_empty() {
        root_dir.to_path_buf()
    } else {
        resolve_root_path(root_dir, rel_path)?
    };
    let mut folders = Vec::new();
    for entry in std::fs::read_dir(&base)? {
        let entry = entry?;
        if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if matches!(
            name.as_str(),
            "node_modules" | ".git" | ".trash" | "desktop-source"
        ) {
            continue;
        }
        let folder_rel = if rel_path.trim().is_empty() {
            name
        } else {
            format!("{}/{}", normalize_rel_path(rel_path), name)
        };
        folders.push(folder_rel);
    }
    folders.sort();
    Ok(folders)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{
        add_tag_to_image, load_favorite_groups, load_image_notes, load_image_tags,
        save_favorite_groups, set_image_note,
    };
    use crate::types::FavoriteGroup;
    use std::fs;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("comfy-file-ops-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn batch_move_moves_files_and_remaps_metadata() {
        let base = temp_dir("move");
        let root = base.join("root");
        let data = base.join("data");
        fs::create_dir_all(root.join("2026-12-23")).unwrap();
        fs::create_dir_all(&data).unwrap();
        fs::write(root.join("2026-12-23/a.png"), b"a").unwrap();
        fs::write(root.join("2026-12-23/b.png"), b"b").unwrap();
        add_tag_to_image(&data, "2026-12-23/a.png", "tag-1").unwrap();
        set_image_note(&data, "2026-12-23/a.png", "keep me").unwrap();
        save_favorite_groups(
            &data,
            vec![FavoriteGroup {
                id: "default".into(),
                name: "Default Favorites".into(),
                paths: vec!["2026-12-23/a.png".into()],
            }],
        )
        .unwrap();

        let moved = batch_move(
            &root,
            &data,
            &["2026-12-23/a.png".into(), "2026-12-23/b.png".into()],
            "精选集",
        )
        .unwrap();
        assert_eq!(moved, 2);
        assert!(!root.join("2026-12-23/a.png").exists());
        assert!(root.join("精选集/a.png").exists());
        assert!(root.join("精选集/b.png").exists());
        let image_tags = load_image_tags(&data);
        assert_eq!(
            image_tags.get("精选集/a.png").unwrap(),
            &vec!["tag-1".to_owned()]
        );
        assert!(!image_tags.contains_key("2026-12-23/a.png"));
        let notes = load_image_notes(&data);
        assert_eq!(
            notes.get("精选集/a.png").map(String::as_str),
            Some("keep me")
        );
        let groups = load_favorite_groups(&data);
        assert!(groups[0].paths.contains(&"精选集/a.png".to_owned()));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn batch_move_rejects_invalid_targets() {
        let base = temp_dir("invalid");
        let root = base.join("root");
        let data = base.join("data");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::create_dir_all(&data).unwrap();
        fs::write(root.join("sub/a.png"), b"a").unwrap();
        let paths = vec!["sub/a.png".to_owned()];
        assert!(batch_move(&root, &data, &paths, "../outside").is_err());
        assert!(batch_move(&root, &data, &paths, "bad<name").is_err());
        let outside = base.join("outside");
        assert!(batch_move(&root, &data, &paths, &outside.to_string_lossy()).is_err());
        let inside = root.join("abs-target");
        assert_eq!(
            batch_move(&root, &data, &paths, &inside.to_string_lossy()).unwrap(),
            1
        );
        assert!(root.join("abs-target/a.png").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn export_images_copies_and_moves_files() {
        let base = temp_dir("export");
        let root = base.join("root");
        let data = base.join("data");
        let target = base.join("exported");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::create_dir_all(&data).unwrap();
        fs::write(root.join("sub/a.png"), b"a").unwrap();
        fs::write(root.join("sub/b.png"), b"b").unwrap();
        let paths = vec![
            "sub/a.png".to_owned(),
            "sub/b.png".to_owned(),
            "missing.png".to_owned(),
        ];
        assert_eq!(
            export_images(&root, &paths, &target.to_string_lossy(), false).unwrap(),
            2
        );
        assert!(target.join("a.png").exists());
        assert!(target.join("b.png").exists());
        assert!(root.join("sub/a.png").exists());
        let moved_target = base.join("moved");
        assert_eq!(
            export_images(
                &root,
                &["sub/a.png".to_owned()],
                &moved_target.to_string_lossy(),
                true
            )
            .unwrap(),
            1
        );
        assert!(moved_target.join("a.png").exists());
        assert!(!root.join("sub/a.png").exists());
        assert!(export_images(&root, &paths, "  ", false).is_err());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn upload_images_copies_and_reports_errors() {
        let base = temp_dir("upload");
        let root = base.join("root");
        let output = root.join("output");
        let src_dir = base.join("src");
        fs::create_dir_all(&output).unwrap();
        fs::create_dir_all(&src_dir).unwrap();
        fs::write(src_dir.join("new.png"), b"png").unwrap();
        fs::write(src_dir.join("note.txt"), b"txt").unwrap();
        fs::write(output.join("new.png"), b"old").unwrap();
        let result = upload_images(
            &root,
            &output,
            &[
                src_dir.join("new.png"),
                src_dir.join("note.txt"),
                src_dir.join("missing.png"),
            ],
            "",
        )
        .unwrap();
        assert_eq!(result.count, 1);
        assert_eq!(result.errors.len(), 2);
        assert!(result.errors[0].contains("not an image file"));
        assert!(result.errors[1].contains("file not found"));
        assert_eq!(result.imported_rel_paths.len(), 1);
        assert!(result.imported_rel_paths[0].starts_with("output/new_"));
        let copied = output.join(result.imported_rel_paths[0].trim_start_matches("output/"));
        assert!(copied.exists());
        assert_eq!(fs::read(output.join("new.png")).unwrap(), b"old");
        let nested = upload_images(&root, &output, &[src_dir.join("new.png")], "imported").unwrap();
        assert_eq!(nested.count, 1);
        assert!(root.join("imported/new.png").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn organize_files_moves_root_images_by_date() {
        let base = temp_dir("organize");
        let output = base.join("output");
        fs::create_dir_all(output.join("existing")).unwrap();
        fs::write(output.join("loose.png"), b"png").unwrap();
        fs::write(output.join("ignore.txt"), b"txt").unwrap();
        fs::write(output.join("existing/nested.png"), b"png").unwrap();
        let now = Local::now();
        let year = now.format("%Y").to_string();
        let month = now.format("%m").to_string();
        let moved = organize_files(&output, "month").unwrap();
        assert_eq!(moved, 1);
        assert!(!output.join("loose.png").exists());
        assert!(output.join(&year).join(&month).join("loose.png").exists());
        assert!(output.join("ignore.txt").exists());
        assert!(output.join("existing/nested.png").exists());
        fs::write(output.join("yearly.png"), b"png").unwrap();
        let moved_year = organize_files(&output, "year").unwrap();
        assert_eq!(moved_year, 1);
        assert!(output.join(&year).join("yearly.png").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn relative_path_and_subfolders() {
        let base = temp_dir("paths");
        let root = base.join("root");
        fs::create_dir_all(root.join("sub/deep")).unwrap();
        fs::create_dir_all(root.join("other")).unwrap();
        fs::create_dir_all(root.join("node_modules")).unwrap();
        let rel = get_relative_path(&root, &root.join("sub").to_string_lossy()).unwrap();
        assert_eq!(rel, "sub");
        assert!(get_relative_path(&root, &base.join("outside").to_string_lossy()).is_err());
        let folders = get_sub_folders(&root, "").unwrap();
        assert_eq!(folders, vec!["other".to_owned(), "sub".to_owned()]);
        let nested = get_sub_folders(&root, "sub").unwrap();
        assert_eq!(nested, vec!["sub/deep".to_owned()]);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn batch_move_same_folder_counts_as_success() {
        let base = temp_dir("same");
        let root = base.join("root");
        let data = base.join("data");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::create_dir_all(&data).unwrap();
        fs::write(root.join("sub/a.png"), b"a").unwrap();
        let moved = batch_move(&root, &data, &["sub/a.png".into()], "sub").unwrap();
        assert_eq!(moved, 1);
        assert!(root.join("sub/a.png").exists());
        let _ = fs::remove_dir_all(&base);
    }
}
