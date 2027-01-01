use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use anyhow::{bail, Context, Result};
use flate2::read::ZlibDecoder;
use regex::Regex;
use serde_json::{Map, Value};

use crate::types::{ImageMetadata, PromptCandidateDebug, PromptDebugInfo, PromptSelectionDebug};

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const MAX_CHUNK_BYTES: u32 = 32 * 1024 * 1024;

pub fn read_image_dimensions(path: &Path) -> (u32, u32) {
    let Ok(reader) = image::ImageReader::open(path) else {
        return (0, 0);
    };
    let Ok(reader) = reader.with_guessed_format() else {
        return (0, 0);
    };
    reader.into_dimensions().unwrap_or((0, 0))
}

fn read_chunk_len(reader: &mut impl Read) -> Result<Option<u32>> {
    let mut buf = [0u8; 4];
    match reader.read_exact(&mut buf) {
        Ok(()) => Ok(Some(u32::from_be_bytes(buf))),
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Extracts PNG tEXt / zTXt / iTXt chunks into a key/value map.
pub fn parse_png_text_chunks(path: &Path) -> Result<BTreeMap<String, String>> {
    let file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut reader = BufReader::new(file);
    let mut signature = [0u8; 8];
    reader
        .read_exact(&mut signature)
        .context("read png signature")?;
    if signature != PNG_SIGNATURE {
        bail!("not a png file");
    }

    let mut chunks: BTreeMap<String, String> = BTreeMap::new();
    loop {
        let Some(length) = read_chunk_len(&mut reader)? else {
            break;
        };
        if length > MAX_CHUNK_BYTES {
            bail!("png chunk too large");
        }
        let mut chunk_type = [0u8; 4];
        reader
            .read_exact(&mut chunk_type)
            .context("read chunk type")?;
        let mut data = vec![0u8; length as usize];
        reader.read_exact(&mut data).context("read chunk data")?;
        let mut crc = [0u8; 4];
        reader.read_exact(&mut crc).context("read chunk crc")?;

        let parsed = match &chunk_type {
            b"tEXt" => parse_text_chunk(&data),
            b"zTXt" => parse_ztxt_chunk(&data),
            b"iTXt" => parse_itxt_chunk(&data),
            b"IEND" => break,
            _ => None,
        };
        if let Some((key, value)) = parsed {
            chunks.insert(key, value);
        }
    }
    Ok(chunks)
}

fn parse_text_chunk(data: &[u8]) -> Option<(String, String)> {
    let sep = data.iter().position(|byte| *byte == 0)?;
    let key = String::from_utf8_lossy(&data[..sep]).trim().to_owned();
    if key.is_empty() {
        return None;
    }
    let value = String::from_utf8_lossy(&data[sep + 1..]).into_owned();
    Some((key, value))
}

fn parse_ztxt_chunk(data: &[u8]) -> Option<(String, String)> {
    let sep = data.iter().position(|byte| *byte == 0)?;
    let key = String::from_utf8_lossy(&data[..sep]).trim().to_owned();
    if sep + 2 > data.len() || data[sep + 1] != 0 {
        return None;
    }
    let mut decoder = ZlibDecoder::new(&data[sep + 2..]);
    let mut bytes = Vec::new();
    decoder.read_to_end(&mut bytes).ok()?;
    let value = String::from_utf8_lossy(&bytes).into_owned();
    if key.is_empty() {
        return None;
    }
    Some((key, value))
}

fn parse_itxt_chunk(data: &[u8]) -> Option<(String, String)> {
    let sep = data.iter().position(|byte| *byte == 0)?;
    let key = String::from_utf8_lossy(&data[..sep]).trim().to_owned();
    if key.is_empty() || sep + 3 > data.len() {
        return None;
    }
    let compression_flag = data[sep + 1];
    let compression_method = data[sep + 2];
    let mut rest = &data[sep + 3..];
    // Skip language tag
    let lang_end = rest.iter().position(|byte| *byte == 0)?;
    rest = &rest[lang_end + 1..];
    // Skip translated keyword
    let translated_end = rest.iter().position(|byte| *byte == 0)?;
    rest = &rest[translated_end + 1..];

    let value = if compression_flag == 1 {
        if compression_method != 0 {
            return None;
        }
        let mut decoder = ZlibDecoder::new(rest);
        let mut bytes = Vec::new();
        decoder.read_to_end(&mut bytes).ok()?;
        String::from_utf8_lossy(&bytes).into_owned()
    } else {
        String::from_utf8_lossy(rest).into_owned()
    };
    Some((key, value))
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct A1111Parameters {
    pub positive: String,
    pub negative: String,
    pub model: String,
    pub sampler: String,
    pub scheduler: String,
    pub seed: String,
    pub steps: String,
    pub cfg: String,
}

pub fn parse_a1111_parameters(raw: &str) -> A1111Parameters {
    let mut result = A1111Parameters::default();
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let steps_index = lines
        .iter()
        .rposition(|line| line.trim_start().starts_with("Steps:"));
    let section_end = steps_index.unwrap_or(lines.len());
    let negative_index = lines[..section_end]
        .iter()
        .position(|line| line.trim_start().starts_with("Negative prompt:"));

    let (positive_end, negative_start) = match negative_index {
        Some(index) => (index, index + 1),
        None => (section_end, section_end),
    };

    result.positive = lines[..positive_end].join("\n").trim().to_owned();
    if let Some(index) = negative_index {
        let first_negative = lines[index]
            .trim_start()
            .trim_start_matches("Negative prompt:")
            .trim();
        let mut negative_lines: Vec<&str> = Vec::new();
        if !first_negative.is_empty() {
            negative_lines.push(first_negative);
        }
        negative_lines.extend_from_slice(&lines[negative_start..section_end]);
        result.negative = negative_lines.join("\n").trim().to_owned();
    }

    if let Some(index) = steps_index {
        let steps_line = lines[index..].join(" ");
        for (key, value) in parse_a1111_settings_line(&steps_line) {
            match key.as_str() {
                "model" | "modelname" => result.model = value,
                "sampler" => result.sampler = value,
                "schedule type" | "scheduler" => result.scheduler = value,
                "seed" => result.seed = value,
                "steps" => result.steps = value,
                "cfg scale" | "cfg" => result.cfg = value,
                _ => {}
            }
        }
    }
    result
}

fn parse_a1111_settings_line(line: &str) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut current_key = String::new();
    let mut current_value = String::new();
    let mut depth = 0i32;

    let flush = |key: &str, value: &str, out: &mut Vec<(String, String)>| {
        let key = key.trim().to_lowercase();
        let value = value.trim();
        if !key.is_empty() && !value.is_empty() {
            out.push((key, value.to_owned()));
        }
    };

    let chars: Vec<char> = line.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        match ch {
            '(' | '[' | '{' => {
                depth += 1;
                if !current_key.is_empty() {
                    current_value.push(ch);
                }
            }
            ')' | ']' | '}' => {
                depth = (depth - 1).max(0);
                if !current_key.is_empty() {
                    current_value.push(ch);
                }
            }
            ',' if depth == 0 => {
                if !current_key.is_empty() {
                    flush(&current_key, &current_value, &mut pairs);
                }
                current_key.clear();
                current_value.clear();
            }
            ':' if depth == 0 && current_key.is_empty() => {
                current_key = current_value.trim().to_owned();
                current_value.clear();
            }
            _ => current_value.push(ch),
        }
        index += 1;
    }
    if !current_key.is_empty() {
        flush(&current_key, &current_value, &mut pairs);
    }
    pairs
}

/// Builds `ImageMetadata` from decoded PNG chunks plus image dimensions.
pub fn build_image_metadata(
    rel_path: &str,
    format: &str,
    width: u32,
    height: u32,
    chunks: &BTreeMap<String, String>,
) -> ImageMetadata {
    let mut metadata = ImageMetadata {
        rel_path: rel_path.to_owned(),
        format: format.to_owned(),
        width,
        height,
        ..ImageMetadata::default()
    };
    let mut extra_fields: BTreeMap<String, String> = BTreeMap::new();

    for (key, value) in chunks {
        let key_lower = key.to_lowercase();
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        if key_lower == "prompt" {
            metadata.prompt = value.clone();
        } else if key_lower == "workflow" {
            metadata.workflow = value.clone();
        } else if key_lower == "parameters" {
            extra_fields.insert(key.clone(), value.clone());
            if metadata.positive.is_empty() && metadata.negative.is_empty() {
                let parsed = parse_a1111_parameters(value);
                metadata.positive = parsed.positive;
                metadata.negative = parsed.negative;
                metadata.model = parsed.model;
                metadata.sampler = parsed.sampler;
                metadata.scheduler = parsed.scheduler;
                metadata.seed = parsed.seed;
                metadata.steps = parsed.steps;
                metadata.cfg = parsed.cfg;
            }
        } else if key_lower.contains("workflow") && metadata.workflow.is_empty() {
            metadata.workflow = value.clone();
            extra_fields.insert(key.clone(), value.clone());
        } else if key_lower.contains("prompt")
            && metadata.prompt.is_empty()
            && trimmed.starts_with('{')
        {
            metadata.prompt = value.clone();
            extra_fields.insert(key.clone(), value.clone());
        } else {
            extra_fields.insert(key.clone(), value.clone());
        }
    }

    if !metadata.workflow.is_empty() && metadata.node_count == 0 {
        if let Ok(value) =
            serde_json::from_str::<Value>(&sanitize_json_non_finite(&metadata.workflow))
        {
            if let Some(nodes) = value.get("nodes").and_then(|nodes| nodes.as_array()) {
                metadata.node_count = nodes.len();
            }
        }
    }

    if !metadata.prompt.is_empty() {
        extract_comfy_prompt_summary(&mut metadata);
    }

    metadata.has_metadata = metadata.has_metadata
        || !metadata.prompt.is_empty()
        || !metadata.workflow.is_empty()
        || !metadata.positive.is_empty()
        || !metadata.negative.is_empty()
        || !metadata.model.is_empty()
        || !extra_fields.is_empty();
    metadata.extra_fields = extra_fields;
    metadata
}

fn dedupe_preserve_order(values: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_lowercase()) {
            out.push(trimmed.to_owned());
        }
    }
    out
}

