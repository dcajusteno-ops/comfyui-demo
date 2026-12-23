use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;

use crate::paths::normalize_rel_path;
use crate::store::{read_json, write_json_atomic};
use crate::types::{
    CustomRoot, CustomRootsStore, FavoriteGroup, FavoriteGroupsStore, ImageNotesMap, ImageTagsMap,
    PromptLibraryEntry, Tag, DEFAULT_FAVORITE_GROUP_ID, DEFAULT_FAVORITE_GROUP_NAME,
};

pub const BUILTIN_DATE_ARCHIVE_ROOT_ID: &str = "builtin-date-archive";

// ---------------------------------------------------------------------------
// Favorites
// ---------------------------------------------------------------------------

pub fn default_favorite_group() -> FavoriteGroup {
    FavoriteGroup {
        id: DEFAULT_FAVORITE_GROUP_ID.to_owned(),
        name: DEFAULT_FAVORITE_GROUP_NAME.to_owned(),
        paths: Vec::new(),
    }
}

fn unique_non_empty(values: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_owned()) {
            out.push(trimmed.to_owned());
        }
    }
    out
}

fn generated_id(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    format!("{prefix}-{:x}-{:x}", nanos, std::process::id())
}

pub fn normalize_favorite_groups(groups: Vec<FavoriteGroup>) -> Vec<FavoriteGroup> {
    if groups.is_empty() {
        return vec![default_favorite_group()];
    }
    let mut normalized: Vec<FavoriteGroup> = Vec::with_capacity(groups.len() + 1);
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut has_default = false;

    for group in groups {
        let mut id = group.id.trim().to_owned();
        if id.is_empty() || !seen_ids.insert(id.clone()) {
            id = generated_id("fav");
            seen_ids.insert(id.clone());
        }
        let mut name = group.name.trim().to_owned();
        if name.is_empty() {
            name = if id == DEFAULT_FAVORITE_GROUP_ID {
                DEFAULT_FAVORITE_GROUP_NAME.to_owned()
            } else {
                "Untitled Group".to_owned()
            };
        }
        let paths: Vec<String> = group
            .paths
            .into_iter()
            .map(|path| normalize_rel_path(&path))
            .filter(|path| !path.is_empty())
            .collect();
        if id == DEFAULT_FAVORITE_GROUP_ID {
            has_default = true;
        }
        normalized.push(FavoriteGroup {
            id,
            name,
            paths: unique_non_empty(paths),
        });
    }

    if !has_default {
        normalized.insert(0, default_favorite_group());
    }
    normalized.sort_by(|left, right| {
        match (
            left.id == DEFAULT_FAVORITE_GROUP_ID,
            right.id == DEFAULT_FAVORITE_GROUP_ID,
        ) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => left.name.cmp(&right.name),
        }
    });
    normalized
}

pub fn collect_favorite_paths(groups: &[FavoriteGroup]) -> Vec<String> {
    unique_non_empty(
        groups
            .iter()
            .flat_map(|group| group.paths.iter().cloned())
            .collect::<Vec<_>>(),
    )
}

pub fn favorites_file(data_dir: &Path) -> PathBuf {
    data_dir.join("favorites.json")
}

pub fn load_favorite_groups(data_dir: &Path) -> Vec<FavoriteGroup> {
    let path = favorites_file(data_dir);
    let Ok(Some(value)) = read_json::<serde_json::Value>(&path) else {
        return vec![default_favorite_group()];
    };
    if let Some(groups) = value.get("groups").and_then(|groups| groups.as_array()) {
        if !groups.is_empty() {
            let parsed: Vec<FavoriteGroup> = groups
                .iter()
                .filter_map(|group| serde_json::from_value(group.clone()).ok())
                .collect();
            if !parsed.is_empty() {
                return normalize_favorite_groups(parsed);
            }
        }
    }
    if let Some(paths) = value.as_array() {
        let legacy: Vec<String> = paths
            .iter()
            .filter_map(|path| path.as_str().map(ToOwned::to_owned))
            .collect();
        if !legacy.is_empty() {
            return vec![FavoriteGroup {
                id: DEFAULT_FAVORITE_GROUP_ID.to_owned(),
                name: DEFAULT_FAVORITE_GROUP_NAME.to_owned(),
                paths: unique_non_empty(
                    legacy
                        .into_iter()
                        .map(|path| normalize_rel_path(&path))
                        .filter(|path| !path.is_empty()),
                ),
            }];
        }
    }
    vec![default_favorite_group()]
}

