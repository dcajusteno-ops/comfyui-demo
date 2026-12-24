use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::settings::{load_settings, update_settings};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortcutBinding {
    pub action: String,
    pub accelerator: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortcutSettings {
    pub enabled: bool,
    pub bindings: Vec<ShortcutBinding>,
}

impl Default for ShortcutSettings {
    fn default() -> Self {
        default_shortcut_settings()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutAction {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub default_accelerator: &'static str,
}

pub const SHORTCUT_ACTIONS: &[ShortcutAction] = &[
    ShortcutAction {
        id: "switch_dashboard",
        label: "切换到总览",
        description: "快速进入工作台总览页面。",
        default_accelerator: "Ctrl+Shift+F1",
    },
    ShortcutAction {
        id: "switch_gallery",
        label: "切换到图库",
        description: "快速回到默认目录图库。",
        default_accelerator: "Ctrl+Shift+F2",
    },
    ShortcutAction {
        id: "switch_favorites",
        label: "切换到收藏",
        description: "快速打开收藏夹视图。",
        default_accelerator: "Ctrl+Shift+F3",
    },
    ShortcutAction {
        id: "switch_documentation",
        label: "切换到文档",
        description: "快速打开内置使用文档。",
        default_accelerator: "Ctrl+Shift+F4",
    },
    ShortcutAction {
        id: "refresh_images",
        label: "刷新图库",
        description: "立即重新加载图片和元数据。",
        default_accelerator: "Ctrl+Shift+F5",
    },
    ShortcutAction {
        id: "toggle_sidebar",
        label: "切换侧边栏",
        description: "折叠或展开左侧导航栏。",
        default_accelerator: "Ctrl+Shift+F6",
    },
    ShortcutAction {
        id: "toggle_selection_mode",
        label: "切换批量模式",
        description: "进入或退出批量选择模式。",
        default_accelerator: "Ctrl+Shift+F7",
    },
    ShortcutAction {
        id: "switch_auto_rules",
        label: "切换到自动规则",
        description: "快速打开自动规则引擎页面。",
        default_accelerator: "Ctrl+Shift+F8",
    },
    ShortcutAction {
        id: "switch_date_workbench",
        label: "切换到日期产出",
        description: "快速打开日期产出工作台。",
        default_accelerator: "Ctrl+Shift+F9",
    },
];

pub fn shortcut_action(id: &str) -> Option<&'static ShortcutAction> {
    SHORTCUT_ACTIONS.iter().find(|action| action.id == id)
}

pub fn default_shortcut_settings() -> ShortcutSettings {
    ShortcutSettings {
        enabled: true,
        bindings: SHORTCUT_ACTIONS
            .iter()
            .map(|action| ShortcutBinding {
                action: action.id.to_owned(),
                accelerator: normalize_accelerator(action.default_accelerator),
            })
            .collect(),
    }
}

fn legacy_shortcut_defaults(action_id: &str) -> &'static [&'static str] {
    match action_id {
        "switch_dashboard" => &["Ctrl+Alt+1"],
        "switch_gallery" => &["Ctrl+Alt+2"],
        "switch_favorites" => &["Ctrl+Alt+3"],
        "switch_documentation" => &["Ctrl+Alt+4"],
        "refresh_images" => &["Ctrl+Alt+R", "Ctrl+Alt+F5"],
        "toggle_sidebar" => &["Ctrl+Alt+B"],
        "toggle_selection_mode" => &["Ctrl+Alt+M"],
        _ => &[],
    }
}

pub fn normalize_accelerator(accelerator: &str) -> String {
    let mut has_ctrl = false;
    let mut has_alt = false;
    let mut has_shift = false;
    let mut has_win = false;
    let mut key = String::new();
    for part in accelerator.trim().split('+') {
        let token = part.trim();
        if token.is_empty() {
            continue;
        }
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => has_ctrl = true,
            "alt" => has_alt = true,
            "shift" => has_shift = true,
            "win" | "meta" | "cmd" | "super" => has_win = true,
            _ => key = token.to_ascii_uppercase(),
        }
    }
    let mut parts: Vec<&str> = Vec::with_capacity(5);
    if has_ctrl {
        parts.push("Ctrl");
    }
    if has_alt {
        parts.push("Alt");
    }
    if has_shift {
        parts.push("Shift");
    }
    if has_win {
        parts.push("Win");
    }
    if !key.is_empty() {
        parts.push(&key);
    }
    parts.join("+")
}

pub fn migrate_legacy_shortcut_accelerator(action_id: &str, accelerator: &str) -> String {
    let normalized = normalize_accelerator(accelerator);
    let Some(action) = shortcut_action(action_id) else {
        return normalized;
    };
    for legacy in legacy_shortcut_defaults(action_id) {
        if normalized == normalize_accelerator(legacy) {
            return normalize_accelerator(action.default_accelerator);
        }
    }
    normalized
}

