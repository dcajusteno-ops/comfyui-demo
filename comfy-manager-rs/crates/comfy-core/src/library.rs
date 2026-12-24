use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::paths::normalize_rel_path;
use crate::store::{read_json, write_json_atomic};
use crate::types::{
    CustomRoot, CustomRootsStore, FavoriteGroup, FavoriteGroupsStore, ImageNotesMap, ImageTagsMap,
    PromptLibraryEntry, Tag, CUSTOM_PROMPT_SOURCE, CUSTOM_ROOTS_VERSION, DEFAULT_FAVORITE_GROUP_ID,
    DEFAULT_FAVORITE_GROUP_NAME,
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

pub fn generated_id(prefix: &str) -> String {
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

pub fn update_favorite_group(data_dir: &Path, id: &str, name: &str) -> Result<FavoriteGroup> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        anyhow::bail!("group name is required");
    }
    let mut groups = load_favorite_groups(data_dir);
    let Some(group) = groups.iter_mut().find(|group| group.id == id) else {
        anyhow::bail!("group not found");
    };
    group.name = trimmed.to_owned();
    save_favorite_groups(data_dir, groups)?;
    load_favorite_groups(data_dir)
        .into_iter()
        .find(|group| group.id == id)
        .ok_or_else(|| anyhow::anyhow!("group not found"))
}

pub fn delete_favorite_group(data_dir: &Path, id: &str) -> Result<()> {
    if id == DEFAULT_FAVORITE_GROUP_ID {
        anyhow::bail!("default group cannot be deleted");
    }
    let mut groups = load_favorite_groups(data_dir);
    let before = groups.len();
    groups.retain(|group| group.id != id);
    if groups.len() == before {
        anyhow::bail!("group not found");
    }
    save_favorite_groups(data_dir, groups)
}

pub fn set_image_favorite_groups(
    data_dir: &Path,
    rel_path: &str,
    group_ids: &[String],
) -> Result<()> {
    let normalized = normalize_rel_path(rel_path);
    let mut groups = load_favorite_groups(data_dir);
    let valid_ids: HashSet<String> = groups.iter().map(|group| group.id.clone()).collect();
    let target_ids: HashSet<String> = group_ids
        .iter()
        .map(|id| id.trim().to_owned())
        .filter(|id| !id.is_empty() && valid_ids.contains(id))
        .collect();
    for group in &mut groups {
        group.paths.retain(|path| path != &normalized);
        if !normalized.is_empty() && target_ids.contains(&group.id) {
            group.paths.push(normalized.clone());
        }
    }
    save_favorite_groups(data_dir, groups)
}

pub fn add_image_to_favorite_group(data_dir: &Path, rel_path: &str, group_id: &str) -> Result<()> {
    let normalized = normalize_rel_path(rel_path);
    let target_id = if group_id.trim().is_empty() {
        DEFAULT_FAVORITE_GROUP_ID
    } else {
        group_id.trim()
    };
    let mut groups = load_favorite_groups(data_dir);
    let Some(group) = groups.iter_mut().find(|group| group.id == target_id) else {
        anyhow::bail!("group not found");
    };
    if !normalized.is_empty() && !group.paths.contains(&normalized) {
        group.paths.push(normalized);
    }
    save_favorite_groups(data_dir, groups)
}

pub fn remove_image_from_favorite_group(
    data_dir: &Path,
    rel_path: &str,
    group_id: &str,
) -> Result<()> {
    let normalized = normalize_rel_path(rel_path);
    let mut groups = load_favorite_groups(data_dir);
    let Some(group) = groups.iter_mut().find(|group| group.id == group_id) else {
        anyhow::bail!("group not found");
    };
    group.paths.retain(|path| path != &normalized);
    save_favorite_groups(data_dir, groups)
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

pub fn save_tags(data_dir: &Path, tags: &[Tag]) -> Result<()> {
    write_json_atomic(&tags_file(data_dir), tags)
}

pub fn create_tag(data_dir: &Path, name: &str, color: &str, category: &str) -> Result<Tag> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        anyhow::bail!("标签名称不能为空");
    }
    let mut tags = load_tags(data_dir);
    let tag = Tag {
        id: generated_id("tag"),
        name: trimmed.to_owned(),
        color: color.trim().to_owned(),
        category: if category.trim().is_empty() {
            "default".to_owned()
        } else {
            category.trim().to_owned()
        },
    };
    tags.push(tag.clone());
    save_tags(data_dir, &tags)?;
    Ok(tag)
}