pub fn save_favorite_groups(data_dir: &Path, groups: Vec<FavoriteGroup>) -> Result<()> {
    let store = FavoriteGroupsStore {
        groups: normalize_favorite_groups(groups),
    };
    write_json_atomic(&favorites_file(data_dir), &store)
}

// ---------------------------------------------------------------------------
// Tags / image tags / notes
// ---------------------------------------------------------------------------

pub fn tags_file(data_dir: &Path) -> PathBuf {
    data_dir.join("tags.json")
}

pub fn image_tags_file(data_dir: &Path) -> PathBuf {
    data_dir.join("image-tags.json")
}

pub fn image_notes_file(data_dir: &Path) -> PathBuf {
    data_dir.join("image-notes.json")
}

pub fn load_tags(data_dir: &Path) -> Vec<Tag> {
    read_json::<Vec<Tag>>(&tags_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub fn load_image_tags(data_dir: &Path) -> ImageTagsMap {
    let raw: ImageTagsMap = read_json(&image_tags_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut normalized: ImageTagsMap = BTreeMap::new();
    for (rel_path, tag_ids) in raw {
        let next = normalize_rel_path(&rel_path);
        if next.is_empty() {
            continue;
        }
        let merged = normalized.entry(next).or_default();
        merged.extend(unique_non_empty(tag_ids));
    }
    normalized
}

pub fn load_image_notes(data_dir: &Path) -> ImageNotesMap {
    let raw: ImageNotesMap = read_json(&image_notes_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut normalized: ImageNotesMap = BTreeMap::new();
    for (rel_path, note) in raw {
        let next = normalize_rel_path(&rel_path);
        if next.is_empty() || note.trim().is_empty() {
            continue;
        }
        normalized.entry(next).or_insert(note);
    }
    normalized
}

// ---------------------------------------------------------------------------
// Custom roots
// ---------------------------------------------------------------------------

pub fn custom_roots_file(data_dir: &Path) -> PathBuf {
    data_dir.join("custom-roots.json")
}

pub fn default_date_archive_custom_root() -> CustomRoot {
    CustomRoot {
        id: BUILTIN_DATE_ARCHIVE_ROOT_ID.to_owned(),
        name: "日期归档目录".to_owned(),
        path: "日期归档".to_owned(),
        icon: "Calendar".to_owned(),
        order: 0,
        pinned: false,
        enabled: true,
        locked: true,
        is_builtin: true,
    }
}

fn normalize_root_display_name(path_value: &str, display_name: &str) -> String {
    let name = display_name.trim();
    if !name.is_empty() && !name.contains('\u{fffd}') && !name.contains('?') {
        return name.to_owned();
    }
    let normalized = normalize_rel_path(path_value);
    normalized.rsplit('/').next().unwrap_or_default().to_owned()
}

pub fn normalize_custom_roots(roots: Vec<CustomRoot>, preserve_enabled: bool) -> Vec<CustomRoot> {
    let mut builtin = default_date_archive_custom_root();
    let mut builtin_enabled = builtin.enabled;
    let mut builtin_order = 1;
    let mut builtin_pinned = builtin.pinned;
    let mut all_roots: Vec<CustomRoot> = Vec::with_capacity(roots.len() + 1);
    let mut seen_paths: HashSet<String> = HashSet::new();

    for root in roots {
        let path_value = normalize_rel_path(&root.path);
        if path_value.is_empty() {
            continue;
        }
        if root.id == BUILTIN_DATE_ARCHIVE_ROOT_ID || path_value == builtin.path {
            if preserve_enabled {
                builtin_enabled = root.enabled;
            }
            if root.order > 0 {
                builtin_order = root.order;
            }
            builtin_pinned = root.pinned;
            continue;
        }
        if !seen_paths.insert(path_value.clone()) {
            continue;
        }
        let enabled = if preserve_enabled { root.enabled } else { true };
        all_roots.push(CustomRoot {
            id: root.id.trim().to_owned(),
            name: normalize_root_display_name(&path_value, &root.name),
            path: path_value,
            icon: root.icon.trim().to_owned(),
            order: root.order,
            pinned: root.pinned,
            enabled,
            locked: false,
            is_builtin: false,
        });
    }

    builtin.enabled = builtin_enabled;
    builtin.order = builtin_order;
    builtin.pinned = builtin_pinned;
    all_roots.push(builtin);

    let mut indexed: Vec<(usize, CustomRoot)> = all_roots.into_iter().enumerate().collect();
    indexed.sort_by(|(left_index, left), (right_index, right)| {
        if left.pinned != right.pinned {
            return right.pinned.cmp(&left.pinned);
        }
        let left_order = if left.order <= 0 {
            1_000_000 + *left_index as i32
        } else {
            left.order
        };
        let right_order = if right.order <= 0 {
            1_000_000 + *right_index as i32
        } else {
            right.order
        };
        if left_order != right_order {
            return left_order.cmp(&right_order);
        }
        left.name.cmp(&right.name)
    });
    let mut result: Vec<CustomRoot> = indexed.into_iter().map(|(_, root)| root).collect();
    for (index, root) in result.iter_mut().enumerate() {
        if root.id.trim().is_empty() {
            root.id = generated_id("root");
        }
        if root.icon.trim().is_empty() {
            root.icon = "FolderSymlink".to_owned();
        }
        root.order = index as i32 + 1;
    }
    result
}

pub fn load_custom_roots(data_dir: &Path) -> Vec<CustomRoot> {
    let path = custom_roots_file(data_dir);
    match read_json::<CustomRootsStore>(&path) {
        Ok(Some(store)) => normalize_custom_roots(store.roots, true),
        _ => normalize_custom_roots(Vec::new(), true),
    }
}

#[allow(dead_code)]
pub fn save_custom_roots(data_dir: &Path, roots: Vec<CustomRoot>) -> Result<()> {
    let store = CustomRootsStore {
        version: 2,
        roots: normalize_custom_roots(roots, true),
    };
    write_json_atomic(&custom_roots_file(data_dir), &store)
}

// ---------------------------------------------------------------------------
// Prompt library
// ---------------------------------------------------------------------------

pub fn prompt_library_file(data_dir: &Path) -> PathBuf {
    data_dir
        .join("prompt-library")
        .join("all_prompts_merged.cleaned.json")
}

pub fn custom_prompt_entries_file(data_dir: &Path) -> PathBuf {
    data_dir.join("custom-prompt-entries.json")
}

pub fn load_prompt_library(data_dir: &Path) -> Result<Vec<PromptLibraryEntry>> {
    let entries: Vec<PromptLibraryEntry> =
        read_json(&prompt_library_file(data_dir))?.unwrap_or_default();
    Ok(entries
        .into_iter()
        .map(PromptLibraryEntry::normalize)
        .collect())
}

pub fn load_custom_prompt_entries(data_dir: &Path) -> Vec<PromptLibraryEntry> {
    read_json::<Vec<PromptLibraryEntry>>(&custom_prompt_entries_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default()
        .into_iter()
        .map(PromptLibraryEntry::normalize)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favorite_groups_accept_legacy_array() {
        let dir = std::env::temp_dir().join(format!("comfy-fav-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("favorites.json"),
            r#"["a\\b.png", "c.png", "a/b.png"]"#,
        )
        .unwrap();
        let groups = load_favorite_groups(&dir);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].id, DEFAULT_FAVORITE_GROUP_ID);
        assert_eq!(groups[0].paths, vec!["a/b.png", "c.png"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn favorite_groups_round_trip_object_store() {
        let dir = std::env::temp_dir().join(format!("comfy-fav-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        save_favorite_groups(
            &dir,
            vec![FavoriteGroup {
                id: "g2".into(),
                name: "Landscapes".into(),
                paths: vec!["x/y.png".into()],
            }],
        )
        .unwrap();
        let groups = load_favorite_groups(&dir);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].id, DEFAULT_FAVORITE_GROUP_ID);
        assert_eq!(groups[1].name, "Landscapes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_roots_include_builtin_date_archive() {
        let roots = normalize_custom_roots(Vec::new(), true);
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0].id, BUILTIN_DATE_ARCHIVE_ROOT_ID);
        assert!(roots[0].enabled);
        assert!(roots[0].is_builtin);
        assert_eq!(roots[0].path, "日期归档");
    }

    #[test]
    fn prompt_library_normalizes_entries() {
        let dir = std::env::temp_dir().join(format!("comfy-prompt-test-{}", std::process::id()));
        let prompt_dir = dir.join("prompt-library");
        std::fs::create_dir_all(&prompt_dir).unwrap();
        std::fs::write(
            prompt_dir.join("all_prompts_merged.cleaned.json"),
            r#"[{"id":"1","source":"test","category":"cat","text_en":"  a cat  ","text_zh":"猫"}]"#,
        )
        .unwrap();
        let entries = load_prompt_library(&dir).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].text_en, "a cat");
        assert!(entries[0].search_text.contains("cat"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