pub fn normalize_shortcut_settings(settings: &ShortcutSettings) -> ShortcutSettings {
    if settings.bindings.is_empty() {
        return default_shortcut_settings();
    }
    let mut custom: HashMap<String, String> = HashMap::new();
    for binding in &settings.bindings {
        let action_id = binding.action.trim();
        if action_id.is_empty() || shortcut_action(action_id).is_none() {
            continue;
        }
        custom.insert(
            action_id.to_owned(),
            migrate_legacy_shortcut_accelerator(action_id, &binding.accelerator),
        );
    }
    let bindings = SHORTCUT_ACTIONS
        .iter()
        .map(|action| ShortcutBinding {
            action: action.id.to_owned(),
            accelerator: custom
                .get(action.id)
                .cloned()
                .unwrap_or_else(|| normalize_accelerator(action.default_accelerator)),
        })
        .collect();
    ShortcutSettings {
        enabled: settings.enabled,
        bindings,
    }
}

pub fn validate_shortcut_bindings(settings: &ShortcutSettings) -> Result<()> {
    let mut seen_actions: HashSet<String> = HashSet::new();
    let mut seen_accelerators: HashMap<String, String> = HashMap::new();
    for binding in &settings.bindings {
        let action_id = binding.action.trim();
        if action_id.is_empty() {
            anyhow::bail!("快捷键动作不能为空");
        }
        let Some(action) = shortcut_action(action_id) else {
            anyhow::bail!("未知的快捷键动作：{action_id}");
        };
        if !seen_actions.insert(action_id.to_owned()) {
            anyhow::bail!("重复的快捷键动作：{action_id}");
        }
        let accelerator = normalize_accelerator(&binding.accelerator);
        if accelerator.is_empty() {
            continue;
        }
        if let Some(owner) = seen_accelerators.get(&accelerator) {
            let owner_label = shortcut_action(owner)
                .map(|item| item.label)
                .unwrap_or(owner);
            anyhow::bail!(
                "{owner_label} 与 {} 使用了相同的快捷键 {accelerator}",
                action.label
            );
        }
        seen_accelerators.insert(accelerator, action_id.to_owned());
    }
    for action in SHORTCUT_ACTIONS {
        if !seen_actions.contains(action.id) {
            anyhow::bail!("缺少快捷键动作：{}", action.label);
        }
    }
    Ok(())
}

pub fn duplicate_accelerators(bindings: &[ShortcutBinding]) -> HashSet<String> {
    let mut owners: HashMap<String, &str> = HashMap::new();
    let mut duplicates: HashSet<String> = HashSet::new();
    for binding in bindings {
        let accelerator = normalize_accelerator(&binding.accelerator);
        if accelerator.is_empty() {
            continue;
        }
        match owners.entry(accelerator.clone()) {
            Entry::Occupied(_) => {
                duplicates.insert(accelerator);
            }
            Entry::Vacant(slot) => {
                slot.insert(binding.action.as_str());
            }
        }
    }
    duplicates
}

pub fn format_shortcut_label(accelerator: &str) -> String {
    let normalized = normalize_accelerator(accelerator);
    if normalized.is_empty() {
        "未设置".to_owned()
    } else {
        normalized
    }
}

pub fn load_shortcut_settings(data_dir: &Path) -> ShortcutSettings {
    let settings = load_settings(data_dir);
    let Some(value) = settings.extra.get("shortcutSettings") else {
        return default_shortcut_settings();
    };
    let parsed: ShortcutSettings = serde_json::from_value(value.clone()).unwrap_or_default();
    normalize_shortcut_settings(&parsed)
}

