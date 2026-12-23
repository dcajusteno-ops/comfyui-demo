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
    save_custom_prompt_entries(data_dir, &next)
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
}
