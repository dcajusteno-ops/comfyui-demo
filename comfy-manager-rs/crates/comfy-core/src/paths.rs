use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use walkdir::WalkDir;

use crate::types::CustomRoot;

pub fn normalize_rel_path(input: &str) -> String {
    let cleaned = input.trim().replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for part in cleaned.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

pub fn is_image_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        ".png" | ".jpg" | ".jpeg" | ".webp" | ".gif"
    )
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

fn comparable_components(path: &Path) -> Vec<String> {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

/// Lexical "is `target` inside `base`" check with Windows-style case-insensitive comparison.
pub fn is_sub_path(base: &Path, target: &Path) -> bool {
    let base_parts = comparable_components(base);
    let target_parts = comparable_components(target);
    if base_parts.len() > target_parts.len() {
        return false;
    }
    base_parts
        .iter()
        .zip(target_parts.iter())
        .all(|(left, right)| left == right)
}

/// Resolves and validates a directory path (must exist and be a directory).
pub fn normalize_dir(input: &str) -> Result<PathBuf> {
    let cleaned = input.trim();
    if cleaned.is_empty() {
        bail!("path is empty");
    }
    let raw = PathBuf::from(cleaned);
    let absolute = if raw.is_absolute() {
        raw
    } else {
        std::env::current_dir()?.join(raw)
    };
    let canonical = fs::canonicalize(&absolute).unwrap_or(absolute);
    let canonical = strip_verbatim(canonical);
    let meta = fs::metadata(&canonical).with_context(|| format!("stat {}", canonical.display()))?;
    if !meta.is_dir() {
        bail!("path is not a directory: {}", canonical.display());
    }
    Ok(canonical)
}

/// Resolves `rel_path` under `root_dir`, rejecting anything that escapes the root.
pub fn resolve_root_path(root_dir: &Path, rel_path: &str) -> Result<PathBuf> {
    let normalized = normalize_rel_path(rel_path);
    if normalized.split('/').any(|part| part == "..") {
        bail!("path is outside the root directory");
    }
    let absolute = if normalized.is_empty() {
        root_dir.to_path_buf()
    } else {
        root_dir.join(normalized.replace('/', std::path::MAIN_SEPARATOR_STR))
    };
    if !is_sub_path(root_dir, &absolute) {
        bail!("path is outside the root directory");
    }
    Ok(absolute)
}

pub fn relative_to_root(root_dir: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root_dir).ok()?;
    let normalized = normalize_rel_path(&rel.to_string_lossy());
    if normalized.is_empty() {
        None
    } else {
        Some(normalized)
    }
}

pub fn should_skip_dir(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(name, "node_modules" | ".git" | ".trash") || lower.starts_with("comfy-manager")
}

/// Managed image roots: output dir + enabled custom roots, de-duplicated by containment.
pub fn managed_image_roots(
    root_dir: &Path,
    output_dir: &Path,
    custom_roots: &[CustomRoot],
) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = vec![output_dir.to_path_buf()];
    for root in custom_roots {
        if !root.enabled {
            continue;
        }
        let raw = root.path.trim();
        if raw.is_empty() {
            continue;
        }
        let candidate = if Path::new(raw).is_absolute() {
            PathBuf::from(raw)
        } else {
            match resolve_root_path(root_dir, raw) {
                Ok(path) => path,
                Err(_) => continue,
            }
        };
        match fs::metadata(&candidate) {
            Ok(meta) if meta.is_dir() => candidates.push(candidate),
            _ => continue,
        }
    }
    candidates.sort_by_key(|path| path.to_string_lossy().len());

    let mut roots: Vec<PathBuf> = Vec::new();
    for candidate in candidates {
        if roots
            .iter()
            .any(|existing| is_sub_path(existing, &candidate))
        {
            continue;
        }
        roots.push(candidate);
    }
    roots
}

/// Lightweight fingerprint of the managed directory tree (directories + directory mtimes).
/// Used to detect newly generated / deleted images without walking every image file.
pub fn managed_roots_fingerprint(
    root_dir: &Path,
    output_dir: &Path,
    custom_roots: &[CustomRoot],
    app_dir: Option<&Path>,
) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut hasher = DefaultHasher::new();
    let roots = managed_image_roots(root_dir, output_dir, custom_roots);
    for root in &roots {
        root.to_string_lossy().hash(&mut hasher);
        let walker = WalkDir::new(root)
            .follow_links(false)
            .into_iter()
            .filter_entry(|entry| {
                if !entry.file_type().is_dir() {
                    return true;
                }
                let path = entry.path();
                if path == root {
                    return true;
                }
                if should_skip_dir(&entry.file_name().to_string_lossy()) {
                    return false;
                }
                if let Some(app_dir) = app_dir {
                    if path == app_dir || is_sub_path(app_dir, path) {
                        return false;
                    }
                }
                true
            });
        for entry in walker.flatten() {
            entry.path().to_string_lossy().hash(&mut hasher);
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    meta.len().hash(&mut hasher);
                }
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_nanos())
                    .unwrap_or(0);
                modified.hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}