pub fn update_tag(
    data_dir: &Path,
    id: &str,
    name: Option<&str>,
    color: Option<&str>,
    category: Option<&str>,
) -> Result<()> {
    let mut tags = load_tags(data_dir);
    let Some(tag) = tags.iter_mut().find(|tag| tag.id == id) else {
        anyhow::bail!("标签不存在");
    };
    if let Some(name) = name {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            tag.name = trimmed.to_owned();
        }
    }
    if let Some(color) = color {
        tag.color = color.trim().to_owned();
    }
    if let Some(category) = category {
        tag.category = category.trim().to_owned();
    }
    save_tags(data_dir, &tags)
}

pub fn delete_tag(data_dir: &Path, id: &str) -> Result<()> {
    let mut tags = load_tags(data_dir);
    tags.retain(|tag| tag.id != id);
    save_tags(data_dir, &tags)?;
    let mut image_tags = load_image_tags(data_dir);
    let mut changed = false;
    for tag_ids in image_tags.values_mut() {
        let before = tag_ids.len();
        tag_ids.retain(|tag_id| tag_id != id);
        if tag_ids.len() != before {
            changed = true;
        }
    }
    if changed {
        save_image_tags(data_dir, &image_tags)?;
    }
    Ok(())
}

pub fn batch_delete_tags(data_dir: &Path, ids: &[String]) -> Result<usize> {
    if ids.is_empty() {
        return Ok(0);
    }
    let mut tags = load_tags(data_dir);
    let before = tags.len();
    tags.retain(|tag| !ids.iter().any(|id| id == &tag.id));
    let removed = before - tags.len();
    if removed > 0 {
        save_tags(data_dir, &tags)?;
    }
    let mut image_tags = load_image_tags(data_dir);
    let mut changed = false;
    for tag_ids in image_tags.values_mut() {
        let before = tag_ids.len();
        tag_ids.retain(|tag_id| !ids.iter().any(|id| id == tag_id));
        if tag_ids.len() != before {
            changed = true;
        }
    }
    if changed {
        save_image_tags(data_dir, &image_tags)?;
    }
    Ok(removed)
}

pub fn batch_update_tag_category(data_dir: &Path, ids: &[String], category: &str) -> Result<usize> {
    if ids.is_empty() {
        return Ok(0);
    }
    let category = if category.trim().is_empty() {
        "未分组".to_owned()
    } else {
        category.trim().to_owned()
    };
    let mut tags = load_tags(data_dir);
    let mut updated = 0;
    for tag in &mut tags {
        if ids.iter().any(|id| id == &tag.id) {
            tag.category = category.clone();
            updated += 1;
        }
    }
    if updated > 0 {
        save_tags(data_dir, &tags)?;
    }
    Ok(updated)
}

pub fn save_image_tags(data_dir: &Path, image_tags: &ImageTagsMap) -> Result<()> {
    write_json_atomic(&image_tags_file(data_dir), image_tags)
}

pub fn add_tag_to_image(data_dir: &Path, rel_path: &str, tag_id: &str) -> Result<Vec<String>> {
    let rel = normalize_rel_path(rel_path.trim_start_matches('/'));
    if rel.is_empty() {
        anyhow::bail!("图片路径无效");
    }
    let mut image_tags = load_image_tags(data_dir);
    let entry = image_tags.entry(rel).or_default();
    if !entry.iter().any(|id| id == tag_id) {
        entry.push(tag_id.to_owned());
    }
    let result = entry.clone();
    save_image_tags(data_dir, &image_tags)?;
    Ok(result)
}

