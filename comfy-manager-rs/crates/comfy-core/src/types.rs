use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub type ImageMetaCache = BTreeMap<String, ImageMetaCacheEntry>;
pub type ImageTagsMap = BTreeMap<String, Vec<String>>;
pub type ImageNotesMap = BTreeMap<String, String>;

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_zero_i32(value: &i32) -> bool {
    *value == 0
}

fn is_zero_u32(value: &u32) -> bool {
    *value == 0
}

pub const METADATA_PARSER_VERSION: u32 = 1;

/// Mirrors Go `ImageMetaCacheEntry` JSON shape (camelCase, omitempty on most fields).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ImageMetaCacheEntry {
    pub name: String,
    pub rel_path: String,
    pub mod_time: String,
    pub size: i64,
    pub width: u32,
    pub height: u32,
    #[serde(skip_serializing_if = "is_false")]
    pub metadata_scanned: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub has_metadata: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub has_workflow: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub positive: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub negative: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sampler: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub loras: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub search_text: String,
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub metadata_version: u32,
}

impl ImageMetaCacheEntry {
    pub fn matches_file(&self, mod_time: &str, size: i64) -> bool {
        self.mod_time == mod_time && self.size == size && !self.needs_parser_refresh()
    }

    pub fn needs_parser_refresh(&self) -> bool {
        self.metadata_version < METADATA_PARSER_VERSION
            && (self.positive.trim().is_empty() || self.positive.contains("<lora:"))
    }
}

/// Mirrors Go `ImageFile`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ImageFile {
    pub name: String,
    pub path: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub thumb_path: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub preview_path: String,
    pub rel_path: String,
    pub mod_time: String,
    pub size: i64,
    pub width: u32,
    pub height: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub prompt: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub loras: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub search_text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PromptCandidateDebug {
    pub text: String,
    pub score: i32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source_node_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source_class: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source_title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source_key: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub strategy: String,
    #[serde(skip_serializing_if = "is_zero_usize")]
    pub depth: usize,
}

fn is_zero_usize(value: &usize) -> bool {
    *value == 0
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PromptSelectionDebug {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub selected_text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub strategy: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source_node_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source_class: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source_title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source_key: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<PromptCandidateDebug>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PromptDebugInfo {
    pub positive: PromptSelectionDebug,
    pub negative: PromptSelectionDebug,
}

/// Mirrors Go `ImageMetadata`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ImageMetadata {
    pub rel_path: String,
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub has_metadata: bool,
    pub prompt: String,
    pub workflow: String,
    pub positive: String,
    pub negative: String,
    pub model: String,
    pub sampler: String,
    pub scheduler: String,
    pub seed: String,
    pub steps: String,
    pub cfg: String,
    pub loras: Vec<String>,
    pub node_count: usize,
    pub extra_fields: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_debug: Option<PromptDebugInfo>,
}

/// Mirrors Go `Settings`. Unknown fields are preserved through `extra` so that fields owned by
/// not-yet-ported features (shortcutSettings, utilityMenu, ...) survive round-trips.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub trash_retention_days: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub root_dir: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub output_dir: String,
    #[serde(skip_serializing_if = "is_false")]
    pub output_configured: bool,
    #[serde(skip_serializing_if = "is_zero_i32")]
    pub path_version: i32,
    #[serde(skip_serializing_if = "is_false")]
    pub always_on_top: bool,
    pub wallpaper: crate::appearance::WallpaperConfig,
    pub user_profile: crate::appearance::UserProfile,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            trash_retention_days: 30,
            root_dir: String::new(),
            output_dir: String::new(),
            output_configured: false,
            path_version: 0,
            always_on_top: false,
            wallpaper: crate::appearance::default_wallpaper_config(),
            user_profile: crate::appearance::default_user_profile(),
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct DirectoryBinding {
    pub root_dir: String,
    pub output_dir: String,
    pub output_rel_path: String,
    pub configured: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct FavoriteGroup {
    pub id: String,
    pub name: String,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FavoriteGroupsStore {
    #[serde(default)]
    pub groups: Vec<FavoriteGroup>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Tag {
    pub id: String,
    pub name: String,
    pub color: String,
    pub category: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomRoot {
    pub id: String,
    pub name: String,
    pub path: String,
    pub icon: String,
    #[serde(default)]
    pub order: i32,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub is_builtin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomRootsStore {
    #[serde(default)]
    pub version: i32,
    #[serde(default)]
    pub roots: Vec<CustomRoot>,
}

/// Mirrors Go `PromptLibraryEntry` (snake_case JSON keys).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PromptLibraryEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub subcategory: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub text_en: String,
    #[serde(default)]
    pub text_zh: String,
    #[serde(default)]
    pub preview: String,
    #[serde(default)]
    pub extra_id: String,
    #[serde(default)]
    pub search_text: String,
}

impl PromptLibraryEntry {
    pub fn normalize(mut self) -> Self {
        let trim = |value: &mut String| {
            let trimmed = value.trim();
            if trimmed.len() != value.len() {
                *value = trimmed.to_owned();
            }
        };
        trim(&mut self.id);
        trim(&mut self.source);
        trim(&mut self.category);
        trim(&mut self.subcategory);
        trim(&mut self.scope);
        trim(&mut self.text_en);
        trim(&mut self.text_zh);
        trim(&mut self.preview);
        trim(&mut self.extra_id);
        trim(&mut self.search_text);
        if self.search_text.is_empty() {
            self.search_text = [
                self.source.as_str(),
                self.category.as_str(),
                self.subcategory.as_str(),
                self.scope.as_str(),
                self.text_en.as_str(),
                self.text_zh.as_str(),
            ]
            .join(" ")
            .trim()
            .to_lowercase();
        }
        self
    }
}

pub const DEFAULT_FAVORITE_GROUP_ID: &str = "default";
pub const DEFAULT_FAVORITE_GROUP_NAME: &str = "Default Favorites";
pub const PATH_VERSION_ROOT_RELATIVE: i32 = 2;
pub const DEFAULT_TRASH_RETENTION_DAYS: i64 = 30;
pub const CUSTOM_PROMPT_SOURCE: &str = "我的词库";
pub const IMPORTED_PROMPT_SOURCE: &str = "外部导入";
pub const CUSTOM_ROOTS_VERSION: i32 = 3;