#[derive(Debug, Clone)]
struct PromptNode {
    class_type: String,
    inputs: Map<String, Value>,
    title: String,
}

fn sanitize_json_non_finite(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    let mut in_string = false;
    let mut escaped = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if in_string {
            out.push(byte);
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            index += 1;
            continue;
        }
        if byte == b'"' {
            in_string = true;
            out.push(byte);
            index += 1;
            continue;
        }
        let rest = &bytes[index..];
        if rest.starts_with(b"-Infinity") {
            out.extend_from_slice(b"null");
            index += 9;
            continue;
        }
        if rest.starts_with(b"Infinity") {
            out.extend_from_slice(b"null");
            index += 8;
            continue;
        }
        if rest.starts_with(b"NaN") {
            out.extend_from_slice(b"null");
            index += 3;
            continue;
        }
        out.push(byte);
        index += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| raw.to_owned())
}

fn parse_prompt_nodes(prompt_raw: &str) -> BTreeMap<String, PromptNode> {
    let sanitized = sanitize_json_non_finite(prompt_raw);
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&sanitized) else {
        return BTreeMap::new();
    };
    let mut nodes = BTreeMap::new();
    for (id, value) in map {
        let Some(obj) = value.as_object() else {
            continue;
        };
        let class_type = obj
            .get("class_type")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let inputs = obj
            .get("inputs")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let title = obj
            .get("_meta")
            .and_then(|meta| meta.get("title"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        nodes.insert(
            id,
            PromptNode {
                class_type,
                inputs,
                title,
            },
        );
    }
    nodes
}

fn sorted_node_ids(nodes: &BTreeMap<String, PromptNode>) -> Vec<String> {
    let mut ids: Vec<(i64, String)> = nodes
        .keys()
        .map(|id| (id.parse::<i64>().unwrap_or(i64::MAX), id.clone()))
        .collect();
    ids.sort();
    ids.into_iter().map(|(_, id)| id).collect()
}

fn link_target(value: &Value) -> Option<(String, i64)> {
    let array = value.as_array()?;
    if array.len() != 2 {
        return None;
    }
    let slot = array.get(1)?.as_i64()?;
    let id = match array.first()? {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    Some((id, slot))
}

fn link_id(value: &Value) -> Option<String> {
    link_target(value).map(|(id, _)| id)
}

fn selected_conditioning_key(node: &PromptNode, slot: i64) -> Option<&'static str> {
    if node.inputs.contains_key("positive") && node.inputs.contains_key("negative") {
        Some(if slot == 1 { "negative" } else { "positive" })
    } else {
        None
    }
}

fn value_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        _ => String::new(),
    }
}

fn text_key_like(key_lower: &str) -> bool {
    key_lower.contains("text")
        || key_lower.contains("prompt")
        || key_lower.contains("提示词")
        || key_lower == "string"
        || key_lower.starts_with("string_")
        || key_lower == "tags"
        || key_lower == "tag"
        || key_lower == "orinalmessage"
        || key_lower == "originalmessage"
}

fn is_noise_key(key_lower: &str) -> bool {
    key_lower.contains("widget")
        || key_lower.contains("meta")
        || key_lower.contains("autocomplete")
        || key_lower.contains("prefix")
        || key_lower.contains("filename")
        || key_lower.contains("folder")
        || key_lower.contains("authorization")
        || key_lower.contains("proxy")
        || key_lower.contains("service")
}

fn key_relevant_for_node(key_lower: &str, class_lower: &str) -> bool {
    if is_noise_key(key_lower) {
        return false;
    }
    if text_key_like(key_lower) {
        return true;
    }
    key_lower == "value"
        && (class_lower.contains("string")
            || class_lower.contains("text")
            || class_lower.contains("prompt"))
}

fn text_key_score(key_lower: &str) -> i32 {
    match key_lower {
        "text_g" | "positive" | "positive_prompt" | "text_positive" | "prompt" | "text"
        | "string" | "tags" | "tag" | "nl_prompt" => 30,
        "orinalmessage" | "originalmessage" | "populated_text" | "wildcard_text" => 28,
        key if key.contains("positive") => 26,
        key if key.contains("tags") => 24,
        key if text_key_like(key) => 22,
        _ => 4,
    }
}

