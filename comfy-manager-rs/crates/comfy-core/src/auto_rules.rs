use std::path::Path;

use anyhow::Result;
use chrono::{Local, SecondsFormat};
use serde::{Deserialize, Serialize};

use crate::cache::{load_image_meta_cache, save_image_meta_cache};
use crate::gallery::{normalize_search_value, GalleryImage};
use crate::library::{
    generated_id, load_favorite_groups, load_image_notes, load_image_tags, load_tags,
    save_favorite_groups, save_image_notes, save_image_tags, save_tags,
};
use crate::paths::{normalize_rel_path, relative_to_root, resolve_root_path};
use crate::store::{read_json, write_json_atomic};
use crate::types::{FavoriteGroup, Tag};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoRuleCondition {
    pub field: String,
    pub operator: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoRuleAction {
    #[serde(rename = "type")]
    pub action_type: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoRule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub match_mode: String,
    pub conditions: Vec<AutoRuleCondition>,
    pub actions: Vec<AutoRuleAction>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub last_run_at: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub last_match_count: usize,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub last_status: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub last_error: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub created_at: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub updated_at: String,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoRulesStore {
    pub enabled: bool,
    pub rules: Vec<AutoRule>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoRulesRunProgress {
    pub source: String,
    pub stage: String,
    pub running: bool,
    pub total_count: usize,
    pub processed_count: usize,
    pub matched_count: usize,
    pub updated_count: usize,
    pub error_count: usize,
    pub current_rel_path: String,
    pub current_rule_name: String,
    pub ran_at: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoRulesRunSummary {
    pub total_count: usize,
    pub processed_count: usize,
    pub matched_count: usize,
    pub updated_count: usize,
    pub error_count: usize,
    pub ran_at: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

pub const AUTO_RULE_FIELDS: &[&str] = &[
    "model",
    "sampler",
    "lora",
    "dimensions",
    "filename",
    "prompt",
    "negative",
];
pub const AUTO_RULE_OPERATORS: &[&str] = &["contains", "equals", "starts_with", "ends_with"];
pub const AUTO_RULE_ACTION_TYPES: &[&str] = &["add_tag", "add_favorite_group", "move_to_folder"];

pub fn auto_rules_file(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("auto-rules.json")
}

fn now_rfc3339() -> String {
    Local::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}

pub fn normalize_auto_rule_condition(condition: AutoRuleCondition) -> AutoRuleCondition {
    let field = condition.field.trim().to_ascii_lowercase();
    let field = if AUTO_RULE_FIELDS.contains(&field.as_str()) {
        field
    } else {
        "model".to_owned()
    };
    let operator = condition.operator.trim().to_ascii_lowercase();
    let operator = if AUTO_RULE_OPERATORS.contains(&operator.as_str()) {
        operator
    } else {
        "contains".to_owned()
    };
    AutoRuleCondition {
        field,
        operator,
        value: condition.value,
    }
}

pub fn normalize_auto_rule_action(action: AutoRuleAction) -> AutoRuleAction {
    let action_type = action.action_type.trim().to_ascii_lowercase();
    let action_type = if AUTO_RULE_ACTION_TYPES.contains(&action_type.as_str()) {
        action_type
    } else {
        "add_tag".to_owned()
    };
    AutoRuleAction {
        action_type,
        value: action.value,
    }
}

pub fn normalize_auto_rule(rule: AutoRule) -> AutoRule {
    let mut normalized = AutoRule {
        id: rule.id.trim().to_owned(),
        name: rule.name,
        enabled: rule.enabled,
        match_mode: rule.match_mode.trim().to_ascii_lowercase(),
        conditions: Vec::new(),
        actions: Vec::new(),
        last_run_at: rule.last_run_at.trim().to_owned(),
        last_match_count: rule.last_match_count,
        last_status: rule.last_status.trim().to_owned(),
        last_error: rule.last_error,
        created_at: rule.created_at.trim().to_owned(),
        updated_at: rule.updated_at.trim().to_owned(),
    };
    if normalized.match_mode != "any" {
        normalized.match_mode = "all".to_owned();
    }
    if normalized.last_status.is_empty() {
        normalized.last_status = "idle".to_owned();
    }
    for condition in rule.conditions {
        let next = normalize_auto_rule_condition(condition);
        if !next.value.is_empty() {
            normalized.conditions.push(next);
        }
    }
    for action in rule.actions {
        let next = normalize_auto_rule_action(action);
        if !next.value.is_empty() {
            normalized.actions.push(next);
        }
    }
    normalized
}

pub fn normalize_auto_rules_store(store: AutoRulesStore) -> AutoRulesStore {
    let mut rules = Vec::new();
    for rule in store.rules {
        let next = normalize_auto_rule(rule);
        if next.name.trim().is_empty() || next.conditions.is_empty() || next.actions.is_empty() {
            continue;
        }
        rules.push(next);
    }
    AutoRulesStore {
        enabled: store.enabled,
        rules,
    }
}

pub fn default_auto_rules_store() -> AutoRulesStore {
    let now = now_rfc3339();
    let rule = |id: &str,
                name: &str,
                enabled: bool,
                field: &str,
                operator: &str,
                value: &str,
                action_type: &str,
                action_value: &str| AutoRule {
        id: id.to_owned(),
        name: name.to_owned(),
        enabled,
        match_mode: "all".to_owned(),
        conditions: vec![AutoRuleCondition {
            field: field.to_owned(),
            operator: operator.to_owned(),
            value: value.to_owned(),
        }],
        actions: vec![AutoRuleAction {
            action_type: action_type.to_owned(),
            value: action_value.to_owned(),
        }],
        last_status: "idle".to_owned(),
        created_at: now.clone(),
        updated_at: now.clone(),
        ..AutoRule::default()
    };
    AutoRulesStore {
        enabled: true,
        rules: vec![
            rule(
                "default-rule-pony-tag",
                "Pony Auto Tag",
                true,
                "model",
                "contains",
                "pony",
                "add_tag",
                "Pony",
            ),
            rule(
                "default-rule-sdxl-tag",
                "SDXL Auto Tag",
                true,
                "model",
                "contains",
                "sdxl",
                "add_tag",
                "SDXL",
            ),
            rule(
                "default-rule-detail-lora",
                "Detail LoRA Auto Tag",
                true,
                "lora",
                "contains",
                "detail",
                "add_tag",
                "Detail Boost",
            ),
            rule(
                "default-rule-euler-tag",
                "Euler a Auto Tag",
                true,
                "sampler",
                "equals",
                "Euler a",
                "add_tag",
                "Euler a",
            ),
            rule(
                "default-rule-portrait-folder",
                "Portrait Folder Rule",
                false,
                "dimensions",
                "equals",
                "1024x1536",
                "move_to_folder",
                "Auto Archive/Portrait",
            ),
            rule(
                "default-rule-landscape-folder",
                "Landscape Folder Rule",
                false,
                "dimensions",
                "equals",
                "1536x1024",
                "move_to_folder",
                "Auto Archive/Landscape",
            ),
        ],
    }
}

pub fn load_auto_rules_store(data_dir: &Path) -> AutoRulesStore {
    match read_json::<AutoRulesStore>(&auto_rules_file(data_dir)) {
        Ok(Some(store)) => {
            let normalized = normalize_auto_rules_store(store.clone());
            if normalized != store {
                let _ = save_auto_rules_store(data_dir, &normalized);
            }
            normalized
        }
        Ok(None) => {
            let store = default_auto_rules_store();
            let _ = save_auto_rules_store(data_dir, &store);
            store
        }
        Err(_) => default_auto_rules_store(),
    }
}

pub fn save_auto_rules_store(data_dir: &Path, store: &AutoRulesStore) -> Result<()> {
    let normalized = normalize_auto_rules_store(store.clone());
    write_json_atomic(&auto_rules_file(data_dir), &normalized)
}

pub fn set_auto_rules_enabled(data_dir: &Path, enabled: bool) -> Result<AutoRulesStore> {
    let mut store = load_auto_rules_store(data_dir);
    store.enabled = enabled;
    save_auto_rules_store(data_dir, &store)?;
    Ok(store)
}

pub fn create_auto_rule(data_dir: &Path, rule: AutoRule) -> Result<AutoRule> {
    let mut store = load_auto_rules_store(data_dir);
    let mut next = normalize_auto_rule(rule);
    if next.name.trim().is_empty() {
        anyhow::bail!("规则名称不能为空");
    }
    if next.conditions.is_empty() {
        anyhow::bail!("至少需要一个有效条件");
    }
    if next.actions.is_empty() {
        anyhow::bail!("至少需要一个有效动作");
    }
    let now = now_rfc3339();
    next.id = generated_id("rule");
    next.created_at = now.clone();
    next.updated_at = now;
    next.last_status = "idle".to_owned();
    next.last_run_at.clear();
    next.last_match_count = 0;
    next.last_error.clear();
    store.rules.insert(0, next.clone());
    save_auto_rules_store(data_dir, &store)?;
    Ok(next)
}

pub fn update_auto_rule(data_dir: &Path, rule: AutoRule) -> Result<AutoRule> {
    let mut store = load_auto_rules_store(data_dir);
    let mut next = normalize_auto_rule(rule);
    if next.id.is_empty() {
        anyhow::bail!("规则 ID 不能为空");
    }
    if next.name.trim().is_empty() {
        anyhow::bail!("规则名称不能为空");
    }
    if next.conditions.is_empty() {
        anyhow::bail!("至少需要一个有效条件");
    }
    if next.actions.is_empty() {
        anyhow::bail!("至少需要一个有效动作");
    }
    let Some(index) = store.rules.iter().position(|item| item.id == next.id) else {
        anyhow::bail!("未找到要更新的规则");
    };
    next.created_at = store.rules[index].created_at.clone();
    next.last_run_at = store.rules[index].last_run_at.clone();
    next.last_match_count = store.rules[index].last_match_count;
    next.last_status = store.rules[index].last_status.clone();
    next.last_error = store.rules[index].last_error.clone();
    next.updated_at = now_rfc3339();
    store.rules[index] = next.clone();
    save_auto_rules_store(data_dir, &store)?;
    Ok(next)
}

pub fn delete_auto_rule(data_dir: &Path, id: &str) -> Result<()> {
    let mut store = load_auto_rules_store(data_dir);
    let before = store.rules.len();
    store.rules.retain(|rule| rule.id != id);
    if store.rules.len() == before {
        anyhow::bail!("未找到要删除的规则");
    }
    save_auto_rules_store(data_dir, &store)
}

pub struct AutoRuleMatchContext<'a> {
    pub file_name: &'a str,
    pub width: u32,
    pub height: u32,
    pub model: &'a str,
    pub sampler: &'a str,
    pub loras: &'a [String],
    pub prompt: &'a str,
    pub negative: &'a str,
}

impl<'a> AutoRuleMatchContext<'a> {
    pub fn from_image(image: &'a GalleryImage) -> Self {
        Self {
            file_name: &image.name,
            width: image.width,
            height: image.height,
            model: &image.model,
            sampler: &image.sampler,
            loras: &image.loras,
            prompt: &image.prompt,
            negative: &image.negative,
        }
    }
}

fn field_value<'a>(ctx: &'a AutoRuleMatchContext<'a>, field: &str) -> String {
    match field {
        "model" => ctx.model.to_owned(),
        "sampler" => ctx.sampler.to_owned(),
        "lora" => ctx.loras.join("\n"),
        "dimensions" => {
            if ctx.width > 0 && ctx.height > 0 {
                format!("{}x{}", ctx.width, ctx.height)
            } else {
                String::new()
            }
        }
        "filename" => ctx.file_name.to_owned(),
        "prompt" => ctx.prompt.to_owned(),
        "negative" => ctx.negative.to_owned(),
        _ => String::new(),
    }
}

pub fn matches_auto_rule_condition(
    ctx: &AutoRuleMatchContext<'_>,
    condition: &AutoRuleCondition,
) -> bool {
    let left = normalize_search_value(&field_value(ctx, &condition.field));
    let right = normalize_search_value(&condition.value);
    if left.is_empty() || right.is_empty() {
        return false;
    }
    match condition.operator.as_str() {
        "equals" => left == right,
        "starts_with" => left.starts_with(&right),
        "ends_with" => left.ends_with(&right),
        _ => left.contains(&right),
    }
}

pub fn matches_auto_rule(ctx: &AutoRuleMatchContext<'_>, rule: &AutoRule) -> bool {
    if rule.conditions.is_empty() {
        return false;
    }
    if rule.match_mode == "any" {
        rule.conditions
            .iter()
            .any(|condition| matches_auto_rule_condition(ctx, condition))
    } else {
        rule.conditions
            .iter()
            .all(|condition| matches_auto_rule_condition(ctx, condition))
    }
}

pub fn ensure_tag_assigned(data_dir: &Path, rel_path: &str, tag_name: &str) -> Result<bool> {
    let normalized_path = normalize_rel_path(rel_path);
    let trimmed_name = tag_name.trim();
    if normalized_path.is_empty() || trimmed_name.is_empty() {
        anyhow::bail!("tag target is invalid");
    }
    let mut tags = load_tags(data_dir);
    let tag_id = match tags
        .iter()
        .find(|tag| tag.name.trim().eq_ignore_ascii_case(trimmed_name))
    {
        Some(tag) => tag.id.clone(),
        None => {
            let new_tag = Tag {
                id: generated_id("tag"),
                name: trimmed_name.to_owned(),
                color: "#64748b".to_owned(),
                category: "default".to_owned(),
            };
            let id = new_tag.id.clone();
            tags.push(new_tag);
            save_tags(data_dir, &tags)?;
            id
        }
    };
    let mut image_tags = load_image_tags(data_dir);
    let current = image_tags.entry(normalized_path).or_default();
    if current.iter().any(|id| id == &tag_id) {
        return Ok(false);
    }
    current.push(tag_id);
    save_image_tags(data_dir, &image_tags)?;
    Ok(true)
}

pub fn ensure_favorite_group_assigned(
    data_dir: &Path,
    rel_path: &str,
    group_name: &str,
) -> Result<bool> {
    let normalized_path = normalize_rel_path(rel_path);
    let trimmed_name = group_name.trim();
    if normalized_path.is_empty() || trimmed_name.is_empty() {
        anyhow::bail!("favorite group target is invalid");
    }
    let mut groups = load_favorite_groups(data_dir);
    let index = match groups
        .iter()
        .position(|group| group.name.trim().eq_ignore_ascii_case(trimmed_name))
    {
        Some(index) => index,
        None => {
            groups.push(FavoriteGroup {
                id: generated_id("group"),
                name: trimmed_name.to_owned(),
                paths: Vec::new(),
            });
            groups.len() - 1
        }
    };
    if groups[index]
        .paths
        .iter()
        .any(|path| path == &normalized_path)
    {
        return Ok(false);
    }
    groups[index].paths.push(normalized_path);
    groups[index].paths.sort();
    groups[index].paths.dedup();
    save_favorite_groups(data_dir, groups)?;
    Ok(true)
}

fn remap_managed_image_references(
    data_dir: &Path,
    old_rel_path: &str,
    new_rel_path: &str,
) -> Result<()> {
    let old_rel_path = normalize_rel_path(old_rel_path);
    let new_rel_path = normalize_rel_path(new_rel_path);
    if old_rel_path.is_empty() || new_rel_path.is_empty() || old_rel_path == new_rel_path {
        return Ok(());
    }
    let mut image_tags = load_image_tags(data_dir);
    if let Some(tag_ids) = image_tags.remove(&old_rel_path) {
        let entry = image_tags.entry(new_rel_path.clone()).or_default();
        for id in tag_ids {
            if !entry.contains(&id) {
                entry.push(id);
            }
        }
        save_image_tags(data_dir, &image_tags)?;
    }
    let mut notes = load_image_notes(data_dir);
    if let Some(note) = notes.remove(&old_rel_path) {
        if notes
            .get(&new_rel_path)
            .map(|value| value.trim().is_empty())
            .unwrap_or(true)
        {
            notes.insert(new_rel_path.clone(), note);
        }
        save_image_notes(data_dir, &notes)?;
    }
    let mut groups = load_favorite_groups(data_dir);
    let mut groups_changed = false;
    for group in &mut groups {
        let mut replaced = false;
        for path in &mut group.paths {
            if path == &old_rel_path {
                *path = new_rel_path.clone();
                replaced = true;
            }
        }
        if replaced {
            group.paths.sort();
            group.paths.dedup();
            groups_changed = true;
        }
    }
    if groups_changed {
        save_favorite_groups(data_dir, groups)?;
    }
    let mut cache = load_image_meta_cache(data_dir);
    if let Some(mut entry) = cache.remove(&old_rel_path) {
        entry.rel_path = new_rel_path.clone();
        entry.name = new_rel_path
            .rsplit('/')
            .next()
            .unwrap_or(&new_rel_path)
            .to_owned();
        cache.insert(new_rel_path, entry);
        save_image_meta_cache(data_dir, &cache)?;
    }
    Ok(())
}

pub fn move_managed_image_to_folder(
    root_dir: &Path,
    data_dir: &Path,
    rel_path: &str,
    target_folder: &str,
) -> Result<(String, bool)> {
    let normalized_path = normalize_rel_path(rel_path);
    if normalized_path.is_empty() {
        anyhow::bail!("invalid image path");
    }
    let source_path = resolve_root_path(root_dir, &normalized_path)?;
    let target_folder = normalize_rel_path(target_folder);
    let target_dir = resolve_root_path(root_dir, &target_folder)?;
    std::fs::create_dir_all(&target_dir)?;
    let file_name = source_path
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut dest_path = target_dir.join(&file_name);
    if source_path == dest_path {
        return Ok((normalized_path, false));
    }
    if dest_path.exists() {
        let (base, ext) = match file_name.rfind('.') {
            Some(index) if index > 0 => (&file_name[..index], &file_name[index..]),
            _ => (file_name.as_str(), ""),
        };
        let timestamp = Local::now().format("%Y%m%d_%H%M%S").to_string();
        dest_path = target_dir.join(format!("{base}_{timestamp}{ext}"));
    }
    if std::fs::rename(&source_path, &dest_path).is_err() {
        std::fs::copy(&source_path, &dest_path)?;
        std::fs::remove_file(&source_path)?;
    }
    let new_rel_path = relative_to_root(root_dir, &dest_path)
        .ok_or_else(|| anyhow::anyhow!("moved file is outside root"))?;
    remap_managed_image_references(data_dir, &normalized_path, &new_rel_path)?;
    Ok((new_rel_path, true))
}

pub fn run_auto_rules(
    data_dir: &Path,
    root_dir: &Path,
    images: &[GalleryImage],
    store: &mut AutoRulesStore,
) -> AutoRulesRunSummary {
    run_auto_rules_with_progress(data_dir, root_dir, images, store, "manual", &mut |_| {})
}

pub fn run_auto_rules_with_progress(
    data_dir: &Path,
    root_dir: &Path,
    images: &[GalleryImage],
    store: &mut AutoRulesStore,
    source: &str,
    progress: &mut dyn FnMut(AutoRulesRunProgress),
) -> AutoRulesRunSummary {
    let ran_at = now_rfc3339();
    let mut summary = AutoRulesRunSummary {
        total_count: images.len(),
        ran_at: ran_at.clone(),
        ..AutoRulesRunSummary::default()
    };
    let mut emit = |stage: &str,
                    running: bool,
                    current_rel: &str,
                    current_rule: &str,
                    message: &str,
                    summary: &AutoRulesRunSummary| {
        progress(AutoRulesRunProgress {
            source: source.to_owned(),
            stage: stage.to_owned(),
            running,
            total_count: summary.total_count,
            processed_count: summary.processed_count,
            matched_count: summary.matched_count,
            updated_count: summary.updated_count,
            error_count: summary.error_count,
            current_rel_path: current_rel.to_owned(),
            current_rule_name: current_rule.to_owned(),
            ran_at: summary.ran_at.clone(),
            message: message.to_owned(),
        });
    };
    if images.is_empty() {
        emit("completed", false, "", "", "没有需要处理的图片", &summary);
        return summary;
    }
    emit("started", true, "", "", "正在准备执行自动规则", &summary);
    if !store.enabled || store.rules.is_empty() {
        emit(
            "completed",
            false,
            "",
            "",
            "自动规则已关闭或没有配置规则",
            &summary,
        );
        return summary;
    }
    for rule in &mut store.rules {
        if !rule.enabled {
            continue;
        }
        rule.last_run_at = ran_at.clone();
        rule.last_match_count = 0;
        rule.last_status = "success".to_owned();
        rule.last_error.clear();
        rule.updated_at = now_rfc3339();
    }
    let mut last_emit = std::time::Instant::now();
    let mut last_emit_processed = 0usize;
    for image in images {
        let mut current_rel = image.rel_path.clone();
        let mut current_name = image.name.clone();
        let mut current_rule_name = String::new();
        let mut image_updated = false;
        for rule in &mut store.rules {
            if !rule.enabled {
                continue;
            }
            let ctx = AutoRuleMatchContext {
                file_name: &current_name,
                width: image.width,
                height: image.height,
                model: &image.model,
                sampler: &image.sampler,
                loras: &image.loras,
                prompt: &image.prompt,
                negative: &image.negative,
            };
            if !matches_auto_rule(&ctx, rule) {
                continue;
            }
            summary.matched_count += 1;
            rule.last_match_count += 1;
            current_rule_name = rule.name.clone();
            let mut stop_after_rule = false;
            let mut action_failed = false;
            for action in &rule.actions {
                let result: Result<bool> = match action.action_type.as_str() {
                    "add_tag" => ensure_tag_assigned(data_dir, &current_rel, &action.value),
                    "add_favorite_group" => {
                        ensure_favorite_group_assigned(data_dir, &current_rel, &action.value)
                    }
                    "move_to_folder" => {
                        stop_after_rule = true;
                        match move_managed_image_to_folder(
                            root_dir,
                            data_dir,
                            &current_rel,
                            &action.value,
                        ) {
                            Ok((next_rel, did_move)) => {
                                current_rel = next_rel;
                                current_name = current_rel
                                    .rsplit('/')
                                    .next()
                                    .unwrap_or(&current_rel)
                                    .to_owned();
                                Ok(did_move)
                            }
                            Err(error) => Err(error),
                        }
                    }
                    other => Err(anyhow::anyhow!("unsupported action: {other}")),
                };
                match result {
                    Ok(changed) => image_updated = image_updated || changed,
                    Err(error) => {
                        rule.last_status = "error".to_owned();
                        rule.last_error = error.to_string();
                        summary.error_count += 1;
                        summary
                            .errors
                            .push(format!("{} / {}: {error}", rule.name, current_rel));
                        action_failed = true;
                        break;
                    }
                }
            }
            if action_failed && !stop_after_rule {
                continue;
            }
            if stop_after_rule {
                break;
            }
        }
        if image_updated {
            summary.updated_count += 1;
        }
        summary.processed_count += 1;
        let force = summary.processed_count >= summary.total_count;
        if force
            || (summary.processed_count > last_emit_processed
                && (last_emit_processed == 0
                    || last_emit.elapsed() >= std::time::Duration::from_millis(120)))
        {
            last_emit = std::time::Instant::now();
            last_emit_processed = summary.processed_count;
            emit(
                "running",
                true,
                &current_rel,
                &current_rule_name,
                "",
                &summary,
            );
        }
    }
    if let Err(error) = save_auto_rules_store(data_dir, store) {
        summary.error_count += 1;
        summary.errors.push(format!("保存自动规则失败: {error}"));
        emit("failed", false, "", "", &error.to_string(), &summary);
        return summary;
    }
    emit("completed", false, "", "", "", &summary);
    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("comfy-auto-rules-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_image(rel_path: &str) -> GalleryImage {
        GalleryImage {
            name: rel_path.rsplit('/').next().unwrap_or(rel_path).to_owned(),
            rel_path: rel_path.to_owned(),
            width: 1024,
            height: 1536,
            prompt: "a cute cat".into(),
            negative: "bad hands".into(),
            model: "ponyDiffusionV6".into(),
            sampler: "Euler a".into(),
            loras: vec!["detail_tweaker".into()],
            ..GalleryImage::default()
        }
    }

    #[test]
    fn default_store_and_normalization() {
        let store = default_auto_rules_store();
        assert!(store.enabled);
        assert_eq!(store.rules.len(), 6);
        let normalized = normalize_auto_rule(AutoRule {
            name: "  test  ".into(),
            match_mode: "weird".into(),
            conditions: vec![
                AutoRuleCondition {
                    field: "unknown".into(),
                    operator: "bad".into(),
                    value: "x".into(),
                },
                AutoRuleCondition {
                    field: "model".into(),
                    operator: "equals".into(),
                    value: "".into(),
                },
            ],
            actions: vec![AutoRuleAction {
                action_type: "bad".into(),
                value: "tag".into(),
            }],
            ..AutoRule::default()
        });
        assert_eq!(normalized.match_mode, "all");
        assert_eq!(normalized.last_status, "idle");
        assert_eq!(normalized.conditions.len(), 1);
        assert_eq!(normalized.conditions[0].field, "model");
        assert_eq!(normalized.conditions[0].operator, "contains");
        assert_eq!(normalized.actions[0].action_type, "add_tag");
    }

    #[test]
    fn matches_fields_and_operators() {
        let image = sample_image("output/2026-12-23/cat.png");
        let ctx = AutoRuleMatchContext::from_image(&image);
        let rule = |field: &str, operator: &str, value: &str| AutoRule {
            name: "r".into(),
            match_mode: "all".into(),
            conditions: vec![AutoRuleCondition {
                field: field.into(),
                operator: operator.into(),
                value: value.into(),
            }],
            ..AutoRule::default()
        };
        assert!(matches_auto_rule(&ctx, &rule("model", "contains", "PONY")));
        assert!(matches_auto_rule(
            &ctx,
            &rule("sampler", "equals", "euler a")
        ));
        assert!(matches_auto_rule(&ctx, &rule("lora", "contains", "detail")));
        assert!(matches_auto_rule(
            &ctx,
            &rule("dimensions", "equals", "1024x1536")
        ));
        assert!(matches_auto_rule(
            &ctx,
            &rule("filename", "starts_with", "cat")
        ));
        assert!(matches_auto_rule(&ctx, &rule("prompt", "contains", "cute")));
        assert!(matches_auto_rule(
            &ctx,
            &rule("negative", "ends_with", "hands")
        ));
        assert!(!matches_auto_rule(&ctx, &rule("model", "equals", "pony")));
        let any = AutoRule {
            match_mode: "any".into(),
            conditions: vec![
                AutoRuleCondition {
                    field: "model".into(),
                    operator: "equals".into(),
                    value: "nope".into(),
                },
                AutoRuleCondition {
                    field: "sampler".into(),
                    operator: "equals".into(),
                    value: "Euler a".into(),
                },
            ],
            ..AutoRule::default()
        };
        assert!(matches_auto_rule(&ctx, &any));
    }

    #[test]
    fn crud_prepends_and_preserves_run_state() {
        let base = temp_dir("crud");
        let data_dir = base.join("data");
        fs::create_dir_all(&data_dir).unwrap();
        let created = create_auto_rule(
            &data_dir,
            AutoRule {
                name: "first".into(),
                enabled: true,
                match_mode: "all".into(),
                conditions: vec![AutoRuleCondition {
                    field: "model".into(),
                    operator: "contains".into(),
                    value: "pony".into(),
                }],
                actions: vec![AutoRuleAction {
                    action_type: "add_tag".into(),
                    value: "Pony".into(),
                }],
                ..AutoRule::default()
            },
        )
        .unwrap();
        assert!(!created.id.is_empty());
        let second = create_auto_rule(
            &data_dir,
            AutoRule {
                name: "second".into(),
                enabled: true,
                match_mode: "all".into(),
                conditions: vec![AutoRuleCondition {
                    field: "sampler".into(),
                    operator: "equals".into(),
                    value: "Euler a".into(),
                }],
                actions: vec![AutoRuleAction {
                    action_type: "add_tag".into(),
                    value: "Euler".into(),
                }],
                ..AutoRule::default()
            },
        )
        .unwrap();
        let store = load_auto_rules_store(&data_dir);
        assert_eq!(store.rules[0].id, second.id);
        assert_eq!(store.rules[1].id, created.id);
        let mut edited = store.rules[1].clone();
        edited.name = "first edited".into();
        edited.last_run_at = "ignored".into();
        edited.last_match_count = 99;
        edited.last_status = "error".into();
        edited.last_error = "ignored".into();
        let updated = update_auto_rule(&data_dir, edited).unwrap();
        assert_eq!(updated.name, "first edited");
        assert_eq!(updated.last_status, "idle");
        assert_eq!(updated.last_match_count, 0);
        assert!(updated.last_run_at.is_empty());
        let mut store = load_auto_rules_store(&data_dir);
        store.rules[1].last_run_at = "2026-12-23T10:00:00+08:00".into();
        store.rules[1].last_match_count = 7;
        store.rules[1].last_status = "success".into();
        save_auto_rules_store(&data_dir, &store).unwrap();
        let mut again = load_auto_rules_store(&data_dir).rules[1].clone();
        again.name = "first again".into();
        let updated = update_auto_rule(&data_dir, again).unwrap();
        assert_eq!(updated.last_run_at, "2026-12-23T10:00:00+08:00");
        assert_eq!(updated.last_match_count, 7);
        assert_eq!(updated.last_status, "success");
        delete_auto_rule(&data_dir, &second.id).unwrap();
        let store = load_auto_rules_store(&data_dir);
        assert_eq!(store.rules.len(), 7);
        assert_eq!(store.rules[0].name, "first again");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn move_action_remaps_following_actions_and_stops_rule_chain() {
        let base = temp_dir("move-chain");
        let root = base.join("root");
        let output = root.join("output");
        let data_dir = base.join("data");
        fs::create_dir_all(output.join("2026-12-23")).unwrap();
        fs::create_dir_all(&data_dir).unwrap();
        fs::write(output.join("2026-12-23").join("cat.png"), b"fake-png").unwrap();
        let image = sample_image("output/2026-12-23/cat.png");
        let mut store = AutoRulesStore {
            enabled: true,
            rules: vec![
                AutoRule {
                    id: "move".into(),
                    name: "move".into(),
                    enabled: true,
                    match_mode: "all".into(),
                    conditions: vec![AutoRuleCondition {
                        field: "model".into(),
                        operator: "contains".into(),
                        value: "pony".into(),
                    }],
                    actions: vec![
                        AutoRuleAction {
                            action_type: "move_to_folder".into(),
                            value: "Archive".into(),
                        },
                        AutoRuleAction {
                            action_type: "add_tag".into(),
                            value: "Moved".into(),
                        },
                    ],
                    ..AutoRule::default()
                },
                AutoRule {
                    id: "after".into(),
                    name: "after".into(),
                    enabled: true,
                    match_mode: "all".into(),
                    conditions: vec![AutoRuleCondition {
                        field: "filename".into(),
                        operator: "equals".into(),
                        value: "cat.png".into(),
                    }],
                    actions: vec![AutoRuleAction {
                        action_type: "add_tag".into(),
                        value: "After".into(),
                    }],
                    ..AutoRule::default()
                },
            ],
        };
        let summary = run_auto_rules(&data_dir, &root, std::slice::from_ref(&image), &mut store);
        assert_eq!(summary.matched_count, 1);
        assert_eq!(summary.updated_count, 1);
        assert_eq!(summary.error_count, 0);
        assert_eq!(store.rules[0].last_match_count, 1);
        assert_eq!(store.rules[1].last_match_count, 0);
        let tags = load_tags(&data_dir);
        let moved_tag = tags.iter().find(|tag| tag.name == "Moved").unwrap();
        assert!(tags.iter().all(|tag| tag.name != "After"));
        let image_tags = load_image_tags(&data_dir);
        assert!(image_tags
            .get("Archive/cat.png")
            .map(|ids| ids.contains(&moved_tag.id))
            .unwrap_or(false));
        assert!(!image_tags.contains_key("output/2026-12-23/cat.png"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn progress_emits_started_running_and_completed() {
        let base = temp_dir("progress");
        let root = base.join("root");
        let output = root.join("output");
        let data_dir = base.join("data");
        fs::create_dir_all(output.join("2026-12-23")).unwrap();
        fs::create_dir_all(&data_dir).unwrap();
        let mut images = Vec::new();
        for index in 0..3 {
            let name = format!("cat{index}.png");
            fs::write(output.join("2026-12-23").join(&name), b"fake-png").unwrap();
            images.push(sample_image(&format!("output/2026-12-23/{name}")));
        }
        let mut store = AutoRulesStore {
            enabled: true,
            rules: vec![AutoRule {
                id: "r1".into(),
                name: "tag".into(),
                enabled: true,
                match_mode: "all".into(),
                conditions: vec![AutoRuleCondition {
                    field: "model".into(),
                    operator: "contains".into(),
                    value: "pony".into(),
                }],
                actions: vec![AutoRuleAction {
                    action_type: "add_tag".into(),
                    value: "Pony".into(),
                }],
                ..AutoRule::default()
            }],
        };
        let mut events = Vec::new();
        let summary = run_auto_rules_with_progress(
            &data_dir,
            &root,
            &images,
            &mut store,
            "manual",
            &mut |progress| events.push(progress),
        );
        assert_eq!(summary.processed_count, 3);
        let first = events.first().expect("started event");
        assert_eq!(first.stage, "started");
        assert!(first.running);
        assert_eq!(first.total_count, 3);
        assert!(events
            .iter()
            .any(|event| event.stage == "running" && event.processed_count >= 1));
        let last = events.last().expect("completed event");
        assert_eq!(last.stage, "completed");
        assert!(!last.running);
        assert_eq!(last.processed_count, 3);
        assert_eq!(last.matched_count, 3);
        assert_eq!(last.updated_count, 3);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn runs_tag_favorite_and_move_actions() {
        let base = temp_dir("run");
        let root = base.join("root");
        let output = root.join("output");
        let data_dir = base.join("data");
        fs::create_dir_all(output.join("2026-12-23")).unwrap();
        fs::create_dir_all(&data_dir).unwrap();
        let image_path = output.join("2026-12-23").join("cat.png");
        fs::write(&image_path, b"fake-png").unwrap();
        let image = sample_image("output/2026-12-23/cat.png");
        let mut store = AutoRulesStore {
            enabled: true,
            rules: vec![
                AutoRule {
                    id: "r1".into(),
                    name: "tag".into(),
                    enabled: true,
                    match_mode: "all".into(),
                    conditions: vec![AutoRuleCondition {
                        field: "model".into(),
                        operator: "contains".into(),
                        value: "pony".into(),
                    }],
                    actions: vec![AutoRuleAction {
                        action_type: "add_tag".into(),
                        value: "Pony".into(),
                    }],
                    ..AutoRule::default()
                },
                AutoRule {
                    id: "r2".into(),
                    name: "fav".into(),
                    enabled: true,
                    match_mode: "all".into(),
                    conditions: vec![AutoRuleCondition {
                        field: "sampler".into(),
                        operator: "equals".into(),
                        value: "Euler a".into(),
                    }],
                    actions: vec![AutoRuleAction {
                        action_type: "add_favorite_group".into(),
                        value: "Auto Picks".into(),
                    }],
                    ..AutoRule::default()
                },
                AutoRule {
                    id: "r3".into(),
                    name: "move".into(),
                    enabled: true,
                    match_mode: "all".into(),
                    conditions: vec![AutoRuleCondition {
                        field: "dimensions".into(),
                        operator: "equals".into(),
                        value: "1024x1536".into(),
                    }],
                    actions: vec![AutoRuleAction {
                        action_type: "move_to_folder".into(),
                        value: "Auto Archive/Portrait".into(),
                    }],
                    ..AutoRule::default()
                },
            ],
        };
        let summary = run_auto_rules(&data_dir, &root, std::slice::from_ref(&image), &mut store);
        assert_eq!(summary.total_count, 1);
        assert_eq!(summary.processed_count, 1);
        assert_eq!(summary.matched_count, 3);
        assert_eq!(summary.updated_count, 1);
        assert_eq!(summary.error_count, 0);
        assert!(!image_path.exists());
        let moved = root.join("Auto Archive").join("Portrait").join("cat.png");
        assert!(moved.exists());
        let tags = load_tags(&data_dir);
        assert!(tags.iter().any(|tag| tag.name == "Pony"));
        let image_tags = load_image_tags(&data_dir);
        let new_rel = "Auto Archive/Portrait/cat.png";
        assert!(image_tags.contains_key(new_rel));
        let groups = load_favorite_groups(&data_dir);
        assert!(groups
            .iter()
            .any(|group| group.name == "Auto Picks" && group.paths.contains(&new_rel.to_owned())));
        let saved = load_auto_rules_store(&data_dir);
        assert_eq!(saved.rules.len(), 3);
        assert!(saved.rules.iter().all(|rule| rule.last_status == "success"));
        let _ = fs::remove_dir_all(&base);
    }
}
