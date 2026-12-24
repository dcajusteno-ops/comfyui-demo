use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use chrono::{Local, SecondsFormat};
use serde::{Deserialize, Serialize};

use crate::library::{
    generated_id, load_custom_prompt_entries, load_prompt_library, save_custom_prompt_entries,
};
use crate::store::{read_json, write_json_atomic};
use crate::types::PromptLibraryEntry;

pub use crate::types::{CUSTOM_PROMPT_SOURCE, IMPORTED_PROMPT_SOURCE};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct PromptTemplate {
    pub id: String,
    pub name: String,
    pub content: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub category: String,
    pub source_path: String,
    pub created_at: String,
}

fn is_zero_i32(value: &i32) -> bool {
    *value == 0
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct PromptAssistantState {
    pub favorite_ids: Vec<String>,
    pub recent_ids: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub active_source: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub active_category: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub active_subcategory: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub active_scope: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub view_mode: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub active_editor: String,
    #[serde(skip_serializing_if = "is_zero_i32")]
    pub items_per_page: i32,
    #[serde(skip_serializing_if = "is_zero_i32")]
    pub current_page: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct PromptToolLink {
    pub id: String,
    pub name: String,
    pub url: String,
    pub icon: String,
}

fn limit_unique_non_empty(values: Vec<String>, limit: usize) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut result: Vec<String> = Vec::new();
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_owned()) {
            result.push(trimmed.to_owned());
            if limit > 0 && result.len() >= limit {
                break;
            }
        }
    }
    result
}

pub fn normalize_prompt_assistant_state(mut state: PromptAssistantState) -> PromptAssistantState {
    state.favorite_ids = limit_unique_non_empty(state.favorite_ids, 512);
    state.recent_ids = limit_unique_non_empty(state.recent_ids, 120);
    state.active_source = state.active_source.trim().to_owned();
    state.active_category = state.active_category.trim().to_owned();
    state.active_subcategory = state.active_subcategory.trim().to_owned();
    state.active_scope = state.active_scope.trim().to_owned();
    state.view_mode = match state.view_mode.trim() {
        "all" => "all".to_owned(),
        "favorites" => "favorites".to_owned(),
        "recent" => "recent".to_owned(),
        _ => "all".to_owned(),
    };
    state.active_editor = match state.active_editor.trim() {
        "negative" => "negative".to_owned(),
        _ => "positive".to_owned(),
    };
    state.items_per_page = match state.items_per_page {
        8 | 12 | 24 | 48 => state.items_per_page,
        _ => 12,
    };
    if state.current_page < 1 {
        state.current_page = 1;
    }
    state
}

pub fn prompt_assistant_state_file(data_dir: &Path) -> PathBuf {
    data_dir.join("prompt-assistant-state.json")
}

pub fn load_prompt_assistant_state(data_dir: &Path) -> PromptAssistantState {
    read_json::<PromptAssistantState>(&prompt_assistant_state_file(data_dir))
        .ok()
        .flatten()
        .map(normalize_prompt_assistant_state)
        .unwrap_or_else(|| normalize_prompt_assistant_state(PromptAssistantState::default()))
}

pub fn save_prompt_assistant_state(
    data_dir: &Path,
    state: PromptAssistantState,
) -> Result<PromptAssistantState> {
    let normalized = normalize_prompt_assistant_state(state);
    write_json_atomic(&prompt_assistant_state_file(data_dir), &normalized)?;
    Ok(normalized)
}

pub fn prompt_tool_links_file(data_dir: &Path) -> PathBuf {
    data_dir.join("prompt-tool-links.json")
}