pub fn remove_tag_from_image(data_dir: &Path, rel_path: &str, tag_id: &str) -> Result<Vec<String>> {
    let rel = normalize_rel_path(rel_path);
    let mut image_tags = load_image_tags(data_dir);
    let mut result = Vec::new();
    if let Some(entry) = image_tags.get_mut(&rel) {
        entry.retain(|id| id != tag_id);
        result = entry.clone();
        if entry.is_empty() {
            image_tags.remove(&rel);
        }
    }
    save_image_tags(data_dir, &image_tags)?;
    Ok(result)
}

pub fn batch_add_tag(data_dir: &Path, paths: &[String], tag_id: &str) -> Result<usize> {
    if tag_id.trim().is_empty() {
        anyhow::bail!("标签无效");
    }
    let mut image_tags = load_image_tags(data_dir);
    let mut processed = 0usize;
    for path in paths {
        let rel = normalize_rel_path(path);
        if rel.is_empty() {
            continue;
        }
        let entry = image_tags.entry(rel).or_default();
        if !entry.iter().any(|id| id == tag_id) {
            entry.push(tag_id.to_owned());
        }
        processed += 1;
    }
    save_image_tags(data_dir, &image_tags)?;
    Ok(processed)
}

pub fn batch_remove_tag(data_dir: &Path, paths: &[String], tag_id: &str) -> Result<usize> {
    if tag_id.trim().is_empty() {
        anyhow::bail!("标签无效");
    }
    let mut image_tags = load_image_tags(data_dir);
    let mut removed = 0usize;
    for path in paths {
        let rel = normalize_rel_path(path);
        if let Some(entry) = image_tags.get_mut(&rel) {
            let before = entry.len();
            entry.retain(|id| id != tag_id);
            removed += before - entry.len();
            if entry.is_empty() {
                image_tags.remove(&rel);
            }
        }
    }
    save_image_tags(data_dir, &image_tags)?;
    Ok(removed)
}

pub fn batch_favorites(data_dir: &Path, paths: &[String], action: &str) -> Result<usize> {
    match action {
        "add" => {
            let mut groups = load_favorite_groups(data_dir);
            let index = groups
                .iter()
                .position(|group| group.id == DEFAULT_FAVORITE_GROUP_ID)
                .unwrap_or(0);
            for path in paths {
                let rel = normalize_rel_path(path);
                if rel.is_empty() {
                    continue;
                }
                if !groups[index].paths.contains(&rel) {
                    groups[index].paths.push(rel);
                }
            }
            save_favorite_groups(data_dir, groups)?;
            Ok(paths.len())
        }
        "remove" => {
            let targets: HashSet<String> = paths
                .iter()
                .map(|path| normalize_rel_path(path))
                .filter(|path| !path.is_empty())
                .collect();
            let mut groups = load_favorite_groups(data_dir);
            for group in &mut groups {
                group.paths.retain(|path| !targets.contains(path));
            }
            save_favorite_groups(data_dir, groups)?;
            Ok(paths.len())
        }
        _ => anyhow::bail!("invalid action"),
    }
}

pub fn save_image_notes(data_dir: &Path, notes: &ImageNotesMap) -> Result<()> {
    write_json_atomic(&image_notes_file(data_dir), notes)
}

pub fn set_image_note(data_dir: &Path, rel_path: &str, note: &str) -> Result<()> {
    let rel = normalize_rel_path(rel_path);
    if rel.is_empty() {
        anyhow::bail!("图片路径无效");
    }
    let mut notes = load_image_notes(data_dir);
    if note.trim().is_empty() {
        notes.remove(&rel);
    } else {
        notes.insert(rel, note.to_owned());
    }
    save_image_notes(data_dir, &notes)
}