fn is_lora_only_text(text: &str) -> bool {
    let mut rest = text.trim();
    if rest.is_empty() {
        return false;
    }
    let mut found = false;
    loop {
        rest = rest.trim_start_matches(|ch: char| ch.is_whitespace() || ch == ',');
        if rest.is_empty() {
            return found;
        }
        if !rest.to_ascii_lowercase().starts_with("<lora:") {
            return false;
        }
        let Some(end) = rest.find('>') else {
            return false;
        };
        found = true;
        rest = &rest[end + 1..];
    }
}

fn is_sampler_class(class_lower: &str) -> bool {
    class_lower.contains("ksampler")
        || class_lower.contains("sampler_custom")
        || class_lower.contains("samplercustom")
}

#[derive(Clone)]
struct TextCandidate {
    text: String,
    key: String,
    class_lower: String,
    title_lower: String,
    node_id: String,
    class_type: String,
    title: String,
}

fn clean_prompt_text(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || is_lora_only_text(trimmed) {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn join_prompt_parts(parts: &[String], separator: &str) -> Option<String> {
    let filtered: Vec<&str> = parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect();
    if filtered.is_empty() {
        None
    } else {
        Some(filtered.join(separator))
    }
}

fn resolve_prompt_value(
    nodes: &BTreeMap<String, PromptNode>,
    value: &Value,
    stack: &mut HashSet<String>,
    depth: usize,
) -> Option<String> {
    if depth > 16 {
        return None;
    }
    if let Some((id, slot)) = link_target(value) {
        if !stack.insert(id.clone()) {
            return None;
        }
        let resolved = nodes
            .get(&id)
            .and_then(|node| resolve_prompt_link(nodes, node, slot, stack, depth + 1));
        stack.remove(&id);
        return resolved;
    }
    match value {
        Value::String(text) => clean_prompt_text(text),
        Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .filter_map(|item| resolve_prompt_value(nodes, item, stack, depth + 1))
                .collect();
            join_prompt_parts(&parts, ", ")
        }
        Value::Object(map) => resolve_prompt_object(nodes, map, stack, depth + 1),
        _ => None,
    }
}

fn resolve_prompt_object(
    nodes: &BTreeMap<String, PromptNode>,
    map: &Map<String, Value>,
    stack: &mut HashSet<String>,
    depth: usize,
) -> Option<String> {
    if depth > 16 {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    for (key, value) in map {
        let key_lower = key.to_lowercase();
        if is_noise_key(&key_lower) || key_lower == "items" || key_lower == "trigger_groups" {
            continue;
        }
        let is_text_field = value.as_str().is_some() && key_relevant_for_node(&key_lower, "");
        if is_text_field || value.is_object() || value.is_array() {
            if let Some(text) = resolve_prompt_value(nodes, value, stack, depth + 1) {
                parts.push(text);
            }
        }
    }
    join_prompt_parts(&parts, ", ")
}

fn resolve_trigger_words(inputs: &Map<String, Value>) -> Option<String> {
    if let Some(value) = inputs.get("toggle_trigger_words") {
        let groups = value
            .get("__value__")
            .and_then(Value::as_array)
            .or_else(|| value.as_array());
        if let Some(groups) = groups {
            if !groups.is_empty() {
                let mut parts: Vec<String> = Vec::new();
                for group in groups {
                    let active = group.get("active").and_then(Value::as_bool).unwrap_or(true);
                    if !active {
                        continue;
                    }
                    let text = group
                        .as_str()
                        .or_else(|| group.get("text").and_then(Value::as_str));
                    if let Some(text) = text.and_then(clean_prompt_text) {
                        parts.push(text);
                    }
                }
                return join_prompt_parts(&parts, ", ");
            }
        }
    }
    for key in ["orinalMessage", "originalMessage"] {
        if let Some(text) = inputs
            .get(key)
            .and_then(Value::as_str)
            .and_then(clean_prompt_text)
        {
            return Some(text);
        }
    }
    if let Some(raw) = inputs.get("trigger_groups").and_then(Value::as_str) {
        if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) {
            let parts: Vec<String> = items
                .iter()
                .filter_map(Value::as_str)
                .filter_map(clean_prompt_text)
                .collect();
            return join_prompt_parts(&parts, ", ");
        }
    }
    None
}

fn resolve_mce_config(
    nodes: &BTreeMap<String, PromptNode>,
    inputs: &Map<String, Value>,
    stack: &mut HashSet<String>,
    depth: usize,
) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if let Some(raw) = inputs.get("mce_config").and_then(Value::as_str) {
        if let Ok(config) = serde_json::from_str::<Value>(&sanitize_json_non_finite(raw)) {
            for key in ["base_prompt", "global_prompt"] {
                if let Some(text) = config
                    .get(key)
                    .and_then(Value::as_str)
                    .and_then(clean_prompt_text)
                {
                    parts.push(text);
                }
            }
            if let Some(characters) = config.get("characters").and_then(Value::as_array) {
                for character in characters {
                    let enabled = character
                        .get("enabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(true);
                    if !enabled {
                        continue;
                    }
                    if let Some(text) = character
                        .get("prompt")
                        .and_then(Value::as_str)
                        .and_then(clean_prompt_text)
                    {
                        parts.push(text);
                    }
                }
            }
        }
    }
    if parts.is_empty() {
        if let Some(value) = inputs.get("base_prompt") {
            if let Some(text) = resolve_prompt_value(nodes, value, stack, depth + 1) {
                parts.push(text);
            }
        }
    }
    join_prompt_parts(&parts, "\n\n")
}

fn resolve_prompt_link(
    nodes: &BTreeMap<String, PromptNode>,
    node: &PromptNode,
    slot: i64,
    stack: &mut HashSet<String>,
    depth: usize,
) -> Option<String> {
    if let Some(key) = selected_conditioning_key(node, slot) {
        if let Some(value) = node.inputs.get(key) {
            return resolve_prompt_value(nodes, value, stack, depth + 1);
        }
    }
    resolve_prompt_node(nodes, node, stack, depth)
}

fn resolve_prompt_node(
    nodes: &BTreeMap<String, PromptNode>,
    node: &PromptNode,
    stack: &mut HashSet<String>,
    depth: usize,
) -> Option<String> {
    if depth > 16 {
        return None;
    }
    let class_lower = node.class_type.to_lowercase();

    if class_lower.contains("triggerword") || node.inputs.contains_key("toggle_trigger_words") {
        return resolve_trigger_words(&node.inputs);
    }

    let is_tipo = class_lower == "tipo"
        || (node.inputs.contains_key("tags")
            && node.inputs.contains_key("nl_prompt")
            && node.inputs.contains_key("tipo_model"));
    if is_tipo {
        let tags = node
            .inputs
            .get("tags")
            .and_then(|value| resolve_prompt_value(nodes, value, stack, depth + 1));
        let nl_prompt = node
            .inputs
            .get("nl_prompt")
            .and_then(|value| resolve_prompt_value(nodes, value, stack, depth + 1));
        return join_prompt_parts(
            &[tags.unwrap_or_default(), nl_prompt.unwrap_or_default()],
            "\n",
        );
    }

    if class_lower.contains("multicharacter") || node.inputs.contains_key("mce_config") {
        return resolve_mce_config(nodes, &node.inputs, stack, depth);
    }

    let has_join_string_inputs = node.inputs.keys().any(|key| {
        let key_lower = key.to_lowercase();
        key_lower == "string" || key_lower.starts_with("string_")
    });
    if class_lower.contains("joinstring") || has_join_string_inputs {
        let delimiter = node
            .inputs
            .get("delimiter")
            .and_then(Value::as_str)
            .unwrap_or(", ");
        let mut indexed: Vec<(u32, &Value)> = Vec::new();
        for (key, value) in &node.inputs {
            let key_lower = key.to_lowercase();
            if let Some(rest) = key_lower.strip_prefix("string_") {
                if let Ok(index) = rest.parse::<u32>() {
                    indexed.push((index, value));
                }
            } else if key_lower == "string" {
                indexed.push((0, value));
            }
        }
        indexed.sort_by_key(|(index, _)| *index);
        let parts: Vec<String> = indexed
            .into_iter()
            .filter_map(|(_, value)| resolve_prompt_value(nodes, value, stack, depth + 1))
            .collect();
        return join_prompt_parts(&parts, delimiter);
    }

    if class_lower.contains("textconcatenate")
        || (node.inputs.contains_key("text_a") && node.inputs.contains_key("text_b"))
    {
        let delimiter = node
            .inputs
            .get("delimiter")
            .and_then(Value::as_str)
            .unwrap_or(", ");
        let mut parts: Vec<String> = Vec::new();
        for key in ["text_a", "text_b", "text_c", "text_d"] {
            if let Some(value) = node.inputs.get(key) {
                if let Some(text) = resolve_prompt_value(nodes, value, stack, depth + 1) {
                    parts.push(text);
                }
            }
        }
        return join_prompt_parts(&parts, delimiter);
    }

    if class_lower.contains("textbox") && !node.inputs.contains_key("text") {
        let mut parts: Vec<String> = Vec::new();
        for key in ["text1", "text2", "text3", "text4"] {
            if let Some(value) = node.inputs.get(key) {
                if let Some(text) = resolve_prompt_value(nodes, value, stack, depth + 1) {
                    parts.push(text);
                }
            }
        }
        return join_prompt_parts(&parts, ", ");
    }

    for key in [
        "populated_text",
        "wildcard_text",
        "text",
        "string",
        "prompt",
        "tags",
        "nl_prompt",
        "text_0",
        "text_1",
        "value",
    ] {
        if key == "value"
            && !(class_lower.contains("string")
                || class_lower.contains("text")
                || class_lower.contains("prompt"))
        {
            continue;
        }
        if let Some(value) = node.inputs.get(key) {
            if let Some(text) = resolve_prompt_value(nodes, value, stack, depth + 1) {
                return Some(text);
            }
        }
    }
    None
}

fn composite_candidate_key(node: &PromptNode) -> String {
    let class_lower = node.class_type.to_lowercase();
    if class_lower == "tipo"
        || (node.inputs.contains_key("tags") && node.inputs.contains_key("nl_prompt"))
    {
        return "tags".to_owned();
    }
    if class_lower.contains("triggerword") || node.inputs.contains_key("toggle_trigger_words") {
        return "orinalmessage".to_owned();
    }
    if class_lower.contains("multicharacter") || node.inputs.contains_key("mce_config") {
        return "mce_config".to_owned();
    }
    if class_lower.contains("joinstring") {
        return "string".to_owned();
    }
    if class_lower.contains("textconcatenate") || class_lower.contains("textbox") {
        return "text".to_owned();
    }
    for key in [
        "text",
        "populated_text",
        "wildcard_text",
        "string",
        "prompt",
        "tags",
        "nl_prompt",
    ] {
        if node.inputs.contains_key(key) {
            return key.to_owned();
        }
    }
    "text".to_owned()
}

fn collect_nested_text_candidates(
    nodes: &BTreeMap<String, PromptNode>,
    value: &Value,
    node: &PromptNode,
    node_id: &str,
    visited: &mut HashSet<String>,
    depth: usize,
    out: &mut Vec<TextCandidate>,
) {
    if depth > 12 {
        return;
    }
    match value {
        Value::Object(map) => {
            for (key, item) in map {
                let key_lower = key.to_lowercase();
                if is_noise_key(&key_lower)
                    || matches!(
                        key_lower.as_str(),
                        "items"
                            | "toggle_trigger_words"
                            | "loras"
                            | "trigger_groups"
                            | "mce_config"
                            | "format"
                    )
                {
                    continue;
                }
                if let Some(text) = item.as_str() {
                    if key_relevant_for_node(&key_lower, &node.class_type.to_lowercase()) {
                        if let Some(text) = clean_prompt_text(text) {
                            out.push(TextCandidate {
                                text,
                                key: key_lower,
                                class_lower: node.class_type.to_lowercase(),
                                title_lower: node.title.to_lowercase(),
                                node_id: node_id.to_owned(),
                                class_type: node.class_type.clone(),
                                title: node.title.clone(),
                            });
                        }
                    }
                } else if link_id(item).is_some() {
                    collect_text_candidates(nodes, item, visited, depth + 1, out);
                } else if item.is_object() || item.is_array() {
                    collect_nested_text_candidates(
                        nodes,
                        item,
                        node,
                        node_id,
                        visited,
                        depth + 1,
                        out,
                    );
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                if let Some(text) = item.as_str() {
                    if let Some(text) = clean_prompt_text(text) {
                        out.push(TextCandidate {
                            text,
                            key: "text".to_owned(),
                            class_lower: node.class_type.to_lowercase(),
                            title_lower: node.title.to_lowercase(),
                            node_id: node_id.to_owned(),
                            class_type: node.class_type.clone(),
                            title: node.title.clone(),
                        });
                    }
                } else if link_id(item).is_some() {
                    collect_text_candidates(nodes, item, visited, depth + 1, out);
                } else if item.is_object() || item.is_array() {
                    collect_nested_text_candidates(
                        nodes,
                        item,
                        node,
                        node_id,
                        visited,
                        depth + 1,
                        out,
                    );
                }
            }
        }
        _ => {}
    }
}

fn collect_node_direct_candidates(
    nodes: &BTreeMap<String, PromptNode>,
    node: &PromptNode,
    node_id: &str,
    visited: &mut HashSet<String>,
    depth: usize,
    out: &mut Vec<TextCandidate>,
) {
    let class_lower = node.class_type.to_lowercase();
    let title_lower = node.title.to_lowercase();

    if let Some(text) = resolve_prompt_node(nodes, node, &mut HashSet::new(), 0) {
        if let Some(text) = clean_prompt_text(&text) {
            out.push(TextCandidate {
                text,
                key: composite_candidate_key(node),
                class_lower: class_lower.clone(),
                title_lower: title_lower.clone(),
                node_id: node_id.to_owned(),
                class_type: node.class_type.clone(),
                title: node.title.clone(),
            });
        }
    }

    for (key, input) in &node.inputs {
        let key_lower = key.to_lowercase();
        if let Some(text) = input.as_str() {
            if key_relevant_for_node(&key_lower, &class_lower) {
                if let Some(text) = clean_prompt_text(text) {
                    out.push(TextCandidate {
                        text,
                        key: key_lower,
                        class_lower: class_lower.clone(),
                        title_lower: title_lower.clone(),
                        node_id: node_id.to_owned(),
                        class_type: node.class_type.clone(),
                        title: node.title.clone(),
                    });
                }
            }
        } else if link_id(input).is_none() && (input.is_object() || input.is_array()) {
            if is_noise_key(&key_lower)
                || matches!(
                    key_lower.as_str(),
                    "toggle_trigger_words"
                        | "mce_config"
                        | "loras"
                        | "trigger_groups"
                        | "selection_data"
                        | "filter_data"
                        | "format"
                )
            {
                continue;
            }
            collect_nested_text_candidates(nodes, input, node, node_id, visited, depth + 1, out);
        }
    }
}

fn collect_text_candidates(
    nodes: &BTreeMap<String, PromptNode>,
    value: &Value,
    visited: &mut HashSet<String>,
    depth: usize,
    out: &mut Vec<TextCandidate>,
) {
    if depth > 12 {
        return;
    }
    if let Some((id, slot)) = link_target(value) {
        if !visited.insert(id.clone()) {
            return;
        }
        let Some(node) = nodes.get(&id) else {
            return;
        };
        collect_node_direct_candidates(nodes, node, &id, visited, depth, out);
        if let Some(key) = selected_conditioning_key(node, slot) {
            if let Some(input) = node.inputs.get(key) {
                collect_text_candidates(nodes, input, visited, depth + 1, out);
            }
        } else {
            for input in node.inputs.values() {
                if link_id(input).is_some() {
                    collect_text_candidates(nodes, input, visited, depth + 1, out);
                }
            }
        }
    } else if let Some(text) = value.as_str() {
        if let Some(text) = clean_prompt_text(text) {
            out.push(TextCandidate {
                text,
                key: "text".to_owned(),
                class_lower: String::new(),
                title_lower: String::new(),
                node_id: String::new(),
                class_type: String::new(),
                title: String::new(),
            });
        }
    } else if value.is_object() || value.is_array() {
        collect_nested_text_candidates(
            nodes,
            value,
            &PromptNode {
                class_type: String::new(),
                inputs: Map::new(),
                title: String::new(),
            },
            "",
            visited,
            depth + 1,
            out,
        );
    }
}

fn preferred_prompt_keys(negative: bool) -> &'static [&'static str] {
    if negative {
        &[
            "negative",
            "negative_prompt",
            "text_negative",
            "text",
            "text_g",
            "text_l",
            "string",
        ]
    } else {
        &[
            "text",
            "text_g",
            "text_l",
            "string",
            "prompt",
            "positive",
            "positive_prompt",
            "text_positive",
            "tags",
            "tag",
            "nl_prompt",
            "populated_text",
            "wildcard_text",
        ]
    }
}

fn score_text_candidate(
    candidate: &TextCandidate,
    negative: bool,
    exclude: &str,
) -> Option<(i32, PromptCandidateDebug)> {
    let trimmed = candidate.text.trim();
    if trimmed.is_empty() || trimmed == exclude || is_lora_only_text(trimmed) {
        return None;
    }
    let mut score = text_key_score(&candidate.key);
    let negative_hint = candidate.key.contains("negative")
        || candidate.key.contains("ban")
        || candidate.key.contains("exclude")
        || candidate.class_lower.contains("negative")
        || candidate.title_lower.contains("negative");
    if negative {
        if negative_hint {
            score += 40;
        } else if candidate.key == "text" || candidate.key == "text_g" {
            score -= 10;
        }
        if candidate.class_lower.contains("cliptextencode") && negative_hint {
            score += 5;
        }
    } else {
        if negative_hint {
            return None;
        }
        if candidate.class_lower.contains("cliptextencode") {
            score += 2;
        }
    }
    if trimmed.len() > 80 {
        score += 1;
    }
    let strategy = if candidate.node_id.is_empty() {
        "direct-value"
    } else if preferred_prompt_keys(negative).contains(&candidate.key.as_str()) {
        "preferred-key"
    } else {
        "semantic-key"
    };
    Some((
        score,
        PromptCandidateDebug {
            text: trimmed.to_owned(),
            score,
            source_node_id: candidate.node_id.clone(),
            source_class: candidate.class_type.clone(),
            source_title: candidate.title.clone(),
            source_key: candidate.key.clone(),
            strategy: strategy.to_owned(),
            depth: 0,
        },
    ))
}

fn pick_text_candidate_with_debug(
    candidates: &[TextCandidate],
    negative: bool,
    exclude: &str,
) -> (String, Option<PromptSelectionDebug>) {
    let mut best_by_text: BTreeMap<String, (i32, usize, PromptCandidateDebug)> = BTreeMap::new();
    for candidate in candidates {
        let Some((score, debug)) = score_text_candidate(candidate, negative, exclude) else {
            continue;
        };
        let rank = (score, debug.text.len());
        let replace = match best_by_text.get(&debug.text) {
            None => true,
            Some((best_score, best_len, _)) => rank > (*best_score, *best_len),
        };
        if replace {
            best_by_text.insert(debug.text.clone(), (score, debug.text.len(), debug));
        }
    }
    let mut ordered: Vec<(i32, usize, PromptCandidateDebug)> = best_by_text.into_values().collect();
    ordered.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then(right.1.cmp(&left.1))
            .then(left.2.text.cmp(&right.2.text))
    });
    let Some((_, _, selected)) = ordered.first() else {
        return (String::new(), None);
    };
    let selection = PromptSelectionDebug {
        selected_text: selected.text.clone(),
        strategy: selected.strategy.clone(),
        source_node_id: selected.source_node_id.clone(),
        source_class: selected.source_class.clone(),
        source_title: selected.source_title.clone(),
        source_key: selected.source_key.clone(),
        candidates: ordered.iter().map(|(_, _, item)| item.clone()).collect(),
    };
    (selected.text.clone(), Some(selection))
}