pub fn load_prompt_tool_links(data_dir: &Path) -> Vec<PromptToolLink> {
    read_json::<Vec<PromptToolLink>>(&prompt_tool_links_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub fn save_prompt_tool_links(data_dir: &Path, links: &[PromptToolLink]) -> Result<()> {
    write_json_atomic(&prompt_tool_links_file(data_dir), links)
}

pub fn add_prompt_tool_link(data_dir: &Path, mut link: PromptToolLink) -> Result<PromptToolLink> {
    let mut links = load_prompt_tool_links(data_dir);
    link.id = generated_id("link");
    links.push(link.clone());
    save_prompt_tool_links(data_dir, &links)?;
    Ok(link)
}

pub fn update_prompt_tool_link(data_dir: &Path, id: &str, link: PromptToolLink) -> Result<()> {
    let mut links = load_prompt_tool_links(data_dir);
    let Some(existing) = links.iter_mut().find(|item| item.id == id) else {
        bail!("link not found");
    };
    existing.name = link.name;
    existing.url = link.url;
    existing.icon = link.icon;
    save_prompt_tool_links(data_dir, &links)
}

pub fn delete_prompt_tool_link(data_dir: &Path, id: &str) -> Result<()> {
    let mut links = load_prompt_tool_links(data_dir);
    links.retain(|item| item.id != id);
    save_prompt_tool_links(data_dir, &links)
}

pub fn prompt_templates_file(data_dir: &Path) -> PathBuf {
    data_dir.join("prompt-templates.json")
}

pub fn load_prompt_templates(data_dir: &Path) -> Vec<PromptTemplate> {
    read_json::<Vec<PromptTemplate>>(&prompt_templates_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub fn save_prompt_templates(data_dir: &Path, templates: &[PromptTemplate]) -> Result<()> {
    write_json_atomic(&prompt_templates_file(data_dir), templates)
}

pub fn add_prompt_template(
    data_dir: &Path,
    name: &str,
    content: &str,
    kind: &str,
    category: &str,
    source_path: &str,
) -> Result<PromptTemplate> {
    let trimmed_name = name.trim();
    let trimmed_content = content.trim();
    if trimmed_name.is_empty() {
        bail!("模板名称不能为空");
    }
    if trimmed_content.is_empty() {
        bail!("模板内容不能为空");
    }
    let template = PromptTemplate {
        id: generated_id("tpl"),
        name: trimmed_name.to_owned(),
        content: trimmed_content.to_owned(),
        kind: if kind.trim().is_empty() {
            "positive".to_owned()
        } else {
            kind.trim().to_owned()
        },
        category: category.trim().to_owned(),
        source_path: source_path.trim().to_owned(),
        created_at: Local::now().to_rfc3339_opts(SecondsFormat::Secs, false),
    };
    let mut templates = load_prompt_templates(data_dir);
    templates.push(template.clone());
    save_prompt_templates(data_dir, &templates)?;
    Ok(template)
}

pub fn update_prompt_template(
    data_dir: &Path,
    id: &str,
    name: &str,
    content: &str,
    kind: &str,
    category: &str,
    source_path: &str,
) -> Result<()> {
    let mut templates = load_prompt_templates(data_dir);
    let Some(template) = templates.iter_mut().find(|template| template.id == id) else {
        bail!("template not found");
    };
    template.name = name.trim().to_owned();
    template.content = content.trim().to_owned();
    template.kind = if kind.trim().is_empty() {
        "positive".to_owned()
    } else {
        kind.trim().to_owned()
    };
    template.category = category.trim().to_owned();
    template.source_path = source_path.trim().to_owned();
    save_prompt_templates(data_dir, &templates)
}

pub fn delete_prompt_template(data_dir: &Path, id: &str) -> Result<()> {
    let mut templates = load_prompt_templates(data_dir);
    let before = templates.len();
    templates.retain(|template| template.id != id);
    if templates.len() == before {
        bail!("模板不存在");
    }
    save_prompt_templates(data_dir, &templates)
}

fn normalize_prompt_text_key(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn entries_duplicate(left: &PromptLibraryEntry, right: &PromptLibraryEntry) -> bool {
    let left_en = normalize_prompt_text_key(&left.text_en);
    let right_en = normalize_prompt_text_key(&right.text_en);
    if !left_en.is_empty() && left_en == right_en {
        return true;
    }
    let left_zh = normalize_prompt_text_key(&left.text_zh);
    let right_zh = normalize_prompt_text_key(&right.text_zh);
    !left_zh.is_empty() && left_zh == right_zh
}

pub fn add_custom_prompt_entry(
    data_dir: &Path,
    entry: PromptLibraryEntry,
) -> Result<PromptLibraryEntry> {
    let mut entry = entry.normalize();
    entry.source = CUSTOM_PROMPT_SOURCE.to_owned();
    if entry.text_en.is_empty() && entry.text_zh.is_empty() {
        bail!("提示词内容不能为空");
    }
    if entry.category.is_empty() {
        entry.category = "未分类".to_owned();
    }
    if entry.scope.is_empty() {
        entry.scope = "normal".to_owned();
    }
    let system_entries = load_prompt_library(data_dir).unwrap_or_default();
    for item in &system_entries {
        if entries_duplicate(item, &entry) {
            bail!("系统词库中已存在重复提示词");
        }
    }
    let mut custom_entries = load_custom_prompt_entries(data_dir);
    for item in &custom_entries {
        if entries_duplicate(item, &entry) {
            bail!("我的词库中已存在重复提示词");
        }
    }
    entry.id = generated_id("prompt");
    custom_entries.insert(0, entry.clone());
    save_custom_prompt_entries(data_dir, &custom_entries)?;
    Ok(entry)
}

pub fn delete_custom_prompt_entry(data_dir: &Path, id: &str) -> Result<()> {
    let entries = load_custom_prompt_entries(data_dir);
    let mut found = false;
    let mut next: Vec<PromptLibraryEntry> = Vec::with_capacity(entries.len());
    for entry in entries {
        if entry.id == id {
            found = true;
            continue;
        }
        next.push(entry);
    }
    if !found {
        bail!("自定义词条不存在");
    }
    save_custom_prompt_entries(data_dir, &next)?;
    let mut state = load_prompt_assistant_state(data_dir);
    state.favorite_ids.retain(|value| value != id);
    state.recent_ids.retain(|value| value != id);
    save_prompt_assistant_state(data_dir, state)?;
    Ok(())
}

pub fn clear_external_imports(data_dir: &Path) -> Result<usize> {
    let entries = load_custom_prompt_entries(data_dir);
    let before = entries.len();
    let filtered: Vec<PromptLibraryEntry> = entries
        .into_iter()
        .filter(|entry| entry.source != IMPORTED_PROMPT_SOURCE)
        .collect();
    let removed = before - filtered.len();
    save_custom_prompt_entries(data_dir, &filtered)?;
    Ok(removed)
}

fn parse_csv_records(text: &str) -> Vec<Vec<String>> {
    let mut records: Vec<Vec<String>> = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
        } else {
            match ch {
                '"' if field.is_empty() => in_quotes = true,
                ',' => record.push(std::mem::take(&mut field)),
                '\r' => {}
                '\n' => {
                    record.push(std::mem::take(&mut field));
                    records.push(std::mem::take(&mut record));
                }
                _ => field.push(ch),
            }
        }
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    records
}

/// Imports prompt entries from a `.json`, `.csv` or `.txt` file into the custom prompt entries.
/// Mirrors Go `ImportCustomPromptsFromText` (JSON array or CSV rows with >= 4 columns).
pub fn import_prompt_entries_from_path(data_dir: &Path, path: &Path) -> Result<usize> {
    let bytes = fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut new_entries: Vec<PromptLibraryEntry> = Vec::new();

    if extension == "json" {
        let raw: Vec<PromptLibraryEntry> =
            serde_json::from_slice(bytes).context("JSON 解析失败")?;
        for mut entry in raw {
            entry.source = IMPORTED_PROMPT_SOURCE.to_owned();
            if entry.category.is_empty() {
                entry.category = "default".to_owned();
            }
            if entry.subcategory.is_empty() {
                entry.subcategory = "default".to_owned();
            }
            if entry.scope.is_empty() {
                entry.scope = "normal".to_owned();
            }
            new_entries.push(entry.normalize());
        }
    } else {
        let text = String::from_utf8_lossy(bytes);
        for row in parse_csv_records(&text) {
            if row.len() < 4 {
                continue;
            }
            let en = row[0].trim().to_owned();
            let last_col = row[3].trim();
            let zh = last_col
                .split(',')
                .next_back()
                .map(|value| value.trim().to_owned())
                .unwrap_or_default();
            new_entries.push(
                PromptLibraryEntry {
                    source: IMPORTED_PROMPT_SOURCE.to_owned(),
                    category: "default".to_owned(),
                    subcategory: "default".to_owned(),
                    scope: "normal".to_owned(),
                    text_en: en,
                    text_zh: zh,
                    ..PromptLibraryEntry::default()
                }
                .normalize(),
            );
        }
    }

    let mut custom_entries = load_custom_prompt_entries(data_dir);
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for item in &custom_entries {
        let en = normalize_prompt_text_key(&item.text_en);
        if !en.is_empty() {
            seen.insert(en);
        }
        let zh = normalize_prompt_text_key(&item.text_zh);
        if !zh.is_empty() {
            seen.insert(zh);
        }
    }

    let mut added: Vec<PromptLibraryEntry> = Vec::new();
    for mut entry in new_entries {
        if entry.text_en.is_empty() && entry.text_zh.is_empty() {
            continue;
        }
        let en = normalize_prompt_text_key(&entry.text_en);
        let zh = normalize_prompt_text_key(&entry.text_zh);
        if (!en.is_empty() && seen.contains(&en)) || (!zh.is_empty() && seen.contains(&zh)) {
            continue;
        }
        if !en.is_empty() {
            seen.insert(en);
        }
        if !zh.is_empty() {
            seen.insert(zh);
        }
        entry.id = generated_id("prompt");
        added.push(entry.normalize());
    }
    let added_count = added.len();
    if added_count > 0 {
        let mut combined = added;
        combined.append(&mut custom_entries);
        save_custom_prompt_entries(data_dir, &combined)?;
    }
    Ok(added_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_data(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("comfy-prompt-extra-{tag}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn template_crud_round_trip() {
        let dir = temp_data("tpl");
        let template = add_prompt_template(
            &dir,
            " 夜景 ",
            "masterpiece, night city",
            "positive",
            "自定义",
            "",
        )
        .unwrap();
        assert_eq!(template.name, "夜景");
        assert!(!template.created_at.is_empty());
        assert_eq!(load_prompt_templates(&dir).len(), 1);
        delete_prompt_template(&dir, &template.id).unwrap();
        assert!(load_prompt_templates(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_entry_rejects_duplicates_against_system_and_custom() {
        let dir = temp_data("dup");
        let prompt_dir = dir.join("prompt-library");
        fs::create_dir_all(&prompt_dir).unwrap();
        fs::write(
            prompt_dir.join("all_prompts_merged.cleaned.json"),
            r#"[{"id":"1","source":"sys","category":"cat","text_en":"masterpiece, 1girl","text_zh":"杰作"}]"#,
        )
        .unwrap();
        let added = add_custom_prompt_entry(
            &dir,
            PromptLibraryEntry {
                text_en: "  Masterpiece,   1GIRL ".into(),
                ..PromptLibraryEntry::default()
            },
        );
        assert!(added.is_err());
        assert!(added.unwrap_err().to_string().contains("系统词库"));

        let entry = add_custom_prompt_entry(
            &dir,
            PromptLibraryEntry {
                text_en: "custom prompt".into(),
                text_zh: "自定义".into(),
                category: "我的".into(),
                ..PromptLibraryEntry::default()
            },
        )
        .unwrap();
        assert_eq!(entry.source, CUSTOM_PROMPT_SOURCE);
        let duplicate = add_custom_prompt_entry(
            &dir,
            PromptLibraryEntry {
                text_zh: "自定义".into(),
                ..PromptLibraryEntry::default()
            },
        );
        assert!(duplicate.is_err());
        assert_eq!(load_custom_prompt_entries(&dir).len(), 1);
        delete_custom_prompt_entry(&dir, &entry.id).unwrap();
        assert!(load_custom_prompt_entries(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn imports_json_and_csv_with_dedupe() {
        let dir = temp_data("import");
        let json_path = dir.join("entries.json");
        fs::write(
            &json_path,
            r#"[{"text_en":"imported en","text_zh":"导入中文"},{"text_en":"","text_zh":""}]"#,
        )
        .unwrap();
        assert_eq!(
            import_prompt_entries_from_path(&dir, &json_path).unwrap(),
            1
        );
        let second = import_prompt_entries_from_path(&dir, &json_path).unwrap();
        assert_eq!(second, 0);

        let csv_path = dir.join("entries.csv");
        fs::write(
            &csv_path,
            "csv prompt,cat,sub,\"author,中文翻译\"\r\n,cat,sub\r\n",
        )
        .unwrap();
        assert_eq!(import_prompt_entries_from_path(&dir, &csv_path).unwrap(), 1);
        let entries = load_custom_prompt_entries(&dir);
        assert_eq!(entries.len(), 2);
        assert!(entries
            .iter()
            .any(|entry| entry.text_en == "csv prompt" && entry.text_zh == "中文翻译"));
        assert!(entries
            .iter()
            .all(|entry| entry.source == IMPORTED_PROMPT_SOURCE));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn csv_parser_handles_quotes_and_newlines() {
        let records = parse_csv_records("a,\"b,c\",d\n1,2,\"x\"\"y\"\n");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0], vec!["a", "b,c", "d"]);
        assert_eq!(records[1], vec!["1", "2", "x\"y"]);
    }

    #[test]
    fn assistant_state_normalizes_and_round_trips() {
        let dir = temp_data("state");
        let state = normalize_prompt_assistant_state(PromptAssistantState {
            favorite_ids: vec![" a ".into(), "a".into(), "".into(), "b".into()],
            recent_ids: vec!["r1".into(), "r1".into(), "r2".into()],
            active_source: " 我的词库 ".into(),
            active_category: " 人物 ".into(),
            active_subcategory: " 动作 ".into(),
            active_scope: " default ".into(),
            view_mode: "bad".into(),
            active_editor: "bad".into(),
            items_per_page: 99,
            current_page: 0,
        });
        assert_eq!(state.favorite_ids, vec!["a", "b"]);
        assert_eq!(state.recent_ids, vec!["r1", "r2"]);
        assert_eq!(state.active_source, "我的词库");
        assert_eq!(state.active_category, "人物");
        assert_eq!(state.active_subcategory, "动作");
        assert_eq!(state.active_scope, "default");
        assert_eq!(state.view_mode, "all");
        assert_eq!(state.active_editor, "positive");
        assert_eq!(state.items_per_page, 12);
        assert_eq!(state.current_page, 1);
        let saved = save_prompt_assistant_state(&dir, state.clone()).unwrap();
        assert_eq!(saved, state);
        assert_eq!(load_prompt_assistant_state(&dir), state);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tool_links_crud_round_trip() {
        let dir = temp_data("links");
        let first = add_prompt_tool_link(
            &dir,
            PromptToolLink {
                name: "Civitai".into(),
                url: "https://civitai.com".into(),
                icon: "CV".into(),
                ..PromptToolLink::default()
            },
        )
        .unwrap();
        assert!(!first.id.is_empty());
        let second = add_prompt_tool_link(
            &dir,
            PromptToolLink {
                name: "Example".into(),
                url: "https://example.com".into(),
                icon: "".into(),
                ..PromptToolLink::default()
            },
        )
        .unwrap();
        assert_eq!(load_prompt_tool_links(&dir).len(), 2);
        update_prompt_tool_link(
            &dir,
            &first.id,
            PromptToolLink {
                name: "Civitai Updated".into(),
                url: "https://civitai.com/models".into(),
                icon: "CI".into(),
                ..PromptToolLink::default()
            },
        )
        .unwrap();
        let links = load_prompt_tool_links(&dir);
        assert_eq!(links[0].name, "Civitai Updated");
        assert_eq!(links[0].url, "https://civitai.com/models");
        assert_eq!(links[0].icon, "CI");
        assert!(update_prompt_tool_link(&dir, "missing", PromptToolLink::default()).is_err());
        delete_prompt_tool_link(&dir, &second.id).unwrap();
        let links = load_prompt_tool_links(&dir);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].id, first.id);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn template_update_and_clear_external_imports() {
        let dir = temp_data("update");
        let template = add_prompt_template(
            &dir,
            "夜景",
            "masterpiece, night city",
            "positive",
            "自定义",
            "",
        )
        .unwrap();
        update_prompt_template(
            &dir,
            &template.id,
            "夜景改",
            "best quality, night city",
            "negative",
            "场景",
            "source.png",
        )
        .unwrap();
        let templates = load_prompt_templates(&dir);
        assert_eq!(templates[0].name, "夜景改");
        assert_eq!(templates[0].content, "best quality, night city");
        assert_eq!(templates[0].kind, "negative");
        assert_eq!(templates[0].category, "场景");
        assert_eq!(templates[0].source_path, "source.png");
        assert!(update_prompt_template(&dir, "missing", "x", "y", "", "", "").is_err());

        let custom = add_custom_prompt_entry(
            &dir,
            PromptLibraryEntry {
                text_en: "my custom".into(),
                category: "我的".into(),
                ..PromptLibraryEntry::default()
            },
        )
        .unwrap();
        let import_path = dir.join("import.json");
        fs::write(
            &import_path,
            r#"[{"text_en":"imported one","text_zh":"导入一"}]"#,
        )
        .unwrap();
        assert_eq!(
            import_prompt_entries_from_path(&dir, &import_path).unwrap(),
            1
        );
        assert_eq!(load_custom_prompt_entries(&dir).len(), 2);
        assert_eq!(clear_external_imports(&dir).unwrap(), 1);
        let entries = load_custom_prompt_entries(&dir);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, custom.id);
        assert_eq!(entries[0].source, CUSTOM_PROMPT_SOURCE);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleting_custom_entry_cleans_assistant_state() {
        let dir = temp_data("delete-state");
        let entry = add_custom_prompt_entry(
            &dir,
            PromptLibraryEntry {
                text_en: "delete me".into(),
                ..PromptLibraryEntry::default()
            },
        )
        .unwrap();
        save_prompt_assistant_state(
            &dir,
            PromptAssistantState {
                favorite_ids: vec![entry.id.clone(), "keep".into()],
                recent_ids: vec![entry.id.clone(), "recent-keep".into()],
                ..PromptAssistantState::default()
            },
        )
        .unwrap();
        delete_custom_prompt_entry(&dir, &entry.id).unwrap();
        let state = load_prompt_assistant_state(&dir);
        assert_eq!(state.favorite_ids, vec!["keep"]);
        assert_eq!(state.recent_ids, vec!["recent-keep"]);
        let _ = fs::remove_dir_all(&dir);
    }
}