pub fn delete_image_note(data_dir: &Path, rel_path: &str) -> Result<()> {
    let rel = normalize_rel_path(rel_path);
    let mut notes = load_image_notes(data_dir);
    if notes.remove(&rel).is_some() {
        save_image_notes(data_dir, &notes)?;
    }
    Ok(())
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

pub fn save_custom_roots(data_dir: &Path, roots: Vec<CustomRoot>) -> Result<()> {
    let store = CustomRootsStore {
        version: CUSTOM_ROOTS_VERSION,
        roots: normalize_custom_roots(roots, true),
    };
    write_json_atomic(&custom_roots_file(data_dir), &store)
}

pub fn add_custom_root(
    data_dir: &Path,
    root_dir: &Path,
    path_input: &str,
    name: &str,
    icon: &str,
) -> Result<CustomRoot> {
    let cleaned = path_input.trim();
    if cleaned.is_empty() {
        anyhow::bail!("目录路径无效");
    }
    let candidate = PathBuf::from(cleaned);
    let abs = if candidate.is_absolute() {
        candidate
    } else {
        crate::paths::resolve_root_path(root_dir, cleaned)?
    };
    let meta =
        std::fs::metadata(&abs).with_context(|| format!("目录不存在或不是文件夹: {cleaned}"))?;
    if !meta.is_dir() {
        anyhow::bail!("目录不存在或不是文件夹: {cleaned}");
    }
    let stored_path = if crate::paths::is_sub_path(root_dir, &abs) {
        crate::paths::relative_to_root(root_dir, &abs)
            .ok_or_else(|| anyhow::anyhow!("目录路径无效"))?
    } else {
        normalize_rel_path(&abs.to_string_lossy())
    };
    let mut roots = load_custom_roots(data_dir);
    if roots
        .iter()
        .any(|root| normalize_rel_path(&root.path) == stored_path)
    {
        anyhow::bail!("该目录已经被添加为自定义根目录");
    }
    let display = if name.trim().is_empty() {
        normalize_root_display_name(&stored_path, "")
    } else {
        name.trim().to_owned()
    };
    let icon = if icon.trim().is_empty() {
        "FolderSymlink".to_owned()
    } else {
        icon.trim().to_owned()
    };
    let temporary_id = generated_id("root");
    roots.push(CustomRoot {
        id: temporary_id.clone(),
        name: display,
        path: stored_path,
        icon,
        order: roots.len() as i32,
        pinned: false,
        enabled: true,
        locked: false,
        is_builtin: false,
    });
    save_custom_roots(data_dir, roots)?;
    Ok(load_custom_roots(data_dir)
        .into_iter()
        .find(|root| root.id == temporary_id)
        .unwrap_or_default())
}

pub fn delete_custom_root(data_dir: &Path, id: &str) -> Result<()> {
    let roots = load_custom_roots(data_dir);
    let mut next: Vec<CustomRoot> = Vec::with_capacity(roots.len());
    let mut deleted = false;
    for root in roots {
        if root.id != id {
            next.push(root);
            continue;
        }
        if root.locked || root.is_builtin {
            anyhow::bail!("内置根目录不允许删除");
        }
        deleted = true;
    }
    if !deleted {
        anyhow::bail!("未找到要删除的自定义根目录");
    }
    save_custom_roots(data_dir, next)
}

pub fn set_custom_root_enabled(data_dir: &Path, id: &str, enabled: bool) -> Result<()> {
    let mut roots = load_custom_roots(data_dir);
    let Some(root) = roots.iter_mut().find(|root| root.id == id) else {
        anyhow::bail!("未找到要更新的自定义根目录");
    };
    root.enabled = enabled;
    save_custom_roots(data_dir, roots)
}

pub fn update_custom_root(data_dir: &Path, id: &str, name: &str, icon: &str) -> Result<()> {
    let mut roots = load_custom_roots(data_dir);
    let Some(root) = roots.iter_mut().find(|root| root.id == id) else {
        anyhow::bail!("未找到要更新的自定义根目录");
    };
    if root.locked || root.is_builtin {
        anyhow::bail!("内置根目录不允许修改");
    }
    let display_name = if name.trim().is_empty() {
        normalize_root_display_name(&root.path, "")
    } else {
        name.trim().to_owned()
    };
    let icon = if icon.trim().is_empty() {
        "FolderSymlink".to_owned()
    } else {
        icon.trim().to_owned()
    };
    root.name = display_name;
    root.icon = icon;
    save_custom_roots(data_dir, roots)
}

pub fn move_custom_root(data_dir: &Path, id: &str, direction: &str) -> Result<()> {
    let mut roots = load_custom_roots(data_dir);
    let Some(index) = roots.iter().position(|root| root.id == id) else {
        anyhow::bail!("未找到要移动的自定义根目录");
    };
    let target = match direction.trim().to_ascii_lowercase().as_str() {
        "up" => index.checked_sub(1),
        "down" => {
            if index + 1 < roots.len() {
                Some(index + 1)
            } else {
                None
            }
        }
        _ => anyhow::bail!("unsupported move direction"),
    };
    let Some(target) = target else {
        return Ok(());
    };
    let current_order = roots[index].order;
    roots[index].order = roots[target].order;
    roots[target].order = current_order;
    save_custom_roots(data_dir, roots)
}

pub fn pin_custom_root(data_dir: &Path, id: &str) -> Result<()> {
    let mut roots = load_custom_roots(data_dir);
    let Some(index) = roots.iter().position(|root| root.id == id) else {
        anyhow::bail!("未找到要置顶的自定义根目录");
    };
    if roots[index].pinned {
        roots[index].pinned = false;
        roots[index].order = roots.len() as i32 + 1;
    } else {
        for (other_index, root) in roots.iter_mut().enumerate() {
            if other_index != index {
                root.order += 1;
            }
        }
        roots[index].pinned = true;
        roots[index].order = 1;
    }
    save_custom_roots(data_dir, roots)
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
        .filter_map(|mut entry| {
            entry = entry.normalize();
            if entry.source.is_empty() {
                entry.source = CUSTOM_PROMPT_SOURCE.to_owned();
            }
            if entry.id.is_empty() {
                entry.id = generated_id("prompt");
            }
            if entry.text_en.is_empty() && entry.text_zh.is_empty() {
                return None;
            }
            Some(entry)
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PromptDisplayRow {
    pub id: String,
    pub source: String,
    pub subcategory: String,
    pub scope: String,
    pub en: String,
    pub zh: String,
    pub category: String,
}

#[derive(Deserialize, Default)]
struct RawPromptDisplayRow {
    #[serde(default)]
    id: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    subcategory: String,
    #[serde(default)]
    scope: String,
    #[serde(default)]
    text_en: String,
    #[serde(default)]
    text_zh: String,
}

fn push_prompt_display_row(
    raw: RawPromptDisplayRow,
    default_source: &str,
    rows: &mut Vec<PromptDisplayRow>,
) {
    let en_raw = raw.text_en.trim();
    let zh_raw = raw.text_zh.trim();
    let en = if !en_raw.is_empty() {
        en_raw.to_owned()
    } else {
        zh_raw.to_owned()
    };
    let zh = if zh_raw != en {
        zh_raw.to_owned()
    } else {
        String::new()
    };
    if en.is_empty() && zh.is_empty() {
        return;
    }
    let category = if raw.category.trim().is_empty() {
        "未分类".to_owned()
    } else {
        raw.category.trim().to_owned()
    };
    let source = if raw.source.trim().is_empty() {
        default_source.to_owned()
    } else {
        raw.source.trim().to_owned()
    };
    rows.push(PromptDisplayRow {
        id: raw.id.trim().to_owned(),
        source,
        subcategory: raw.subcategory.trim().to_owned(),
        scope: raw.scope.trim().to_owned(),
        en,
        zh,
        category,
    });
}

/// Loads only the fields needed by the prompt assistant UI, avoiding materializing the
/// multi-megabyte prompt library entries (search_text, preview, ...) in memory.
pub fn load_prompt_display_rows(data_dir: &Path) -> Vec<PromptDisplayRow> {
    let mut rows = Vec::new();
    let system: Vec<RawPromptDisplayRow> = read_json(&prompt_library_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default();
    for raw in system {
        push_prompt_display_row(raw, "系统词库", &mut rows);
    }
    let custom: Vec<RawPromptDisplayRow> = read_json(&custom_prompt_entries_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default();
    for raw in custom {
        push_prompt_display_row(raw, CUSTOM_PROMPT_SOURCE, &mut rows);
    }
    rows
}

pub fn save_custom_prompt_entries(data_dir: &Path, entries: &[PromptLibraryEntry]) -> Result<()> {
    let normalized: Vec<PromptLibraryEntry> = entries
        .iter()
        .filter_map(|entry| {
            let mut entry = entry.clone().normalize();
            if entry.source.is_empty() {
                entry.source = CUSTOM_PROMPT_SOURCE.to_owned();
            }
            if entry.id.is_empty() {
                entry.id = generated_id("prompt");
            }
            if entry.text_en.is_empty() && entry.text_zh.is_empty() {
                return None;
            }
            Some(entry)
        })
        .collect();
    write_json_atomic(&custom_prompt_entries_file(data_dir), &normalized)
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
    fn tag_crud_and_batch_operations() {
        let dir = std::env::temp_dir().join(format!("comfy-tag-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = create_tag(&dir, " 精选 ", "#f59e0b", "").unwrap();
        assert_eq!(first.name, "精选");
        assert_eq!(first.category, "default");
        let second = create_tag(&dir, "夜景", "#3b82f6", "场景").unwrap();
        let third = create_tag(&dir, "人像", "#10b981", "场景").unwrap();
        update_tag(
            &dir,
            &first.id,
            Some("精选集"),
            Some("#ef4444"),
            Some("收藏"),
        )
        .unwrap();
        let tags = load_tags(&dir);
        assert_eq!(tags.len(), 3);
        assert_eq!(tags[0].name, "精选集");
        assert_eq!(tags[0].color, "#ef4444");
        assert_eq!(tags[0].category, "收藏");
        let mut image_tags: ImageTagsMap = Default::default();
        image_tags.insert(
            "a.png".into(),
            vec![first.id.clone(), second.id.clone(), third.id.clone()],
        );
        save_image_tags(&dir, &image_tags).unwrap();
        let updated =
            batch_update_tag_category(&dir, &[second.id.clone(), third.id.clone()], "").unwrap();
        assert_eq!(updated, 2);
        let tags = load_tags(&dir);
        assert!(tags
            .iter()
            .filter(|tag| tag.id == second.id || tag.id == third.id)
            .all(|tag| tag.category == "未分组"));
        let removed = batch_delete_tags(&dir, &[first.id.clone(), second.id.clone()]).unwrap();
        assert_eq!(removed, 2);
        let tags = load_tags(&dir);
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].id, third.id);
        let image_tags = load_image_tags(&dir);
        assert_eq!(image_tags.get("a.png").unwrap(), &vec![third.id.clone()]);
        delete_tag(&dir, &third.id).unwrap();
        assert!(load_tags(&dir).is_empty());
        assert!(load_image_tags(&dir).get("a.png").unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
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

    #[test]
    fn prompt_display_rows_are_compact_and_merged() {
        let dir =
            std::env::temp_dir().join(format!("comfy-prompt-display-test-{}", std::process::id()));
        let prompt_dir = dir.join("prompt-library");
        std::fs::create_dir_all(&prompt_dir).unwrap();
        std::fs::write(
            prompt_dir.join("all_prompts_merged.cleaned.json"),
            r#"[{"id":"1","source":"test","category":"  cat  ","text_en":"  a cat  ","text_zh":"猫","search_text":"huge ignored field"},{"category":"","text_en":"","text_zh":"只有中文"}]"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("custom-prompt-entries.json"),
            r#"[{"source":"我的词库","category":"我的词条","text_en":"my tag","text_zh":"my tag"},{"category":"","text_en":" ","text_zh":""}]"#,
        )
        .unwrap();
        let rows = load_prompt_display_rows(&dir);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].id, "1");
        assert_eq!(rows[0].source, "test");
        assert_eq!(rows[0].en, "a cat");
        assert_eq!(rows[0].zh, "猫");
        assert_eq!(rows[0].category, "cat");
        assert_eq!(rows[1].source, "系统词库");
        assert_eq!(rows[1].en, "只有中文");
        assert_eq!(rows[1].zh, "");
        assert_eq!(rows[1].category, "未分类");
        assert_eq!(rows[2].source, "我的词库");
        assert_eq!(rows[2].en, "my tag");
        assert_eq!(rows[2].zh, "");
        assert_eq!(rows[2].category, "我的词条");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn batch_tag_operations_add_and_remove() {
        let dir = std::env::temp_dir().join(format!("comfy-batch-tag-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let paths = vec!["a.png".to_owned(), "sub\\b.png".to_owned()];
        assert_eq!(batch_add_tag(&dir, &paths, "t1").unwrap(), 2);
        assert_eq!(batch_add_tag(&dir, &paths, "t1").unwrap(), 2);
        let image_tags = load_image_tags(&dir);
        assert_eq!(image_tags.get("a.png").unwrap(), &vec!["t1".to_owned()]);
        assert_eq!(image_tags.get("sub/b.png").unwrap(), &vec!["t1".to_owned()]);
        assert_eq!(batch_remove_tag(&dir, &paths, "t1").unwrap(), 2);
        assert!(load_image_tags(&dir).is_empty());
        assert!(batch_add_tag(&dir, &paths, " ").is_err());
    }

    #[test]
    fn batch_favorites_add_and_remove() {
        let dir = std::env::temp_dir().join(format!("comfy-batch-fav-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        save_favorite_groups(
            &dir,
            vec![
                default_favorite_group(),
                FavoriteGroup {
                    id: "g2".into(),
                    name: "Landscapes".into(),
                    paths: vec!["a.png".into()],
                },
            ],
        )
        .unwrap();
        let paths = vec!["a.png".to_owned(), "b.png".to_owned()];
        assert_eq!(batch_favorites(&dir, &paths, "add").unwrap(), 2);
        let groups = load_favorite_groups(&dir);
        assert_eq!(groups[0].paths, vec!["a.png", "b.png"]);
        assert_eq!(batch_favorites(&dir, &paths, "remove").unwrap(), 2);
        let groups = load_favorite_groups(&dir);
        assert!(groups.iter().all(|group| group.paths.is_empty()));
        assert!(batch_favorites(&dir, &paths, "other").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn favorite_group_update_delete_and_image_assignment() {
        let dir = std::env::temp_dir().join(format!("comfy-fav-manage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        save_favorite_groups(
            &dir,
            vec![
                default_favorite_group(),
                FavoriteGroup {
                    id: "g2".into(),
                    name: "Landscapes".into(),
                    paths: Vec::new(),
                },
            ],
        )
        .unwrap();
        let updated = update_favorite_group(&dir, "g2", "  精选  ").unwrap();
        assert_eq!(updated.name, "精选");
        assert!(update_favorite_group(&dir, "g2", "   ").is_err());
        assert!(update_favorite_group(&dir, "missing", "x").is_err());

        set_image_favorite_groups(
            &dir,
            "sub\\a.png",
            &["default".to_owned(), "g2".to_owned(), "missing".to_owned()],
        )
        .unwrap();
        let groups = load_favorite_groups(&dir);
        assert_eq!(groups[0].paths, vec!["sub/a.png"]);
        assert_eq!(groups[1].paths, vec!["sub/a.png"]);

        set_image_favorite_groups(&dir, "sub/a.png", &["g2".to_owned()]).unwrap();
        let groups = load_favorite_groups(&dir);
        assert!(groups[0].paths.is_empty());
        assert_eq!(groups[1].paths, vec!["sub/a.png"]);

        add_image_to_favorite_group(&dir, "b.png", "").unwrap();
        add_image_to_favorite_group(&dir, "b.png", "default").unwrap();
        let groups = load_favorite_groups(&dir);
        assert_eq!(groups[0].paths, vec!["b.png"]);
        assert!(add_image_to_favorite_group(&dir, "b.png", "missing").is_err());

        remove_image_from_favorite_group(&dir, "b.png", "default").unwrap();
        let groups = load_favorite_groups(&dir);
        assert!(groups[0].paths.is_empty());
        assert!(remove_image_from_favorite_group(&dir, "b.png", "missing").is_err());

        assert!(delete_favorite_group(&dir, DEFAULT_FAVORITE_GROUP_ID).is_err());
        assert!(delete_favorite_group(&dir, "missing").is_err());
        delete_favorite_group(&dir, "g2").unwrap();
        let groups = load_favorite_groups(&dir);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].id, DEFAULT_FAVORITE_GROUP_ID);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_root_add_update_move_and_pin() {
        let base = std::env::temp_dir().join(format!("comfy-root-manage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root_dir = base.join("root");
        let data_dir = base.join("data");
        std::fs::create_dir_all(root_dir.join("alpha")).unwrap();
        std::fs::create_dir_all(root_dir.join("beta")).unwrap();
        std::fs::create_dir_all(&data_dir).unwrap();

        let alpha = add_custom_root(&data_dir, &root_dir, "alpha", "Alpha", "FolderOpen").unwrap();
        assert_eq!(alpha.icon, "FolderOpen");
        assert_eq!(alpha.path, "alpha");
        let beta = add_custom_root(&data_dir, &root_dir, "beta", "", "").unwrap();
        assert_eq!(beta.name, "beta");
        assert_eq!(beta.icon, "FolderSymlink");
        assert!(add_custom_root(&data_dir, &root_dir, "alpha", "Dup", "").is_err());

        update_custom_root(&data_dir, &alpha.id, "Alpha Renamed", "ImageIcon").unwrap();
        let roots = load_custom_roots(&data_dir);
        let alpha_after = roots.iter().find(|root| root.id == alpha.id).unwrap();
        assert_eq!(alpha_after.name, "Alpha Renamed");
        assert_eq!(alpha_after.icon, "ImageIcon");
        assert!(update_custom_root(&data_dir, BUILTIN_DATE_ARCHIVE_ROOT_ID, "x", "").is_err());
        assert!(update_custom_root(&data_dir, "missing", "x", "").is_err());

        let before: Vec<String> = load_custom_roots(&data_dir)
            .into_iter()
            .map(|root| root.id)
            .collect();
        move_custom_root(&data_dir, &beta.id, "up").unwrap();
        let after: Vec<String> = load_custom_roots(&data_dir)
            .into_iter()
            .map(|root| root.id)
            .collect();
        assert_eq!(after[0], beta.id);
        assert_eq!(after[1], alpha.id);
        assert_eq!(before.len(), after.len());
        assert!(move_custom_root(&data_dir, &beta.id, "left").is_err());
        move_custom_root(&data_dir, &beta.id, "up").unwrap();

        pin_custom_root(&data_dir, &alpha.id).unwrap();
        let roots = load_custom_roots(&data_dir);
        assert!(roots[0].pinned);
        assert_eq!(roots[0].id, alpha.id);
        pin_custom_root(&data_dir, &alpha.id).unwrap();
        let roots = load_custom_roots(&data_dir);
        assert!(
            !roots
                .iter()
                .find(|root| root.id == alpha.id)
                .unwrap()
                .pinned
        );
        assert!(pin_custom_root(&data_dir, "missing").is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
