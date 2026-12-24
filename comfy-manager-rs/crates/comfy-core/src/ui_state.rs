use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::store::{read_json, write_json_atomic};

pub const THEME_DARK: &str = "dark";
pub const THEME_LIGHT: &str = "light";

/// Rust-side UI preferences that Go kept in WebView `localStorage` (theme, etc.).
/// Stored in `data/ui-state.json`; unknown fields are preserved for forward compatibility.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct UiState {
    pub theme: String,
    pub stacking_enabled: bool,
    pub items_per_page: u32,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            theme: THEME_DARK.to_owned(),
            stacking_enabled: true,
            items_per_page: 50,
            extra: Map::new(),
        }
    }
}

pub fn normalize_items_per_page(value: u32) -> u32 {
    match value {
        25 | 50 | 100 | 200 => value,
        _ => 50,
    }
}

pub fn normalize_theme(value: &str) -> String {
    if value.trim().eq_ignore_ascii_case(THEME_LIGHT) {
        THEME_LIGHT.to_owned()
    } else {
        THEME_DARK.to_owned()
    }
}

pub fn ui_state_file(data_dir: &Path) -> PathBuf {
    data_dir.join("ui-state.json")
}

pub fn load_ui_state(data_dir: &Path) -> UiState {
    let mut state: UiState = read_json(&ui_state_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default();
    state.theme = normalize_theme(&state.theme);
    state.items_per_page = normalize_items_per_page(state.items_per_page);
    state
}

pub fn save_ui_state(data_dir: &Path, state: &UiState) -> Result<()> {
    write_json_atomic(&ui_state_file(data_dir), state)
}

pub fn load_theme_preference(data_dir: &Path) -> String {
    load_ui_state(data_dir).theme
}

pub fn save_theme_preference(data_dir: &Path, theme: &str) -> Result<()> {
    let mut state = load_ui_state(data_dir);
    state.theme = normalize_theme(theme);
    save_ui_state(data_dir, &state)
}

pub fn load_stacking_preference(data_dir: &Path) -> bool {
    load_ui_state(data_dir).stacking_enabled
}

pub fn save_stacking_preference(data_dir: &Path, enabled: bool) -> Result<()> {
    let mut state = load_ui_state(data_dir);
    state.stacking_enabled = enabled;
    save_ui_state(data_dir, &state)
}

pub fn load_items_per_page(data_dir: &Path) -> u32 {
    load_ui_state(data_dir).items_per_page
}

pub fn save_items_per_page(data_dir: &Path, value: u32) -> Result<()> {
    let mut state = load_ui_state(data_dir);
    state.items_per_page = normalize_items_per_page(value);
    save_ui_state(data_dir, &state)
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
            "comfy-ui-state-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn theme_preference_round_trip_preserves_extra_fields() {
        let dir = temp_dir("roundtrip");
        assert_eq!(load_theme_preference(&dir), THEME_DARK);

        let mut state = UiState {
            theme: THEME_LIGHT.to_owned(),
            ..Default::default()
        };
        state.extra.insert("currentPage".to_owned(), Value::from(3));
        save_ui_state(&dir, &state).unwrap();
        assert_eq!(load_theme_preference(&dir), THEME_LIGHT);

        save_theme_preference(&dir, "dark").unwrap();
        let loaded = load_ui_state(&dir);
        assert_eq!(loaded.theme, THEME_DARK);
        assert_eq!(loaded.extra.get("currentPage"), Some(&Value::from(3)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_theme_value_falls_back_to_dark() {
        assert_eq!(normalize_theme(""), THEME_DARK);
        assert_eq!(normalize_theme("sepia"), THEME_DARK);
        assert_eq!(normalize_theme(" Light "), THEME_LIGHT);
    }

    #[test]
    fn stacking_preference_defaults_true_and_round_trips() {
        let dir = temp_dir("stacking");
        assert!(load_stacking_preference(&dir));
        save_stacking_preference(&dir, false).unwrap();
        assert!(!load_stacking_preference(&dir));
        save_theme_preference(&dir, THEME_LIGHT).unwrap();
        assert!(!load_stacking_preference(&dir));
        save_stacking_preference(&dir, true).unwrap();
        assert!(load_stacking_preference(&dir));
        assert_eq!(load_theme_preference(&dir), THEME_LIGHT);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
