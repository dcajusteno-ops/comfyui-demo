use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Result};

use crate::auto_rules::move_managed_image_to_folder;
use crate::paths::{is_sub_path, normalize_rel_path, relative_to_root, resolve_root_path};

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
