use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::library::collect_favorite_paths;
use crate::paths::{
    collect_managed_images, managed_image_roots, normalize_rel_path, relative_to_root,
};
use crate::types::{CustomRoot, FavoriteGroup, ImageMetaCache, ImageNotesMap, ImageTagsMap, Tag};

pub fn format_rfc3339_nano(time: SystemTime) -> String {
    let dt: DateTime<Utc> = time.into();
    let base = dt.format("%Y-%m-%dT%H:%M:%S").to_string();
    let nanos = dt.timestamp_subsec_nanos();
    if nanos == 0 {
        return format!("{base}Z");
    }
    let frac = format!("{nanos:09}");
    format!("{base}.{}Z", frac.trim_end_matches('0'))
}

pub fn default_mod_time() -> String {
    format_rfc3339_nano(UNIX_EPOCH)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GalleryImage {
    pub name: String,
    pub rel_path: String,
    #[serde(skip)]
    pub abs_path: PathBuf,
    pub mod_time: String,
    pub size: i64,
    pub width: u32,
    pub height: u32,
    pub prompt: String,
    pub negative: String,
    pub model: String,
    pub sampler: String,
    pub loras: Vec<String>,
    pub search_text: String,
    pub has_metadata: bool,
    pub has_workflow: bool,
    pub metadata_scanned: bool,
    #[serde(skip)]
    pub stack_children: Vec<GalleryImage>,
    #[serde(skip)]
    pub is_stack_primary: bool,
    #[serde(skip)]
    pub stack_count: usize,
}

/// Scans managed roots and merges cached metadata into each image entry.
pub fn scan_gallery(
    root_dir: &Path,
    output_dir: &Path,
    app_dir: Option<&Path>,
    custom_roots: &[CustomRoot],
    cache: &ImageMetaCache,
) -> Vec<GalleryImage> {
    let roots = managed_image_roots(root_dir, output_dir, custom_roots);
    let files = collect_managed_images(&roots, root_dir, app_dir);
    let mut images: Vec<GalleryImage> = Vec::with_capacity(files.len());
    for file in files {
        let mod_time = format_rfc3339_nano(file.mod_time);
        let mut image = GalleryImage {
            name: file.name,
            rel_path: file.rel_path.clone(),
            abs_path: file.abs_path,
            mod_time: mod_time.clone(),
            size: file.size,
            ..GalleryImage::default()
        };
        if let Some(entry) = cache.get(&file.rel_path) {
            if entry.matches_file(&mod_time, file.size) {
                image.width = entry.width;
                image.height = entry.height;
                image.prompt = entry.positive.clone();
                image.negative = entry.negative.clone();
                image.model = entry.model.clone();
                image.sampler = entry.sampler.clone();
                image.loras = entry.loras.clone();
                image.has_metadata = entry.has_metadata;
                image.has_workflow = entry.has_workflow;
                image.metadata_scanned = entry.metadata_scanned;
            }
        }
        images.push(image);
    }
    images
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PageQuery {
    pub sort_by: String,
    pub sort_order: String,
    pub page: u32,
    pub page_size: u32,
    pub scope_rel_path: String,
    pub favorites_only: bool,
    pub favorite_group_id: String,
    pub search_query: String,
    pub active_tag_id: String,
    pub active_model_filter: String,
    pub active_lora_filter: String,
    pub active_date_preset: String,
    pub active_date_start: String,
    pub active_date_end: String,
    pub stacking_enabled: bool,
    pub filter_date_start: String,
    pub filter_date_end: String,
    pub filter_size_min_mb: Option<f64>,
    pub filter_size_max_mb: Option<f64>,
    pub filter_min_width: Option<u32>,
    pub filter_min_height: Option<u32>,
    pub excluded_prefixes: Vec<String>,
    pub exclude_strict_date_folders: bool,
    pub only_strict_date_folders: bool,
}

impl Default for PageQuery {
    fn default() -> Self {
        Self {
            sort_by: "time".to_owned(),
            sort_order: "desc".to_owned(),
            page: 1,
            page_size: 50,
            scope_rel_path: String::new(),
            favorites_only: false,
            favorite_group_id: String::new(),
            search_query: String::new(),
            active_tag_id: String::new(),
            active_model_filter: String::new(),
            active_lora_filter: String::new(),
            active_date_preset: String::new(),
            active_date_start: String::new(),
            active_date_end: String::new(),
            stacking_enabled: false,
            filter_date_start: String::new(),
            filter_date_end: String::new(),
            filter_size_min_mb: None,
            filter_size_max_mb: None,
            filter_min_width: None,
            filter_min_height: None,
            excluded_prefixes: Vec::new(),
            exclude_strict_date_folders: false,
            only_strict_date_folders: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PageResult {
    pub items: Vec<GalleryImage>,
    pub total: usize,
    pub page: u32,
    pub page_size: u32,
    pub total_pages: u32,
    pub has_more: bool,
}

pub struct PageFilterContext<'a> {
    pub favorites: &'a [FavoriteGroup],
    pub image_tags: &'a ImageTagsMap,
    pub tags: &'a [Tag],
    pub notes: &'a ImageNotesMap,
}

pub fn normalize_search_value(value: &str) -> String {
    value.trim().to_lowercase()
}

pub fn collapse_spaces(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn prettify_asset_label(value: &str) -> String {
    let trimmed = value.trim();
    let base = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    let stem = match base.rfind('.') {
        Some(index) if index > 0 => &base[..index],
        _ => base,
    };
    stem.replace('_', " ").trim().to_owned()
}

pub fn normalize_asset_key(value: &str) -> String {
    let normalized = collapse_spaces(&prettify_asset_label(value).to_lowercase());
    collapse_spaces(&normalized.replace('-', " "))
}

fn is_date_folder(part: &str) -> bool {
    let bytes = part.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
}

pub fn extract_date_key(rel_path: &str, mod_time: SystemTime) -> String {
    let normalized = normalize_rel_path(rel_path);
    for part in normalized.split('/') {
        if is_date_folder(part) {
            return part.to_owned();
        }
    }
    if mod_time == UNIX_EPOCH {
        return String::new();
    }
    let local: DateTime<Local> = mod_time.into();
    local.format("%Y-%m-%d").to_string()
}

pub fn image_date_key(image: &GalleryImage) -> String {
    let parsed = mod_time_system_time(&image.mod_time).unwrap_or(UNIX_EPOCH);
    extract_date_key(&image.rel_path, parsed)
}

fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok()
}

pub fn matches_date_preset(date_key: &str, preset: &str, start: &str, end: &str) -> bool {
    let preset = preset.trim().to_lowercase();
    if preset.is_empty() || preset == "all" {
        return true;
    }
    if date_key.trim().is_empty() {
        return false;
    }
    let Some(date_value) = parse_date(date_key) else {
        return false;
    };
    let today = Local::now().date_naive();
    match preset.as_str() {
        "today" => date_value == today,
        "yesterday" => Some(date_value) == today.checked_sub_signed(Duration::days(1)),
        "last7" => {
            let start_date = today.checked_sub_signed(Duration::days(6)).unwrap_or(today);
            date_value >= start_date && date_value <= today
        }
        "month" => date_value.year() == today.year() && date_value.month() == today.month(),
        "custom" => {
            if let Some(start_date) = parse_date(start) {
                if date_value < start_date {
                    return false;
                }
            }
            if let Some(end_date) = parse_date(end) {
                if date_value > end_date {
                    return false;
                }
            }
            true
        }
        _ => true,
    }
}

pub fn matches_scope_rel_path(rel_path: &str, scope_rel_path: &str) -> bool {
    if scope_rel_path.trim().is_empty() {
        return true;
    }
    let scope = normalize_rel_path(scope_rel_path);
    if scope.is_empty() {
        return true;
    }
    let current = normalize_rel_path(rel_path);
    current == scope
        || current
            .strip_prefix(&scope)
            .map(|rest| rest.starts_with('/'))
            .unwrap_or(false)
}

pub fn has_favorite_path(
    groups: &[FavoriteGroup],
    rel_path: &str,
    favorite_group_id: &str,
) -> bool {
    let target = normalize_rel_path(rel_path);
    if target.is_empty() {
        return false;
    }
    for group in groups {
        if !favorite_group_id.is_empty() && group.id != favorite_group_id {
            continue;
        }
        for path in &group.paths {
            if normalize_rel_path(path) == target {
                return true;
            }
        }
    }
    false
}

fn mod_time_system_time(mod_time: &str) -> Option<SystemTime> {
    DateTime::parse_from_rfc3339(mod_time)
        .ok()
        .map(|dt| dt.with_timezone(&Utc).into())
}

fn compare_images(left: &GalleryImage, right: &GalleryImage, sort_by: &str) -> std::cmp::Ordering {
    let mut cmp = match sort_by {
        "size" => left.size.cmp(&right.size),
        "name" => left.name.cmp(&right.name),
        "dimensions" => {
            let left_area = left.width as i64 * left.height as i64;
            let right_area = right.width as i64 * right.height as i64;
            left_area.cmp(&right_area)
        }
        _ => left.mod_time.cmp(&right.mod_time),
    };
    if cmp == std::cmp::Ordering::Equal {
        cmp = left.rel_path.cmp(&right.rel_path);
    }
    cmp
}

pub fn sort_images(images: &mut [GalleryImage], sort_by: &str, sort_order: &str) {
    let desc = sort_order == "desc";
    images.sort_by(|left, right| {
        let cmp = compare_images(left, right, sort_by);
        if desc {
            cmp.reverse()
        } else {
            cmp
        }
    });
}

pub fn is_strict_date_folder(folder: &str) -> bool {
    let parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    let is_date = |part: &str| {
        let bytes = part.as_bytes();
        bytes.len() == 10
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes
                .iter()
                .enumerate()
                .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
    };
    (parts.len() == 1 && is_date(parts[0]))
        || (parts.len() == 2 && parts[0] == "output" && is_date(parts[1]))
}

pub fn matches_query(
    image: &GalleryImage,
    query: &PageQuery,
    context: &PageFilterContext<'_>,
) -> bool {
    let scope_active = !query.scope_rel_path.trim().is_empty();
    let needs_path = !query.excluded_prefixes.is_empty()
        || query.exclude_strict_date_folders
        || query.only_strict_date_folders
        || scope_active;
    let normalized_rel_path = if needs_path {
        normalize_rel_path(&image.rel_path)
    } else {
        String::new()
    };
    if !query.excluded_prefixes.is_empty()
        && query.excluded_prefixes.iter().any(|prefix| {
            let prefix = normalize_rel_path(prefix);
            !prefix.is_empty()
                && (normalized_rel_path == prefix
                    || normalized_rel_path
                        .strip_prefix(&prefix)
                        .map(|rest| rest.starts_with('/'))
                        .unwrap_or(false))
        })
    {
        return false;
    }
    if query.exclude_strict_date_folders || query.only_strict_date_folders {
        let folder = normalized_rel_path
            .rsplit_once('/')
            .map(|(folder, _)| folder)
            .unwrap_or("");
        let strict_date = is_strict_date_folder(folder);
        if query.exclude_strict_date_folders && strict_date {
            return false;
        }
        if query.only_strict_date_folders && !strict_date {
            return false;
        }
    }
    if scope_active {
        let scope = normalize_rel_path(&query.scope_rel_path);
        if !scope.is_empty()
            && normalized_rel_path != scope
            && !normalized_rel_path
                .strip_prefix(&scope)
                .map(|rest| rest.starts_with('/'))
                .unwrap_or(false)
        {
            return false;
        }
    }
    if query.favorites_only
        && !has_favorite_path(context.favorites, &image.rel_path, &query.favorite_group_id)
    {
        return false;
    }
    if !query.active_tag_id.is_empty() {
        let has_tag = context
            .image_tags
            .get(&image.rel_path)
            .map(|tag_ids| tag_ids.iter().any(|id| id == &query.active_tag_id))
            .unwrap_or(false);
        if !has_tag {
            return false;
        }
    }
    if !query.active_model_filter.is_empty()
        && normalize_asset_key(&image.model) != normalize_asset_key(&query.active_model_filter)
    {
        return false;
    }
    if !query.active_lora_filter.is_empty() {
        let target = normalize_asset_key(&query.active_lora_filter);
        if !image
            .loras
            .iter()
            .any(|lora| normalize_asset_key(lora) == target)
        {
            return false;
        }
    }

    let filter_date_start = query.filter_date_start.trim();
    let filter_date_end = query.filter_date_end.trim();
    let date_filter_active = !query.active_date_preset.trim().is_empty()
        || !filter_date_start.is_empty()
        || !filter_date_end.is_empty();
    if date_filter_active {
        let parsed_mod_time = mod_time_system_time(&image.mod_time).unwrap_or(UNIX_EPOCH);
        let date_key = extract_date_key(&image.rel_path, parsed_mod_time);
        if !matches_date_preset(
            &date_key,
            &query.active_date_preset,
            &query.active_date_start,
            &query.active_date_end,
        ) {
            return false;
        }
        if !filter_date_start.is_empty() || !filter_date_end.is_empty() {
            if let Ok(mod_time) = DateTime::parse_from_rfc3339(&image.mod_time) {
                let image_date = mod_time.with_timezone(&Local).date_naive();
                if let Some(start) = parse_date(filter_date_start) {
                    if image_date < start {
                        return false;
                    }
                }
                if let Some(end) = parse_date(filter_date_end) {
                    if image_date > end {
                        return false;
                    }
                }
            }
        }
    }
    if query.filter_size_min_mb.is_some() || query.filter_size_max_mb.is_some() {
        let size_mb = image.size as f64 / (1024.0 * 1024.0);
        if let Some(min) = query.filter_size_min_mb {
            if size_mb < min {
                return false;
            }
        }
        if let Some(max) = query.filter_size_max_mb {
            if size_mb > max {
                return false;
            }
        }
    }
    if (query.filter_min_width.is_some() || query.filter_min_height.is_some())
        && (image.width > 0 || image.height > 0)
    {
        if let Some(min_width) = query.filter_min_width {
            if image.width < min_width {
                return false;
            }
        }
        if let Some(min_height) = query.filter_min_height {
            if image.height < min_height {
                return false;
            }
        }
    }

    let normalized_query = normalize_search_value(&query.search_query);
    if normalized_query.is_empty() {
        return true;
    }
    let tag_names: Vec<String> = context
        .image_tags
        .get(&image.rel_path)
        .map(|tag_ids| {
            tag_ids
                .iter()
                .filter_map(|tag_id| {
                    context
                        .tags
                        .iter()
                        .find(|tag| &tag.id == tag_id)
                        .map(|tag| tag.name.clone())
                })
                .filter(|name| !name.trim().is_empty())
                .collect()
        })
        .unwrap_or_default();
    let note = context
        .notes
        .get(&image.rel_path)
        .cloned()
        .unwrap_or_default();
    let loras = image.loras.join(" ");
    let tag_text = tag_names.join(" ");
    let size_text = format!("{}x{}", image.width, image.height);
    let parts = [
        image.name.as_str(),
        image.rel_path.as_str(),
        image.prompt.as_str(),
        image.negative.as_str(),
        image.model.as_str(),
        image.sampler.as_str(),
        image.search_text.as_str(),
        size_text.as_str(),
        note.as_str(),
        loras.as_str(),
        tag_text.as_str(),
    ];
    parts
        .iter()
        .any(|part| normalize_search_value(part).contains(&normalized_query))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FolderNode {
    pub name: String,
    pub rel_path: String,
    pub count: usize,
    pub last_mod: String,
    pub children: Vec<FolderNode>,
}

fn build_folder_nodes(entries: &[(String, &GalleryImage)], prefix: &str) -> Vec<FolderNode> {
    let mut groups: HashMap<String, Vec<(String, &GalleryImage)>> = HashMap::new();
    for (rest, image) in entries {
        let mut parts = rest.splitn(2, '/');
        let Some(segment) = parts.next() else {
            continue;
        };
        if segment.is_empty() {
            continue;
        }
        let remainder = parts.next().unwrap_or("");
        groups
            .entry(segment.to_owned())
            .or_default()
            .push((remainder.to_owned(), *image));
    }
    let mut nodes: Vec<FolderNode> = groups
        .into_iter()
        .map(|(name, children)| {
            let rel_path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            let count = children.len();
            let last_mod = children
                .iter()
                .map(|(_, image)| image.mod_time.clone())
                .max()
                .unwrap_or_default();
            let nested: Vec<(String, &GalleryImage)> = children
                .into_iter()
                .filter(|(rest, _)| rest.contains('/'))
                .collect();
            let child_nodes = build_folder_nodes(&nested, &rel_path);
            FolderNode {
                name,
                rel_path,
                count,
                last_mod,
                children: child_nodes,
            }
        })
        .collect();
    nodes.sort_by(|left, right| {
        right
            .last_mod
            .cmp(&left.last_mod)
            .then_with(|| left.name.cmp(&right.name))
    });
    nodes
}

/// Builds a year-grouped tree for custom roots: date folders become
/// `year -> date` nodes, while non-date folders keep their nested folder tree.
pub fn build_year_grouped_tree(images: &[GalleryImage], prefix: &str) -> Vec<FolderNode> {
    let normalized = normalize_rel_path(prefix);
    let prefix_with_slash = if normalized.is_empty() {
        String::new()
    } else {
        format!("{normalized}/")
    };
    let mut regular_images: Vec<GalleryImage> = Vec::new();
    let mut years: HashMap<String, HashMap<String, Vec<GalleryImage>>> = HashMap::new();
    for image in images {
        let rel_path = normalize_rel_path(&image.rel_path);
        let rest = if normalized.is_empty() {
            rel_path.as_str()
        } else if rel_path == normalized {
            ""
        } else if let Some(rest) = rel_path.strip_prefix(&prefix_with_slash) {
            rest
        } else {
            continue;
        };
        let folder_rel = rest
            .rsplit_once('/')
            .map(|(folder, _)| folder)
            .unwrap_or("");
        if folder_rel.is_empty() {
            regular_images.push(image.clone());
            continue;
        }
        let parts: Vec<&str> = folder_rel
            .split('/')
            .filter(|part| !part.is_empty())
            .collect();
        let Some(date_index) = parts.iter().position(|part| is_date_folder(part)) else {
            regular_images.push(image.clone());
            continue;
        };
        let leaf_path = parts[..=date_index].join("/");
        let full_leaf_path = if normalized.is_empty() {
            leaf_path
        } else {
            format!("{normalized}/{leaf_path}")
        };
        let year = parts[date_index][..4].to_owned();
        years
            .entry(year)
            .or_default()
            .entry(full_leaf_path)
            .or_default()
            .push(image.clone());
    }
    let mut children = build_folder_tree(&regular_images, &normalized);
    for (year, leaf_map) in years {
        let mut leaf_nodes: Vec<FolderNode> = leaf_map
            .into_iter()
            .map(|(full_leaf_path, leaf_images)| {
                let name = full_leaf_path
                    .rsplit('/')
                    .next()
                    .unwrap_or(&full_leaf_path)
                    .to_owned();
                let last_mod = leaf_images
                    .iter()
                    .map(|image| image.mod_time.clone())
                    .max()
                    .unwrap_or_default();
                FolderNode {
                    name,
                    rel_path: full_leaf_path,
                    count: leaf_images.len(),
                    last_mod,
                    children: Vec::new(),
                }
            })
            .collect();
        leaf_nodes.sort_by(|left, right| {
            right
                .last_mod
                .cmp(&left.last_mod)
                .then_with(|| left.name.cmp(&right.name))
        });
        let count = leaf_nodes.iter().map(|node| node.count).sum();
        let last_mod = leaf_nodes
            .iter()
            .map(|node| node.last_mod.clone())
            .max()
            .unwrap_or_default();
        children.push(FolderNode {
            name: year,
            rel_path: String::new(),
            count,
            last_mod,
            children: leaf_nodes,
        });
    }
    children.sort_by(|left, right| {
        right
            .last_mod
            .cmp(&left.last_mod)
            .then_with(|| left.name.cmp(&right.name))
    });
    children
}

/// Builds a nested folder tree for images under `prefix` (empty = root).
pub fn build_folder_tree(images: &[GalleryImage], prefix: &str) -> Vec<FolderNode> {
    let normalized = normalize_rel_path(prefix);
    let prefix_with_slash = if normalized.is_empty() {
        String::new()
    } else {
        format!("{normalized}/")
    };
    let mut entries: Vec<(String, &GalleryImage)> = Vec::new();
    for image in images {
        let rel_path = normalize_rel_path(&image.rel_path);
        let rest = if normalized.is_empty() {
            rel_path.as_str()
        } else if rel_path == normalized {
            ""
        } else if let Some(rest) = rel_path.strip_prefix(&prefix_with_slash) {
            rest
        } else {
            continue;
        };
        if rest.contains('/') {
            entries.push((rest.to_owned(), image));
        }
    }
    build_folder_nodes(&entries, &normalized)
}

fn strict_date_segment(folder: &str) -> Option<String> {
    let parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    if parts.len() == 1 && is_date_folder(parts[0]) {
        return Some(parts[0].to_owned());
    }
    if parts.len() == 2 && parts[0] == "output" && is_date_folder(parts[1]) {
        return Some(parts[1].to_owned());
    }
    None
}

/// Builds the builtin date archive tree (year -> date folder).
pub fn build_date_archive_tree(
    images: &[GalleryImage],
    exclude_prefixes: &[String],
) -> Vec<FolderNode> {
    let excludes: Vec<String> = exclude_prefixes
        .iter()
        .map(|prefix| normalize_rel_path(prefix))
        .filter(|prefix| !prefix.is_empty())
        .collect();
    let mut years: HashMap<String, HashMap<String, (String, usize, String)>> = HashMap::new();
    for image in images {
        let rel_path = normalize_rel_path(&image.rel_path);
        if excludes
            .iter()
            .any(|prefix| rel_path == *prefix || rel_path.starts_with(&format!("{prefix}/")))
        {
            continue;
        }
        let Some((folder, _)) = rel_path.rsplit_once('/') else {
            continue;
        };
        let Some(date_segment) = strict_date_segment(folder) else {
            continue;
        };
        let year = date_segment[..4].to_owned();
        let entry = years
            .entry(year)
            .or_default()
            .entry(date_segment.clone())
            .or_insert_with(|| (folder.to_owned(), 0, String::new()));
        entry.1 += 1;
        if image.mod_time > entry.2 {
            entry.2 = image.mod_time.clone();
        }
    }
    let mut nodes: Vec<FolderNode> = years
        .into_iter()
        .map(|(year, dates)| {
            let mut children: Vec<FolderNode> = dates
                .into_iter()
                .map(|(date, (folder, count, last_mod))| FolderNode {
                    name: date,
                    rel_path: folder,
                    count,
                    last_mod,
                    children: Vec::new(),
                })
                .collect();
            children.sort_by(|left, right| {
                right
                    .last_mod
                    .cmp(&left.last_mod)
                    .then_with(|| left.name.cmp(&right.name))
            });
            let count = children.iter().map(|child| child.count).sum();
            let last_mod = children
                .iter()
                .map(|child| child.last_mod.clone())
                .max()
                .unwrap_or_default();
            FolderNode {
                name: year,
                rel_path: String::new(),
                count,
                last_mod,
                children,
            }
        })
        .collect();
    nodes.sort_by(|left, right| {
        right
            .last_mod
            .cmp(&left.last_mod)
            .then_with(|| left.name.cmp(&right.name))
    });
    nodes
}

pub fn stack_key(image: &GalleryImage) -> String {
    if !image.prompt.trim().is_empty() {
        let model = if image.model.is_empty() {
            "unknown"
        } else {
            image.model.as_str()
        };
        let prompt: String = image.prompt.chars().take(100).collect();
        format!("meta_{model}_{prompt}")
    } else if let Some((stem, ext)) = image.name.rsplit_once('.') {
        let trimmed = stem
            .trim_end_matches('_')
            .trim_end_matches(|ch: char| ch.is_ascii_digit())
            .trim_end_matches('_');
        format!("name_{trimmed}.{ext}")
    } else {
        format!("name_{}", image.name)
    }
}

fn compare_mod_time_desc(left: &GalleryImage, right: &GalleryImage) -> std::cmp::Ordering {
    let left_time = mod_time_system_time(&left.mod_time);
    let right_time = mod_time_system_time(&right.mod_time);
    match (left_time, right_time) {
        (Some(left_time), Some(right_time)) => right_time.cmp(&left_time),
        _ => right.mod_time.cmp(&left.mod_time),
    }
}

/// Mirrors Go `useImageStacks`: folds images sharing a prompt/model or filename key.
pub fn stack_images(images: &[GalleryImage], enabled: bool) -> Vec<GalleryImage> {
    if !enabled {
        return images.to_vec();
    }
    let mut groups: Vec<Vec<GalleryImage>> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for image in images {
        let key = stack_key(image);
        if let Some(&position) = index.get(&key) {
            groups[position].push(image.clone());
        } else {
            index.insert(key, groups.len());
            groups.push(vec![image.clone()]);
        }
    }
    let mut result: Vec<GalleryImage> = Vec::with_capacity(groups.len());
    for mut group in groups {
        if group.len() > 1 {
            group.sort_by(compare_mod_time_desc);
            let mut primary = group.remove(0);
            primary.stack_count = group.len() + 1;
            primary.is_stack_primary = true;
            primary.stack_children = group;
            result.push(primary);
        } else if let Some(image) = group.into_iter().next() {
            result.push(image);
        }
    }
    result.sort_by(compare_mod_time_desc);
    result
}

pub fn paginate(
    images: &[GalleryImage],
    query: &PageQuery,
    context: &PageFilterContext<'_>,
) -> PageResult {
    let mut filtered: Vec<&GalleryImage> = images
        .iter()
        .filter(|image| matches_query(image, query, context))
        .collect();
    let desc = query.sort_order == "desc";
    filtered.sort_by(|left, right| {
        let cmp = compare_images(left, right, &query.sort_by);
        if desc {
            cmp.reverse()
        } else {
            cmp
        }
    });

    let total = filtered.len();
    let stacked = if query.stacking_enabled && images.len() < 3000 {
        let owned: Vec<GalleryImage> = filtered.iter().map(|image| (*image).clone()).collect();
        Some(stack_images(&owned, true))
    } else {
        None
    };
    let visible_total = stacked.as_ref().map(Vec::len).unwrap_or(total);
    let page_size = if query.page_size == 0 {
        50
    } else {
        query.page_size.min(500)
    };
    let total_pages = if visible_total > 0 {
        visible_total.div_ceil(page_size as usize) as u32
    } else {
        0
    };
    let page = if total_pages == 0 || query.page == 0 {
        1
    } else if query.page > total_pages {
        total_pages
    } else {
        query.page
    };
    let start = ((page.saturating_sub(1)) * page_size) as usize;
    let end = (start + page_size as usize).min(visible_total);
    let items = if start < visible_total && start < end {
        if let Some(stacked) = &stacked {
            stacked[start..end].to_vec()
        } else {
            filtered[start..end]
                .iter()
                .map(|image| (*image).clone())
                .collect()
        }
    } else {
        Vec::new()
    };
    PageResult {
        items,
        total,
        page,
        page_size,
        total_pages,
        has_more: end < visible_total,
    }
}

pub fn favorite_paths(groups: &[FavoriteGroup]) -> Vec<String> {
    collect_favorite_paths(groups)
}

/// Collects distinct model / lora option labels for workbench filters.
pub fn collect_filter_options(images: &[GalleryImage]) -> (Vec<String>, Vec<String>) {
    let mut models = HashSet::new();
    let mut loras = HashSet::new();
    for image in images {
        if !image.model.trim().is_empty() {
            models.insert(image.model.trim().to_owned());
        }
        for lora in &image.loras {
            if !lora.trim().is_empty() {
                loras.insert(lora.trim().to_owned());
            }
        }
    }
    let mut models: Vec<String> = models.into_iter().collect();
    let mut loras: Vec<String> = loras.into_iter().collect();
    models.sort();
    loras.sort();
    (models, loras)
}

/// Helper for the app: normalizes a path relative to the bound root for display.
pub fn display_rel_path(root_dir: &Path, abs_path: &Path) -> String {
    relative_to_root(root_dir, abs_path).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ImageMetaCacheEntry;

    fn sample_image(rel: &str, name: &str, mod_time: &str, size: i64) -> GalleryImage {
        GalleryImage {
            name: name.to_owned(),
            rel_path: rel.to_owned(),
            mod_time: mod_time.to_owned(),
            size,
            width: 512,
            height: 512,
            ..GalleryImage::default()
        }
    }

    #[test]
    fn year_grouped_tree_groups_dates_and_keeps_regular_folders() {
        let images = vec![
            sample_image(
                "extras/2026-12-23/a.png",
                "a.png",
                "2026-12-23T10:00:00Z",
                10,
            ),
            sample_image(
                "extras/2026-12-23/b.png",
                "b.png",
                "2026-12-23T11:00:00Z",
                10,
            ),
            sample_image(
                "extras/2025-01-02/c.png",
                "c.png",
                "2025-01-02T10:00:00Z",
                10,
            ),
            sample_image("extras/outside/d.png", "d.png", "2026-12-22T10:00:00Z", 10),
        ];
        let tree = build_year_grouped_tree(&images, "extras");
        assert_eq!(tree.len(), 3);
        let year_2026 = tree.iter().find(|node| node.name == "2026").unwrap();
        assert!(year_2026.rel_path.is_empty());
        assert_eq!(year_2026.count, 2);
        assert_eq!(year_2026.children.len(), 1);
        assert_eq!(year_2026.children[0].name, "2026-12-23");
        assert_eq!(year_2026.children[0].rel_path, "extras/2026-12-23");
        assert_eq!(year_2026.children[0].count, 2);
        let year_2025 = tree.iter().find(|node| node.name == "2025").unwrap();
        assert_eq!(year_2025.children[0].name, "2025-01-02");
        let outside = tree.iter().find(|node| node.name == "outside").unwrap();
        assert_eq!(outside.rel_path, "extras/outside");
        assert_eq!(outside.count, 1);
    }

    #[test]
    fn normalizes_asset_keys() {
        assert_eq!(
            normalize_asset_key("models/My_Model-v1.safetensors"),
            "my model v1"
        );
        assert_eq!(normalize_asset_key("  DreamShaper_8  "), "dreamshaper 8");
    }

    #[test]
    fn extracts_date_key_from_folder_or_mtime() {
        let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        assert_eq!(extract_date_key("2026-12-23/a.png", time), "2026-12-23");
        let fallback = extract_date_key("misc/a.png", time);
        assert!(fallback.len() == 10 && is_date_folder(&fallback));
        let image = sample_image("2026-12-23/a.png", "a.png", "2026-12-20T00:00:00Z", 10);
        assert_eq!(image_date_key(&image), "2026-12-23");
        assert!(matches_date_preset("", "all", "", ""));
        assert!(!matches_date_preset("", "today", "", ""));
    }

    #[test]
    fn sorts_and_paginates() {
        let images = vec![
            sample_image("a.png", "a.png", "2026-12-20T00:00:00Z", 10),
            sample_image("b.png", "b.png", "2026-12-22T00:00:00Z", 30),
            sample_image("c.png", "c.png", "2026-12-21T00:00:00Z", 20),
        ];
        let tags: Vec<Tag> = Vec::new();
        let image_tags: ImageTagsMap = Default::default();
        let notes: ImageNotesMap = Default::default();
        let favorites: Vec<FavoriteGroup> = Vec::new();
        let context = PageFilterContext {
            favorites: &favorites,
            image_tags: &image_tags,
            tags: &tags,
            notes: &notes,
        };
        let query = PageQuery {
            page_size: 2,
            ..PageQuery::default()
        };
        let result = paginate(&images, &query, &context);
        assert_eq!(result.total, 3);
        assert_eq!(result.total_pages, 2);
        assert!(result.has_more);
        assert_eq!(result.items[0].rel_path, "b.png");
        assert_eq!(result.items[1].rel_path, "c.png");

        let page2 = PageQuery {
            page: 2,
            page_size: 2,
            sort_by: "size".into(),
            sort_order: "asc".into(),
            ..PageQuery::default()
        };
        let result2 = paginate(&images, &page2, &context);
        assert_eq!(result2.items.len(), 1);
        assert_eq!(result2.items[0].rel_path, "b.png");
        assert!(!result2.has_more);
    }

    #[test]
    fn search_matches_fields_without_cached_search_text() {
        let mut image = sample_image("2026-12-23/cat.png", "cat.png", "2026-12-23T01:00:00Z", 100);
        image.prompt = "a cute cat".into();
        image.negative = "bad hands".into();
        image.sampler = "euler_ancestral".into();
        image.width = 1024;
        image.height = 1344;
        image.loras = vec!["starLora_v2".into()];
        image.search_text.clear();
        let favorites: Vec<FavoriteGroup> = Vec::new();
        let image_tags: ImageTagsMap = Default::default();
        let tags: Vec<Tag> = Vec::new();
        let notes: ImageNotesMap = Default::default();
        let context = PageFilterContext {
            favorites: &favorites,
            image_tags: &image_tags,
            tags: &tags,
            notes: &notes,
        };
        for query in ["bad hands", "euler_ancestral", "1024x1344", "starlora_v2"] {
            let page_query = PageQuery {
                search_query: query.into(),
                ..PageQuery::default()
            };
            assert_eq!(
                paginate(std::slice::from_ref(&image), &page_query, &context).total,
                1,
                "query {query} should match"
            );
        }
    }

    #[test]
    fn filters_by_search_model_and_date() {
        let mut image = sample_image("2026-12-23/cat.png", "cat.png", "2026-12-23T01:00:00Z", 100);
        image.model = "dreamShaper_8".into();
        image.prompt = "a cute cat".into();
        let tags: Vec<Tag> = Vec::new();
        let favorites: Vec<FavoriteGroup> = Vec::new();
        let mut image_tags: ImageTagsMap = Default::default();
        image_tags.insert("2026-12-23/cat.png".into(), vec!["t1".into()]);
        let mut notes: ImageNotesMap = Default::default();
        notes.insert("2026-12-23/cat.png".into(), "favorite shot".into());
        let context = PageFilterContext {
            favorites: &favorites,
            image_tags: &image_tags,
            tags: &tags,
            notes: &notes,
        };
        let images = vec![image];

        let by_search = PageQuery {
            search_query: "CUTE".into(),
            ..PageQuery::default()
        };
        assert_eq!(paginate(&images, &by_search, &context).total, 1);
        let by_note = PageQuery {
            search_query: "favorite".into(),
            ..PageQuery::default()
        };
        assert_eq!(paginate(&images, &by_note, &context).total, 1);
        let by_model = PageQuery {
            active_model_filter: "dreamshaper 8".into(),
            ..PageQuery::default()
        };
        assert_eq!(paginate(&images, &by_model, &context).total, 1);
        let by_tag = PageQuery {
            active_tag_id: "t1".into(),
            ..PageQuery::default()
        };
        assert_eq!(paginate(&images, &by_tag, &context).total, 1);
        let by_scope = PageQuery {
            scope_rel_path: "2026-12-23".into(),
            ..PageQuery::default()
        };
        assert_eq!(paginate(&images, &by_scope, &context).total, 1);
        let outside_scope = PageQuery {
            scope_rel_path: "other".into(),
            ..PageQuery::default()
        };
        assert_eq!(paginate(&images, &outside_scope, &context).total, 0);
        let today = PageQuery {
            active_date_preset: "today".into(),
            ..PageQuery::default()
        };
        let today_total = paginate(&images, &today, &context).total;
        let actual_today = Local::now().date_naive().format("%Y-%m-%d").to_string();
        assert_eq!(
            today_total,
            if actual_today == "2026-12-23" { 1 } else { 0 }
        );
    }

    #[test]
    fn scans_managed_files_with_cache_metadata() {
        let base = std::env::temp_dir().join(format!("comfy-gallery-test-{}", std::process::id()));
        let output = base.join("output");
        let day = output.join("2026-12-23");
        std::fs::create_dir_all(&day).unwrap();
        std::fs::write(day.join("a.png"), b"fake").unwrap();
        std::fs::write(day.join("ignore.txt"), b"fake").unwrap();
        std::fs::create_dir_all(output.join("comfy-manager-rs")).unwrap();
        std::fs::write(output.join("comfy-manager-rs").join("skip.png"), b"fake").unwrap();

        let mut cache: ImageMetaCache = Default::default();
        let mod_time = std::fs::metadata(day.join("a.png"))
            .unwrap()
            .modified()
            .unwrap();
        cache.insert(
            "output/2026-12-23/a.png".to_owned(),
            ImageMetaCacheEntry {
                name: "a.png".into(),
                rel_path: "output/2026-12-23/a.png".into(),
                mod_time: format_rfc3339_nano(mod_time),
                size: 4,
                width: 1024,
                height: 768,
                model: "modelX".into(),
                positive: "hello".into(),
                ..ImageMetaCacheEntry::default()
            },
        );
        let images = scan_gallery(&base, &output, None, &[], &cache);
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].rel_path, "output/2026-12-23/a.png");
        assert_eq!(images[0].width, 1024);
        assert_eq!(images[0].model, "modelX");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn stack_key_matches_go_filename_heuristic() {
        let mut image = sample_image("a.png", "ComfyUI_00001_.png", "2026-12-23T00:00:00Z", 1);
        assert_eq!(stack_key(&image), "name_ComfyUI.png");
        image.name = "foo_001_002.png".into();
        assert_eq!(stack_key(&image), "name_foo_001.png");
        image.name = "foo_123.png".into();
        assert_eq!(stack_key(&image), "name_foo.png");
        image.name = "stray_root.png".into();
        assert_eq!(stack_key(&image), "name_stray_root.png");
        image.name = "noext".into();
        assert_eq!(stack_key(&image), "name_noext");
        image.prompt = "a cat".into();
        image.model = "modelX".into();
        assert_eq!(stack_key(&image), "meta_modelX_a cat");
    }

    #[test]
    fn paginate_folds_stacks_when_enabled() {
        let context = PageFilterContext {
            favorites: &[],
            image_tags: &Default::default(),
            tags: &[],
            notes: &Default::default(),
        };
        let mut first = sample_image("a.png", "ComfyUI_00001_.png", "2026-12-23T10:00:00Z", 1);
        first.prompt = "same prompt".into();
        first.model = "modelX".into();
        let mut second = sample_image("b.png", "ComfyUI_00002_.png", "2026-12-23T11:00:00Z", 1);
        second.prompt = "same prompt".into();
        second.model = "modelX".into();
        let third = sample_image("c.png", "other.png", "2026-12-23T09:00:00Z", 1);
        let images = vec![first, second, third];
        let query = PageQuery {
            stacking_enabled: true,
            ..PageQuery::default()
        };
        let result = paginate(&images, &query, &context);
        assert_eq!(result.total, 3);
        assert_eq!(result.items.len(), 2);
        assert_eq!(result.total_pages, 1);
        let primary = result
            .items
            .iter()
            .find(|item| item.is_stack_primary)
            .expect("stack primary");
        assert_eq!(primary.stack_count, 2);
        assert_eq!(primary.rel_path, "b.png");
        assert_eq!(primary.stack_children.len(), 1);
        assert_eq!(primary.stack_children[0].rel_path, "a.png");
        let disabled = paginate(&images, &PageQuery::default(), &context);
        assert_eq!(disabled.items.len(), 3);
    }

    #[test]
    fn advanced_filters_match_date_size_and_dimensions() {
        let context = PageFilterContext {
            favorites: &[],
            image_tags: &Default::default(),
            tags: &[],
            notes: &Default::default(),
        };
        let mut small = sample_image("2026-12-20/a.png", "a.png", "2026-12-20T10:00:00Z", 1024);
        small.width = 512;
        small.height = 512;
        let mut large = sample_image(
            "2026-12-23/b.png",
            "b.png",
            "2026-12-23T10:00:00Z",
            5 * 1024 * 1024,
        );
        large.width = 2048;
        large.height = 2048;
        let images = vec![small, large];
        let by_date = PageQuery {
            filter_date_start: "2026-12-22".into(),
            filter_date_end: "2026-12-24".into(),
            ..PageQuery::default()
        };
        assert_eq!(paginate(&images, &by_date, &context).total, 1);
        let by_size = PageQuery {
            filter_size_min_mb: Some(1.0),
            ..PageQuery::default()
        };
        assert_eq!(paginate(&images, &by_size, &context).total, 1);
        let by_dims = PageQuery {
            filter_min_width: Some(1024),
            filter_min_height: Some(1024),
            ..PageQuery::default()
        };
        assert_eq!(paginate(&images, &by_dims, &context).total, 1);
    }

    #[test]
    fn default_root_excludes_custom_roots_and_strict_dates() {
        let context = PageFilterContext {
            favorites: &[],
            image_tags: &Default::default(),
            tags: &[],
            notes: &Default::default(),
        };
        let images = vec![
            sample_image(
                "extras/outside/extra_shot.png",
                "extra_shot.png",
                "2026-12-23T10:00:00Z",
                1,
            ),
            sample_image(
                "output/2026-12-20/ComfyUI_00004_.png",
                "ComfyUI_00004_.png",
                "2026-12-20T10:00:00Z",
                1,
            ),
            sample_image(
                "stray_root.png",
                "stray_root.png",
                "2026-12-23T10:00:00Z",
                1,
            ),
        ];
        let excluded = PageQuery {
            excluded_prefixes: vec!["extras".into()],
            exclude_strict_date_folders: true,
            ..PageQuery::default()
        };
        assert_eq!(paginate(&images, &excluded, &context).total, 1);
        let prefix_only = PageQuery {
            excluded_prefixes: vec!["extras".into()],
            ..PageQuery::default()
        };
        assert_eq!(paginate(&images, &prefix_only, &context).total, 2);
    }

    #[test]
    fn archive_root_only_includes_strict_date_folders() {
        let context = PageFilterContext {
            favorites: &[],
            image_tags: &Default::default(),
            tags: &[],
            notes: &Default::default(),
        };
        let images = vec![
            sample_image(
                "extras/outside/extra_shot.png",
                "extra_shot.png",
                "2026-12-23T10:00:00Z",
                1,
            ),
            sample_image(
                "output/2026-12-20/ComfyUI_00004_.png",
                "ComfyUI_00004_.png",
                "2026-12-20T10:00:00Z",
                1,
            ),
            sample_image(
                "output/多人/ComfyUI_00005_.png",
                "ComfyUI_00005_.png",
                "2026-12-20T10:00:00Z",
                1,
            ),
            sample_image(
                "2026-12-22/ComfyUI_00006_.png",
                "ComfyUI_00006_.png",
                "2026-12-22T10:00:00Z",
                1,
            ),
            sample_image(
                "stray_root.png",
                "stray_root.png",
                "2026-12-23T10:00:00Z",
                1,
            ),
        ];
        let archive = PageQuery {
            excluded_prefixes: vec!["output/多人".into()],
            only_strict_date_folders: true,
            ..PageQuery::default()
        };
        assert_eq!(paginate(&images, &archive, &context).total, 2);
    }

    #[test]
    fn builds_folder_tree_and_date_archive() {
        let images = vec![
            sample_image(
                "output/2026-12-23/a.png",
                "a.png",
                "2026-12-23T10:00:00Z",
                1,
            ),
            sample_image(
                "output/2026-12-23/b.png",
                "b.png",
                "2026-12-23T11:00:00Z",
                1,
            ),
            sample_image(
                "output/2026-12-22/c.png",
                "c.png",
                "2026-12-22T10:00:00Z",
                1,
            ),
            sample_image(
                "extras/2026-12-23/d.png",
                "d.png",
                "2026-12-23T12:00:00Z",
                1,
            ),
        ];
        let tree = build_folder_tree(&images, "");
        assert_eq!(tree.len(), 2);
        let output = tree.iter().find(|node| node.name == "output").unwrap();
        assert_eq!(output.count, 3);
        assert_eq!(output.children.len(), 2);
        let day = output
            .children
            .iter()
            .find(|node| node.name == "2026-12-23")
            .unwrap();
        assert_eq!(day.count, 2);
        assert_eq!(day.rel_path, "output/2026-12-23");
        let archive = build_date_archive_tree(&images, &["extras".into()]);
        assert_eq!(archive.len(), 1);
        assert_eq!(archive[0].name, "2026");
        assert_eq!(archive[0].children.len(), 2);
        assert_eq!(archive[0].count, 3);
    }
}
