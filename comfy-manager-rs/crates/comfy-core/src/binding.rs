use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::paths::{is_sub_path, normalize_dir, relative_to_root};
use crate::settings::{load_settings, save_settings};
use crate::types::{DirectoryBinding, Settings, PATH_VERSION_ROOT_RELATIVE};

/// Computes the binding currently described by persisted settings.
pub fn binding_from_settings(settings: &Settings) -> DirectoryBinding {
    if !settings.output_configured {
        return DirectoryBinding::default();
    }
    let root = settings.root_dir.trim();
    let output = settings.output_dir.trim();
    if root.is_empty() || output.is_empty() {
        return DirectoryBinding::default();
    }
    let root_path = Path::new(root);
    let output_path = Path::new(output);
    let output_rel_path = relative_to_root(root_path, output_path).unwrap_or_default();
    DirectoryBinding {
        root_dir: root.to_owned(),
        output_dir: output.to_owned(),
        output_rel_path,
        configured: true,
    }
}

/// Validates a root/output pair the same way the Go backend does: both must exist and the output
/// directory must live inside (or equal) the root directory.
pub fn validate_directory_binding(root_dir: &str, output_dir: &str) -> Result<(PathBuf, PathBuf)> {
    let normalized_root = normalize_dir(root_dir)?;
    let normalized_output = normalize_dir(output_dir)?;
    if !is_sub_path(&normalized_root, &normalized_output) {
        bail!("output directory must be inside the root directory");
    }
    Ok((normalized_root, normalized_output))
}

pub fn binding_from_dirs(root: &Path, output: &Path) -> DirectoryBinding {
    DirectoryBinding {
        root_dir: root.to_string_lossy().into_owned(),
        output_dir: output.to_string_lossy().into_owned(),
        output_rel_path: relative_to_root(root, output).unwrap_or_default(),
        configured: true,
    }
}

/// Persists an explicit root + output binding.
pub fn save_directory_binding(
    data_dir: &Path,
    root_dir: &str,
    output_dir: &str,
) -> Result<DirectoryBinding> {
    let (next_root, next_output) = validate_directory_binding(root_dir, output_dir)?;
    let mut settings = load_settings(data_dir);
    settings.root_dir = next_root.to_string_lossy().into_owned();
    settings.output_dir = next_output.to_string_lossy().into_owned();
    settings.output_configured = true;
    settings.path_version = PATH_VERSION_ROOT_RELATIVE;
    if settings.trash_retention_days <= 0 {
        settings.trash_retention_days = crate::types::DEFAULT_TRASH_RETENTION_DAYS;
    }
    save_settings(data_dir, &settings)?;
    Ok(binding_from_dirs(&next_root, &next_output))
}

/// Persists an output directory, using its parent as root (mirrors Go `SaveOutputDirectory`).
pub fn save_output_directory(data_dir: &Path, output_dir: &str) -> Result<DirectoryBinding> {
    let normalized_output = normalize_dir(output_dir)?;
    let Some(root) = normalized_output.parent() else {
        bail!("output directory has no parent directory");
    };
    let root = root.to_path_buf();
    save_directory_binding(
        data_dir,
        &root.to_string_lossy(),
        &normalized_output.to_string_lossy(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn save_output_directory_derives_root_and_persists() {
        let base = std::env::temp_dir().join(format!("comfy-binding-test-{}", std::process::id()));
        let output = base.join("output");
        fs::create_dir_all(&output).unwrap();
        let data_dir = base.join("data");
        fs::create_dir_all(&data_dir).unwrap();

        let binding = save_output_directory(&data_dir, &output.to_string_lossy()).unwrap();
        assert!(binding.configured);
        assert_eq!(binding.output_rel_path, "output");

        let settings = load_settings(&data_dir);
        assert!(settings.output_configured);
        assert_eq!(settings.path_version, 2);
        assert_eq!(PathBuf::from(&settings.root_dir), base);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rejects_relative_output_outside_root() {
        let base = std::env::temp_dir().join(format!("comfy-binding-bad-{}", std::process::id()));
        let root = base.join("root");
        let output = base.join("other");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&output).unwrap();
        assert!(
            validate_directory_binding(&root.to_string_lossy(), &output.to_string_lossy()).is_err()
        );
        let _ = fs::remove_dir_all(&base);
    }
}