fn collect_graph_values(
    nodes: &BTreeMap<String, PromptNode>,
    value: &Value,
    visited: &mut HashSet<String>,
    depth: usize,
    models: &mut Vec<String>,
    loras: &mut Vec<String>,
    strings: &mut Vec<String>,
) {
    if depth > 16 {
        return;
    }
    if let Some((id, slot)) = link_target(value) {
        if !visited.insert(id.clone()) {
            return;
        }
        let Some(node) = nodes.get(&id) else {
            return;
        };
        let selected_key = selected_conditioning_key(node, slot);
        for (key, input) in &node.inputs {
            if let Some(selected) = selected_key {
                if key != selected {
                    continue;
                }
            }
            let key_lower = key.to_lowercase();
            if let Some(text) = input.as_str() {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if key_lower.contains("lora") && key_lower.ends_with("name") {
                    loras.push(trimmed.to_owned());
                } else if matches!(
                    key_lower.as_str(),
                    "ckpt_name" | "unet_name" | "model_name" | "checkpoint" | "model"
                ) && !trimmed.starts_with('{')
                {
                    models.push(trimmed.to_owned());
                }
                strings.push(trimmed.to_owned());
            } else {
                collect_graph_values(nodes, input, visited, depth + 1, models, loras, strings);
            }
        }
    }
}