pub fn save_shortcut_settings(
    data_dir: &Path,
    input: &ShortcutSettings,
) -> Result<ShortcutSettings> {
    let normalized = normalize_shortcut_settings(input);
    validate_shortcut_bindings(&normalized)?;
    let value = serde_json::to_value(&normalized)?;
    update_settings(data_dir, |settings| {
        settings.extra.insert("shortcutSettings".to_owned(), value);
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
            "comfy-shortcuts-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn normalize_accelerator_orders_modifiers_and_uppercases_key() {
        assert_eq!(normalize_accelerator("shift+ctrl+f1"), "Ctrl+Shift+F1");
        assert_eq!(normalize_accelerator("control + alt + r"), "Ctrl+Alt+R");
        assert_eq!(normalize_accelerator("meta+shift+a"), "Shift+Win+A");
        assert_eq!(normalize_accelerator(""), "");
        assert_eq!(normalize_accelerator("ctrl+a+b"), "Ctrl+B");
    }

    #[test]
    fn default_settings_cover_all_actions() {
        let settings = default_shortcut_settings();
        assert!(settings.enabled);
        assert_eq!(settings.bindings.len(), SHORTCUT_ACTIONS.len());
        assert_eq!(settings.bindings[0].action, "switch_dashboard");
        assert_eq!(settings.bindings[0].accelerator, "Ctrl+Shift+F1");
        assert_eq!(settings.bindings[8].action, "switch_date_workbench");
        assert_eq!(settings.bindings[8].accelerator, "Ctrl+Shift+F9");
    }

    #[test]
    fn normalize_fills_missing_actions_and_migrates_legacy_defaults() {
        let input = ShortcutSettings {
            enabled: false,
            bindings: vec![
                ShortcutBinding {
                    action: "switch_dashboard".to_owned(),
                    accelerator: "ctrl+alt+1".to_owned(),
                },
                ShortcutBinding {
                    action: "refresh_images".to_owned(),
                    accelerator: "Ctrl+Alt+R".to_owned(),
                },
                ShortcutBinding {
                    action: "toggle_sidebar".to_owned(),
                    accelerator: "ctrl+alt+b".to_owned(),
                },
                ShortcutBinding {
                    action: "unknown_action".to_owned(),
                    accelerator: "Ctrl+Shift+Z".to_owned(),
                },
            ],
        };
        let normalized = normalize_shortcut_settings(&input);
        assert!(!normalized.enabled);
        assert_eq!(normalized.bindings.len(), SHORTCUT_ACTIONS.len());
        let map: HashMap<_, _> = normalized
            .bindings
            .iter()
            .map(|binding| (binding.action.as_str(), binding.accelerator.as_str()))
            .collect();
        assert_eq!(map["switch_dashboard"], "Ctrl+Shift+F1");
        assert_eq!(map["refresh_images"], "Ctrl+Shift+F5");
        assert_eq!(map["toggle_sidebar"], "Ctrl+Shift+F6");
        assert_eq!(map["switch_gallery"], "Ctrl+Shift+F2");

        let empty = normalize_shortcut_settings(&ShortcutSettings {
            enabled: false,
            bindings: Vec::new(),
        });
        assert!(empty.enabled);
        assert_eq!(empty.bindings.len(), SHORTCUT_ACTIONS.len());
    }

    #[test]
    fn validation_rejects_duplicates_missing_and_unknown_actions() {
        let mut duplicate = default_shortcut_settings();
        duplicate.bindings[1].accelerator = duplicate.bindings[0].accelerator.clone();
        let error = validate_shortcut_bindings(&duplicate).unwrap_err();
        assert!(error.to_string().contains("相同的快捷键"));

        let mut missing = default_shortcut_settings();
        missing.bindings.pop();
        let error = validate_shortcut_bindings(&missing).unwrap_err();
        assert!(error.to_string().contains("缺少快捷键动作"));

        let unknown = ShortcutSettings {
            enabled: true,
            bindings: vec![ShortcutBinding {
                action: "nope".to_owned(),
                accelerator: "Ctrl+Shift+F1".to_owned(),
            }],
        };
        let error = validate_shortcut_bindings(&unknown).unwrap_err();
        assert!(error.to_string().contains("未知的快捷键动作"));

        let mut cleared = default_shortcut_settings();
        for binding in &mut cleared.bindings {
            binding.accelerator.clear();
        }
        validate_shortcut_bindings(&cleared).unwrap();
        assert!(duplicate_accelerators(&cleared.bindings).is_empty());
        assert!(duplicate_accelerators(&duplicate.bindings).contains("Ctrl+Shift+F1"));
    }

    #[test]
    fn save_and_load_round_trip_preserves_other_settings() {
        let dir = temp_dir("roundtrip");
        let settings = crate::types::Settings {
            root_dir: "F:/demo/output".to_owned(),
            ..Default::default()
        };
        crate::settings::save_settings(&dir, &settings).unwrap();

        let mut input = default_shortcut_settings();
        input.enabled = false;
        input.bindings[0].accelerator = "Ctrl+Alt+9".to_owned();
        let saved = save_shortcut_settings(&dir, &input).unwrap();
        assert!(!saved.enabled);
        assert_eq!(saved.bindings[0].accelerator, "Ctrl+Alt+9");

        let loaded = load_shortcut_settings(&dir);
        assert_eq!(loaded, saved);
        let raw = crate::settings::load_settings(&dir);
        assert_eq!(raw.root_dir, "F:/demo/output");
        assert!(raw.extra.contains_key("shortcutSettings"));

        let mut invalid = saved.clone();
        invalid.bindings[1].accelerator = saved.bindings[0].accelerator.clone();
        assert!(save_shortcut_settings(&dir, &invalid).is_err());
        assert_eq!(load_shortcut_settings(&dir), saved);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
