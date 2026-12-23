use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::store::{read_json, write_json_atomic};
use crate::types::Settings;

pub fn settings_file(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.json")
}

pub fn load_settings(data_dir: &Path) -> Settings {
    let mut settings: Settings = read_json(&settings_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default();
    if settings.trash_retention_days <= 0 {
        settings.trash_retention_days = crate::types::DEFAULT_TRASH_RETENTION_DAYS;
    }
    settings
}

pub fn save_settings(data_dir: &Path, settings: &Settings) -> Result<()> {
    write_json_atomic(&settings_file(data_dir), settings)
}