fn extract_lora_refs(text: &str, regex: &Regex, out: &mut Vec<String>) {
    for captures in regex.captures_iter(text) {
        if let Some(name) = captures.get(1) {
            let cleaned = name.as_str().trim();
            if !cleaned.is_empty() {
                out.push(cleaned.to_owned());
            }
        }
    }
}

fn extract_comfy_prompt_summary(metadata: &mut ImageMetadata) {
    let nodes = parse_prompt_nodes(&metadata.prompt);
    if nodes.is_empty() {
        return;
    }
    let mut loras: Vec<String> = Vec::new();
    let mut models: Vec<String> = Vec::new();
    let mut all_strings: Vec<String> = Vec::new();
    let mut candidates: Vec<TextCandidate> = Vec::new();
    metadata.prompt_debug = Some(PromptDebugInfo::default());

    let ids = sorted_node_ids(&nodes);
    for id in &ids {
        let node = &nodes[id];
        let class_lower = node.class_type.to_lowercase();
        for (key, input) in &node.inputs {
            if let Some(text) = input.as_str() {
                all_strings.push(text.trim().to_owned());
                let key_lower = key.to_lowercase();
                if key_lower.contains("lora") && key_lower.ends_with("name") {
                    loras.push(text.trim().to_owned());
                }
            }
        }
        let mut direct_visited: HashSet<String> = HashSet::new();
        collect_node_direct_candidates(&nodes, node, id, &mut direct_visited, 0, &mut candidates);
        if !is_sampler_class(&class_lower) {
            continue;
        }

        if metadata.seed.is_empty() {
            for key in ["seed", "noise_seed"] {
                if let Some(value) = node.inputs.get(key) {
                    let text = value_text(value);
                    if !text.is_empty() {
                        metadata.seed = text;
                        break;
                    }
                }
            }
        }
        for (key, target) in [
            ("steps", &mut metadata.steps),
            ("cfg", &mut metadata.cfg),
            ("sampler_name", &mut metadata.sampler),
            ("scheduler", &mut metadata.scheduler),
        ] {
            if !target.is_empty() {
                continue;
            }
            if let Some(value) = node.inputs.get(key) {
                let text = value_text(value);
                if !text.is_empty() {
                    *target = text;
                }
            }
        }

        let mut positive_visited: HashSet<String> = HashSet::new();
        let mut positive_candidates: Vec<TextCandidate> = Vec::new();
        if let Some(positive_input) = node.inputs.get("positive") {
            collect_text_candidates(
                &nodes,
                positive_input,
                &mut positive_visited,
                0,
                &mut positive_candidates,
            );
        }
        let (positive, positive_debug) =
            pick_text_candidate_with_debug(&positive_candidates, false, "");

        let mut negative_visited: HashSet<String> = HashSet::new();
        let mut negative_candidates: Vec<TextCandidate> = Vec::new();
        if let Some(negative_input) = node.inputs.get("negative") {
            collect_text_candidates(
                &nodes,
                negative_input,
                &mut negative_visited,
                0,
                &mut negative_candidates,
            );
        }
        let (negative, negative_debug) =
            pick_text_candidate_with_debug(&negative_candidates, true, &positive);

        if metadata.positive.is_empty() && !positive.is_empty() {
            metadata.positive = positive;
            if let Some(debug) = positive_debug {
                if let Some(prompt_debug) = metadata.prompt_debug.as_mut() {
                    prompt_debug.positive = debug;
                }
            }
        }
        if metadata.negative.is_empty() && !negative.is_empty() && negative != metadata.positive {
            metadata.negative = negative;
            if let Some(debug) = negative_debug {
                if let Some(prompt_debug) = metadata.prompt_debug.as_mut() {
                    prompt_debug.negative = debug;
                }
            }
        }

        let mut model_visited: HashSet<String> = HashSet::new();
        if let Some(model_input) = node.inputs.get("model") {
            collect_graph_values(
                &nodes,
                model_input,
                &mut model_visited,
                0,
                &mut models,
                &mut loras,
                &mut all_strings,
            );
        }
        let mut prompt_visited: HashSet<String> = HashSet::new();
        if let Some(positive_input) = node.inputs.get("positive") {
            collect_graph_values(
                &nodes,
                positive_input,
                &mut prompt_visited,
                0,
                &mut models,
                &mut loras,
                &mut all_strings,
            );
        }
        break;
    }

    // Fallback: string text candidates collected from all nodes when sampler resolution failed.
    if metadata.positive.is_empty() {
        let (positive, mut positive_debug) =
            pick_text_candidate_with_debug(&candidates, false, &metadata.negative);
        if !positive.is_empty() {
            metadata.positive = positive;
            if let Some(debug) = positive_debug.as_mut() {
                debug.strategy = format!("fallback/{}", debug.strategy);
                if let Some(prompt_debug) = metadata.prompt_debug.as_mut() {
                    prompt_debug.positive = debug.clone();
                }
            }
        }
    }
    if metadata.negative.is_empty() {
        let (negative, mut negative_debug) =
            pick_text_candidate_with_debug(&candidates, true, &metadata.positive);
        if !negative.is_empty() && negative != metadata.positive {
            metadata.negative = negative;
            if let Some(debug) = negative_debug.as_mut() {
                debug.strategy = format!("fallback/{}", debug.strategy);
                if let Some(prompt_debug) = metadata.prompt_debug.as_mut() {
                    prompt_debug.negative = debug.clone();
                }
            }
        }
    }
    if metadata.model.is_empty() {
        metadata.model = models
            .iter()
            .find(|model| !model.trim().is_empty())
            .cloned()
            .unwrap_or_default();
    }

    if let Ok(regex) = Regex::new(r"(?i)<lora:([^:>]+):[^>]+>") {
        for text in &all_strings {
            extract_lora_refs(text, &regex, &mut loras);
        }
        extract_lora_refs(&metadata.positive, &regex, &mut loras);
        extract_lora_refs(&metadata.negative, &regex, &mut loras);
    }
    if let Ok(regex) = Regex::new(r"(?i)<lora:([^:>]+):[^>]+>") {
        for text in [metadata.positive.clone(), metadata.negative.clone()] {
            let cleaned = regex.replace_all(&text, "").trim().to_owned();
            if text == metadata.positive {
                metadata.positive = cleaned;
            } else {
                metadata.negative = cleaned;
            }
        }
    }
    metadata.loras = dedupe_preserve_order(loras);
}

