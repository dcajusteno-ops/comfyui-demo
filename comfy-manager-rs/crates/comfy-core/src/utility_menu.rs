use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::settings::{load_settings, update_settings};

pub const UTILITY_MENU_CATALOG: &[&str] = &[
    "settings",
    "trash",
    "documentation",
    "statistics",
    "launcher",
    "prompt-assistant",
    "prompt-templates",
    "auto-rules",
    "compact-window",
    "always-on-top",
    "open-output",
    "switch-output",
    "custom-roots",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct UtilityMenuItem {
    pub id: String,
    pub visible: bool,
    #[serde(skip_serializing_if = "is_zero")]
    pub order: i32,
}

fn is_zero(value: &i32) -> bool {
    *value == 0
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct UtilityMenuState {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<UtilityMenuItem>,
}

pub fn default_utility_menu_state() -> UtilityMenuState {
    UtilityMenuState {
        items: UTILITY_MENU_CATALOG
            .iter()
            .enumerate()
            .map(|(index, id)| UtilityMenuItem {
                id: (*id).to_owned(),
                visible: true,
                order: index as i32 + 1,
            })
            .collect(),
    }
}

pub fn normalize_utility_menu_state(state: &UtilityMenuState) -> UtilityMenuState {
    let defaults = default_utility_menu_state();
    if state.items.is_empty() {
        return defaults;
    }
    let mut known: HashMap<String, UtilityMenuItem> = HashMap::new();
    for item in &state.items {
        let id = item.id.trim();
        if id.is_empty() {
            continue;
        }
        known.insert(
            id.to_owned(),
            UtilityMenuItem {
                id: id.to_owned(),
                visible: item.visible,
                order: item.order,
            },
        );
    }
    let mut items: Vec<UtilityMenuItem> = Vec::with_capacity(defaults.items.len());
    for (index, fallback) in defaults.items.iter().enumerate() {
        let mut item = known
            .get(&fallback.id)
            .cloned()
            .unwrap_or_else(|| fallback.clone());
        if item.order <= 0 {
            item.order = index as i32 + 1;
        }
        items.push(item);
    }
    items.sort_by(|left, right| {
        left.order
            .cmp(&right.order)
            .then_with(|| left.id.cmp(&right.id))
    });
    for (index, item) in items.iter_mut().enumerate() {
        item.order = index as i32 + 1;
    }
    UtilityMenuState { items }
}

pub fn load_utility_menu_settings(data_dir: &Path) -> UtilityMenuState {
    let settings = load_settings(data_dir);
    let Some(value) = settings.extra.get("utilityMenu") else {
        return default_utility_menu_state();
    };
    let parsed: UtilityMenuState = serde_json::from_value(value.clone()).unwrap_or_default();
    normalize_utility_menu_state(&parsed)
}

pub fn save_utility_menu_settings(
    data_dir: &Path,
    state: &UtilityMenuState,
) -> Result<UtilityMenuState> {
    let normalized = normalize_utility_menu_state(state);
    let value = serde_json::to_value(&normalized)?;
    update_settings(data_dir, |settings| {
        settings.extra.insert("utilityMenu".to_owned(), value);
    })?;
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        let dir = std::env::temp_dir().join(format!(
            "comfy-utility-menu-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn default_state_matches_go_catalog_order() {
        let state = default_utility_menu_state();
        assert_eq!(state.items.len(), UTILITY_MENU_CATALOG.len());
        assert_eq!(state.items[0].id, "settings");
        assert_eq!(state.items[5].id, "prompt-assistant");
        assert_eq!(state.items[6].id, "prompt-templates");
        assert!(state.items.iter().all(|item| item.visible));
        assert_eq!(state.items[12].order, 13);
    }

    #[test]
    fn normalize_fills_missing_ignores_unknown_and_renumbers() {
        let state = UtilityMenuState {
            items: vec![
                UtilityMenuItem {
                    id: "custom-roots".to_owned(),
                    visible: false,
                    order: 1,
                },
                UtilityMenuItem {
                    id: "unknown".to_owned(),
                    visible: true,
                    order: 2,
                },
                UtilityMenuItem {
                    id: "trash".to_owned(),
                    visible: false,
                    order: 0,
                },
            ],
        };
        let normalized = normalize_utility_menu_state(&state);
        assert_eq!(normalized.items.len(), UTILITY_MENU_CATALOG.len());
        assert_eq!(normalized.items[0].id, "custom-roots");
        assert!(!normalized.items[0].visible);
        assert_eq!(normalized.items[0].order, 1);
        assert_eq!(normalized.items[1].id, "settings");
        assert_eq!(normalized.items[1].order, 2);
        let trash = normalized
            .items
            .iter()
            .find(|item| item.id == "trash")
            .unwrap();
        assert!(!trash.visible);
        assert!(trash.order > 0);
        assert!(normalized.items.iter().all(|item| item.id != "unknown"));
        for (index, item) in normalized.items.iter().enumerate() {
            assert_eq!(item.order, index as i32 + 1);
        }
        let empty = normalize_utility_menu_state(&UtilityMenuState::default());
        assert_eq!(empty, default_utility_menu_state());
    }

    #[test]
    fn save_and_load_round_trip_preserves_other_settings() {
        let dir = temp_dir("roundtrip");
        let settings = crate::types::Settings {
            root_dir: "F:/demo/output".to_owned(),
            ..Default::default()
        };
        crate::settings::save_settings(&dir, &settings).unwrap();

        let mut state = default_utility_menu_state();
        state.items[1].visible = false;
        state.items.swap(1, 2);
        for (index, item) in state.items.iter_mut().enumerate() {
            item.order = index as i32 + 1;
        }
        let saved = save_utility_menu_settings(&dir, &state).unwrap();
        assert_eq!(saved.items[1].id, "documentation");
        assert_eq!(saved.items[2].id, "trash");
        assert!(!saved.items[2].visible);

        let loaded = load_utility_menu_settings(&dir);
        assert_eq!(loaded, saved);
        let raw = crate::settings::load_settings(&dir);
        assert_eq!(raw.root_dir, "F:/demo/output");
        assert!(raw.extra.contains_key("utilityMenu"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