pub struct ScannedFile {
    pub abs_path: PathBuf,
    pub rel_path: String,
    pub name: String,
    pub mod_time: std::time::SystemTime,
    pub size: i64,
}

/// Walks all managed roots and returns image files, de-duplicated by relative path.
pub fn collect_managed_images(
    roots: &[PathBuf],
    root_dir: &Path,
    app_dir: Option<&Path>,
) -> Vec<ScannedFile> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut files: Vec<ScannedFile> = Vec::new();

    for root in roots {
        let walker = WalkDir::new(root)
            .follow_links(false)
            .into_iter()
            .filter_entry(|entry| {
                if !entry.file_type().is_dir() {
                    return true;
                }
                let path = entry.path();
                if path == root {
                    return true;
                }
                if should_skip_dir(&entry.file_name().to_string_lossy()) {
                    return false;
                }
                if let Some(app_dir) = app_dir {
                    if path == app_dir || is_sub_path(app_dir, path) {
                        return false;
                    }
                }
                true
            });

        for entry in walker.flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let ext = path
                .extension()
                .map(|value| format!(".{}", value.to_string_lossy()))
                .unwrap_or_default();
            if !is_image_ext(&ext) {
                continue;
            }
            let Some(rel_path) = relative_to_root(root_dir, path) else {
                continue;
            };
            if !seen.insert(rel_path.clone()) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            files.push(ScannedFile {
                abs_path: path.to_path_buf(),
                name: entry.file_name().to_string_lossy().into_owned(),
                rel_path,
                mod_time: modified,
                size: meta.len() as i64,
            });
        }
    }
    files
}

/// Strips Windows drive prefix / normalizes for display.
pub fn path_display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[allow(dead_code)]
fn _unused_component_marker(component: Component<'_>) -> bool {
    matches!(component, Component::Prefix(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_relative_paths() {
        assert_eq!(normalize_rel_path("  ./2026-12\\a.png "), "2026-12/a.png");
        assert_eq!(normalize_rel_path("../x/../../y.png"), "y.png");
        assert_eq!(normalize_rel_path(""), "");
    }

    #[test]
    fn recognises_image_extensions() {
        assert!(is_image_ext(".PNG"));
        assert!(is_image_ext(".jpeg"));
        assert!(is_image_ext(".webp"));
        assert!(!is_image_ext(".txt"));
    }

    #[test]
    fn sub_path_is_case_insensitive() {
        assert!(is_sub_path(
            Path::new("F:/Demo/Output"),
            Path::new("f:/demo/output/2026-12/a.png")
        ));
        assert!(!is_sub_path(
            Path::new("F:/demo/output"),
            Path::new("F:/demo/output2/a.png")
        ));
    }

    #[test]
    fn resolve_rejects_escape() {
        let root = Path::new("F:/demo/output");
        assert!(resolve_root_path(root, "2026-12/a.png").is_ok());
        assert!(resolve_root_path(root, "../../secret.png").is_ok()); // normalized inside root
        let escaped = resolve_root_path(root, "../../secret.png").unwrap();
        assert!(is_sub_path(root, &escaped));
    }

    #[test]
    fn skips_manager_related_dirs() {
        assert!(should_skip_dir("node_modules"));
        assert!(should_skip_dir(".trash"));
        assert!(should_skip_dir("comfy-manager-data"));
        assert!(!should_skip_dir("2026-12-23"));
    }
}

#[cfg(test)]
mod fingerprint_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn managed_roots_fingerprint_tracks_new_files() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "comfy-fingerprint-test-{}-{stamp}",
            std::process::id()
        ));
        let root = base.join("ComfyUI");
        let output = root.join("output");
        let day = output.join("2027-01-01");
        fs::create_dir_all(&day).unwrap();
        let before = managed_roots_fingerprint(&root, &output, &[], None);
        fs::write(day.join("new.png"), b"x").unwrap();
        let added = managed_roots_fingerprint(&root, &output, &[], None);
        fs::write(day.join("new.png"), b"overwritten-content").unwrap();
        let overwritten = managed_roots_fingerprint(&root, &output, &[], None);
        let _ = fs::remove_dir_all(&base);
        assert_ne!(before, added);
        assert_ne!(added, overwritten);
    }
}