/// Builds the searchable text blob stored alongside cached metadata (mirrors Go
/// `buildImageSearchTextFromCacheEntry`).
pub fn build_search_text(entry: &crate::types::ImageMetaCacheEntry) -> String {
    let mut parts: Vec<String> = vec![
        entry.name.clone(),
        entry.rel_path.clone(),
        entry.model.clone(),
        entry.sampler.clone(),
        entry.positive.clone(),
        entry.negative.clone(),
    ];
    if entry.width > 0 && entry.height > 0 {
        parts.push(format!("{}x{}", entry.width, entry.height));
    }
    parts.extend(entry.loras.iter().cloned());
    dedupe_preserve_order(parts).join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a1111_parameters() {
        let raw = "masterpiece, 1girl\nNegative prompt: lowres, bad anatomy\nSteps: 30, Sampler: DPM++ 2M, Schedule type: Karras, CFG scale: 7, Seed: 12345, Size: 1024x1024, Model hash: abc, Model: dreamShaper_8";
        let parsed = parse_a1111_parameters(raw);
        assert_eq!(parsed.positive, "masterpiece, 1girl");
        assert_eq!(parsed.negative, "lowres, bad anatomy");
        assert_eq!(parsed.steps, "30");
        assert_eq!(parsed.sampler, "DPM++ 2M");
        assert_eq!(parsed.scheduler, "Karras");
        assert_eq!(parsed.cfg, "7");
        assert_eq!(parsed.seed, "12345");
        assert_eq!(parsed.model, "dreamShaper_8");
    }

    #[test]
    fn parses_comfyui_prompt_summary() {
        let prompt = r#"{
            "3": {"class_type": "KSampler", "inputs": {"seed": 42, "steps": 20, "cfg": 7.5, "sampler_name": "euler", "scheduler": "normal", "positive": ["6", 0], "negative": ["7", 0], "model": ["4", 0]}},
            "4": {"class_type": "CheckpointLoaderSimple", "inputs": {"ckpt_name": "v1-5-pruned.safetensors"}},
            "6": {"class_type": "CLIPTextEncode", "inputs": {"text": "a beautiful landscape <lora:detail:0.8>", "clip": ["4", 1]}},
            "7": {"class_type": "CLIPTextEncode", "inputs": {"text": "blurry, ugly", "clip": ["4", 1]}},
            "10": {"class_type": "LoraLoader", "inputs": {"lora_name": "style.safetensors", "model": ["4", 0], "clip": ["4", 1]}}
        }"#;
        let metadata = ImageMetadata {
            rel_path: "a.png".into(),
            prompt: prompt.into(),
            ..ImageMetadata::default()
        };
        let mut metadata = metadata;
        extract_comfy_prompt_summary(&mut metadata);
        assert_eq!(metadata.positive, "a beautiful landscape");
        assert_eq!(metadata.negative, "blurry, ugly");
        assert_eq!(metadata.model, "v1-5-pruned.safetensors");
        assert_eq!(metadata.sampler, "euler");
        assert_eq!(metadata.scheduler, "normal");
        assert_eq!(metadata.seed, "42");
        assert_eq!(metadata.steps, "20");
        assert_eq!(metadata.cfg, "7.5");
        assert!(metadata.loras.contains(&"detail".to_owned()));
        let debug = metadata.prompt_debug.as_ref().expect("prompt debug");
        assert_eq!(
            debug.positive.selected_text,
            "a beautiful landscape <lora:detail:0.8>"
        );
        assert_eq!(debug.positive.strategy, "preferred-key");
        assert_eq!(debug.positive.source_node_id, "6");
        assert!(!debug.positive.candidates.is_empty());
        assert_eq!(debug.negative.selected_text, "blurry, ugly");
        assert_eq!(debug.negative.source_node_id, "7");
    }

    #[test]
    fn parses_tipo_positive_prompt() {
        let prompt = r#"{
            "1": {"class_type": "UNETLoader", "inputs": {"unet_name": "anima\\silvermoonmixAnima_v2329BTurbo.safetensors"}},
            "5": {"class_type": "KSampler", "inputs": {"positive": ["42", 0], "negative": ["45", 0], "model": ["54", 0], "seed": 6336692934997475, "steps": 8, "cfg": 1.0, "sampler_name": "euler_ancestral", "scheduler": "simple"}},
            "42": {"class_type": "CLIPTextEncode", "inputs": {"text": ["tipo", 0], "clip": ["54", 1]}, "_meta": {"title": "CLIP Text Encode (Positive Prompt)"}},
            "45": {"class_type": "CLIPTextEncode", "inputs": {"text": "worst quality, low quality", "clip": ["54", 1]}, "_meta": {"title": "CLIP Text Encode (Negative Prompt)"}},
            "54": {"class_type": "Lora Loader (LoraManager)", "inputs": {"text": "<lora:AnimaLora\\cs\\Queen\\Queen_Anima-step00005000:1>", "model": ["1", 0], "clip": ["17", 0]}},
            "tipo": {"class_type": "TIPO", "inputs": {"tags": "Queen, 1girl, solo, black hair, red eyes", "nl_prompt": "", "ban_tags": "lowres", "format": "<|general|>, <|quality|>", "tipo_model": "KBlueLeaf/TIPO-v2.1-1B-A200M"}}
        }"#;
        let mut metadata = ImageMetadata {
            rel_path: "a.png".into(),
            prompt: prompt.into(),
            ..ImageMetadata::default()
        };
        extract_comfy_prompt_summary(&mut metadata);
        assert_eq!(
            metadata.positive,
            "Queen, 1girl, solo, black hair, red eyes"
        );
        assert_eq!(metadata.negative, "worst quality, low quality");
        assert_eq!(
            metadata.model,
            "anima\\silvermoonmixAnima_v2329BTurbo.safetensors"
        );
        assert_eq!(
            metadata.loras,
            vec!["AnimaLora\\cs\\Queen\\Queen_Anima-step00005000".to_owned()]
        );
    }

    #[test]
    fn parses_tipo_join_string_positive_prompt() {
        let prompt = r#"{
            "5": {"class_type": "KSampler", "inputs": {"positive": ["42", 0], "negative": ["45", 0]}},
            "42": {"class_type": "CLIPTextEncode", "inputs": {"text": ["tipo", 0]}},
            "45": {"class_type": "CLIPTextEncode", "inputs": {"text": "bad anatomy"}},
            "tipo": {"class_type": "TIPO", "inputs": {"tags": ["37", 0], "nl_prompt": "", "ban_tags": "", "tipo_model": "TIPO"}},
            "37": {"class_type": "JoinStringMulti", "inputs": {"delimiter": ", ", "inputcount": 2, "string_1": ["33", 0], "string_2": ["29", 0]}},
            "33": {"class_type": "StringConstantMultiline", "inputs": {"string": "firefly, 1girl", "strip_newlines": true}},
            "29": {"class_type": "StringConstantMultiline", "inputs": {"string": "masterpiece, best quality", "strip_newlines": true}}
        }"#;
        let mut metadata = ImageMetadata {
            rel_path: "a.png".into(),
            prompt: prompt.into(),
            ..ImageMetadata::default()
        };
        extract_comfy_prompt_summary(&mut metadata);
        assert_eq!(
            metadata.positive,
            "firefly, 1girl, masterpiece, best quality"
        );
        assert_eq!(metadata.negative, "bad anatomy");
    }

    #[test]
    fn parses_lora_manager_trigger_words_as_positive_prompt() {
        let prompt = r#"{
            "4": {"class_type": "CLIPTextEncode", "inputs": {"text": "worst quality"}},
            "5": {"class_type": "KSampler", "inputs": {"positive": ["90", 0], "negative": ["4", 0], "model": ["78", 0]}},
            "78": {"class_type": "Lora Loader (LoraManager)", "inputs": {"text": "<lora:Queen-000011:1>", "model": ["47", 0], "clip": ["47", 1]}},
            "89": {"class_type": "CLIPTextEncode", "inputs": {"text": ["113", 0], "clip": ["78", 1]}},
            "90": {"class_type": "ConditioningCombine", "inputs": {"conditioning_1": ["97", 0], "conditioning_2": ["89", 0]}},
            "97": {"class_type": "CLIPTextEncode", "inputs": {"text": "", "clip": ["78", 1]}},
            "113": {"class_type": "TriggerWord Toggle (LoraManager)", "inputs": {
                "toggle_trigger_words": {"__value__": [
                    {"text": "Queen, 1girl, solo, black hair, red eyes", "active": true, "items": [{"text": "Queen"}, {"text": "1girl"}]},
                    {"text": "disabled trigger", "active": false}
                ]},
                "orinalMessage": "Queen, 1girl, solo, black hair, red eyes",
                "trigger_groups": "[\"Queen, 1girl, solo, black hair, red eyes\"]",
                "trigger_words": ["78", 2]
            }}
        }"#;
        let mut metadata = ImageMetadata {
            rel_path: "a.png".into(),
            prompt: prompt.into(),
            ..ImageMetadata::default()
        };
        extract_comfy_prompt_summary(&mut metadata);
        assert_eq!(
            metadata.positive,
            "Queen, 1girl, solo, black hair, red eyes"
        );
        assert_eq!(metadata.negative, "worst quality");
    }

    #[test]
    fn ignores_lora_tag_only_positive_prompt() {
        let prompt = r#"{
            "4": {"class_type": "CLIPTextEncode", "inputs": {"text": "worst quality"}},
            "5": {"class_type": "KSampler", "inputs": {"positive": ["97", 0], "negative": ["4", 0]}},
            "78": {"class_type": "Lora Loader (LoraManager)", "inputs": {"text": "<lora:jinlonggongzhu:1.00>"}},
            "97": {"class_type": "CLIPTextEncode", "inputs": {"text": "", "clip": ["78", 1]}}
        }"#;
        let mut metadata = ImageMetadata {
            rel_path: "a.png".into(),
            prompt: prompt.into(),
            ..ImageMetadata::default()
        };
        extract_comfy_prompt_summary(&mut metadata);
        assert_eq!(metadata.positive, "");
        assert_eq!(metadata.negative, "worst quality");
        assert_eq!(metadata.loras, vec!["jinlonggongzhu".to_owned()]);
    }

    #[test]
    fn parses_multi_character_editor_prompt() {
        let config = r#"{"base_prompt":"","global_prompt":"<lora:foo:1>\nglobal tags","characters":[{"prompt":"character one","enabled":true},{"prompt":"disabled character","enabled":false}]}"#;
        let prompt = serde_json::json!({
            "5": {"class_type": "KSampler", "inputs": {"positive": ["4", 0], "negative": ["5b", 0]}},
            "4": {"class_type": "PCLazyTextEncode", "inputs": {"text": ["2", 0]}},
            "2": {"class_type": "MultiCharacterEditorNode", "inputs": {"base_prompt": "", "mce_config": config}},
            "5b": {"class_type": "PCLazyTextEncode", "inputs": {"text": "bad anatomy"}}
        })
        .to_string();
        let mut metadata = ImageMetadata {
            rel_path: "a.png".into(),
            prompt,
            ..ImageMetadata::default()
        };
        extract_comfy_prompt_summary(&mut metadata);
        assert_eq!(metadata.positive, "global tags\n\ncharacter one");
        assert_eq!(metadata.negative, "bad anatomy");
        assert_eq!(metadata.loras, vec!["foo".to_owned()]);
    }

    #[test]
    fn parses_prompt_json_with_non_finite_numbers() {
        let prompt = r#"{
            "5": {"class_type": "KSampler", "inputs": {"positive": ["6", 0], "negative": ["7", 0], "cfg": Infinity, "is_changed": [NaN]}},
            "6": {"class_type": "CLIPTextEncode", "inputs": {"text": "a girl, masterpiece"}},
            "7": {"class_type": "CLIPTextEncode", "inputs": {"text": "blurry, low quality"}}
        }"#;
        let mut metadata = ImageMetadata {
            rel_path: "a.png".into(),
            prompt: prompt.into(),
            ..ImageMetadata::default()
        };
        extract_comfy_prompt_summary(&mut metadata);
        assert_eq!(metadata.positive, "a girl, masterpiece");
        assert_eq!(metadata.negative, "blurry, low quality");
    }

    #[test]
    fn routes_conditioning_output_slots() {
        let prompt = r#"{
            "5": {"class_type": "KSampler", "inputs": {"positive": ["249", 0], "negative": ["249", 1]}},
            "249": {"class_type": "MOSSImageControl", "inputs": {"positive": ["170", 0], "negative": ["171", 0], "strength": ["248", 4]}},
            "170": {"class_type": "CLIPTextEncode", "inputs": {"text": "positive prompt"}},
            "171": {"class_type": "CLIPTextEncode", "inputs": {"text": "negative prompt"}}
        }"#;
        let mut metadata = ImageMetadata {
            rel_path: "a.png".into(),
            prompt: prompt.into(),
            ..ImageMetadata::default()
        };
        extract_comfy_prompt_summary(&mut metadata);
        assert_eq!(metadata.positive, "positive prompt");
        assert_eq!(metadata.negative, "negative prompt");
    }

    #[test]
    fn extracts_png_text_chunks() {
        let dir = std::env::temp_dir().join(format!("comfy-meta-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sample.png");
        let image = image::RgbaImage::from_pixel(4, 3, image::Rgba([255, 0, 0, 255]));
        image.save(&path).unwrap();

        let mut bytes = std::fs::read(&path).unwrap();
        let mut chunk: Vec<u8> = Vec::new();
        chunk.extend_from_slice(&[0, 0, 0, 0]);
        let data = b"prompt\0hello world";
        let len = (data.len() as u32).to_be_bytes();
        chunk[..4].copy_from_slice(&len);
        chunk.extend_from_slice(b"tEXt");
        chunk.extend_from_slice(data);
        chunk.extend_from_slice(&[0, 0, 0, 0]);
        // Insert before IEND (last 12 bytes)
        let insert_at = bytes.len() - 12;
        bytes.splice(insert_at..insert_at, chunk);
        std::fs::write(&path, &bytes).unwrap();

        let chunks = parse_png_text_chunks(&path).unwrap();
        assert_eq!(
            chunks.get("prompt").map(String::as_str),
            Some("hello world")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_itxt_chunks() {
        let mut data: Vec<u8> = b"workflow\0".to_vec();
        data.push(0); // uncompressed
        data.push(0); // method
        data.push(0); // lang
        data.push(0); // translated
        data.extend_from_slice(b"{\"nodes\":[]}");
        let (key, value) = parse_itxt_chunk(&data).unwrap();
        assert_eq!(key, "workflow");
        assert_eq!(value, "{\"nodes\":[]}");
    }
}
