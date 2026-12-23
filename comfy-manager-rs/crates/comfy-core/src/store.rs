use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use serde::Serialize;

/// Reads and parses a JSON file. Returns `Ok(None)` when the file does not exist.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    if bytes.iter().all(|byte| byte.is_ascii_whitespace()) {
        return Ok(None);
    }
    let value =
        serde_json::from_slice(bytes).with_context(|| format!("parse {}", path.display()))?;
    Ok(Some(value))
}

/// Atomically writes JSON via temp file + rename (same strategy as the Go backend).
pub fn write_json_atomic<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    let data = serde_json::to_vec(value).context("serialize json")?;
    let temp = temp_sibling(path);
    {
        let mut file = File::create(&temp).with_context(|| format!("create {}", temp.display()))?;
        file.write_all(&data)?;
        file.sync_all()?;
    }
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(error).with_context(|| format!("rename {}", path.display()));
    }
    Ok(())
}

fn temp_sibling(path: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let mut name = path
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    name.push(format!(".{}.{}.tmp", std::process::id(), nanos));
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_round_trips_and_replaces_existing_file() {
        let dir = std::env::temp_dir().join(format!("comfy-store-test-{}", std::process::id()));
        let path = dir.join("settings.json");
        let first = crate::types::Settings {
            root_dir: "F:/demo/output".to_owned(),
            ..Default::default()
        };
        write_json_atomic(&path, &first).unwrap();
        let loaded: crate::types::Settings = read_json(&path).unwrap().unwrap();
        assert_eq!(loaded.root_dir, "F:/demo/output");

        let mut second = first.clone();
        second.root_dir = "F:/demo/output2".to_owned();
        write_json_atomic(&path, &second).unwrap();
        let loaded: crate::types::Settings = read_json(&path).unwrap().unwrap();
        assert_eq!(loaded.root_dir, "F:/demo/output2");
        assert_eq!(loaded.trash_retention_days, 30);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_is_none() {
        let value: Option<crate::types::Settings> =
            read_json(Path::new("definitely-missing-comfy-file.json")).unwrap();
        assert!(value.is_none());
    }
}
