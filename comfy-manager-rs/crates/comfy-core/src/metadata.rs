use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use anyhow::{bail, Context, Result};
use flate2::read::ZlibDecoder;
use regex::Regex;
use serde_json::{Map, Value};

use crate::types::ImageMetadata;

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
        if let Ok(value) = serde_json::from_str::<Value>(&metadata.workflow) {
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

fn parse_prompt_nodes(prompt_raw: &str) -> BTreeMap<String, PromptNode> {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(prompt_raw) else {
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

fn link_id(value: &Value) -> Option<String> {
    let array = value.as_array()?;
    match array.first()? {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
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
    key_lower.contains("text") || key_lower.contains("prompt") || key_lower == "string"
}

fn text_key_score(key_lower: &str) -> i32 {
    match key_lower {
        "text_g" | "positive" | "positive_prompt" | "text_positive" | "prompt" | "text"
        | "string" => 30,
        key if key.contains("positive") => 26,
        key if text_key_like(key) => 22,
        _ => 4,
    }
}

fn is_sampler_class(class_lower: &str) -> bool {
    class_lower.contains("ksampler")
        || class_lower.contains("sampler_custom")
        || class_lower.contains("samplercustom")
}

fn collect_text_candidates(
    nodes: &BTreeMap<String, PromptNode>,
    value: &Value,
    visited: &mut HashSet<String>,
    depth: usize,
    out: &mut Vec<(String, String, String, String)>,
) {
    if depth > 12 {
        return;
    }
    if let Some(id) = link_id(value) {
        if !visited.insert(id.clone()) {
            return;
        }
        let Some(node) = nodes.get(&id) else {
            return;
        };
        for (key, input) in &node.inputs {
            let key_lower = key.to_lowercase();
            if let Some(text) = input.as_str() {
                if !text.trim().is_empty() && text_key_like(&key_lower) {
                    out.push((
                        text.trim().to_owned(),
                        key_lower.clone(),
                        node.class_type.to_lowercase(),
                        node.title.to_lowercase(),
                    ));
                }
            } else if link_id(input).is_some() {
                collect_text_candidates(nodes, input, visited, depth + 1, out);
            }
        }
        if let Some(text) = node.inputs.get("string").and_then(Value::as_str) {
            if !text.trim().is_empty() {
                out.push((
                    text.trim().to_owned(),
                    "string".to_owned(),
                    node.class_type.to_lowercase(),
                    node.title.to_lowercase(),
                ));
            }
        }
    } else if let Some(text) = value.as_str() {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            out.push((
                trimmed.to_owned(),
                "text".to_owned(),
                String::new(),
                String::new(),
            ));
        }
    }
}

fn pick_text_candidate(
    candidates: &[(String, String, String, String)],
    negative: bool,
    exclude: &str,
) -> String {
    let mut best: Option<(i32, usize, &str)> = None;
    for (text, key, class_type, title) in candidates {
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed == exclude {
            continue;
        }
        let mut score = text_key_score(key);
        let negative_hint = key.contains("negative")
            || class_type.contains("negative")
            || title.contains("negative");
        if negative {
            if negative_hint {
                score += 40;
            } else if key == "text" || key == "text_g" {
                score -= 10;
            }
            if class_type.contains("cliptextencode") && negative_hint {
                score += 5;
            }
        } else {
            if negative_hint {
                score -= 45;
            }
            if class_type.contains("cliptextencode") {
                score += 2;
            }
        }
        if trimmed.len() > 80 {
            score += 1;
        }
        let rank = (score, trimmed.len());
        let replace = match best {
            None => true,
            Some((best_score, best_len, _)) => rank > (best_score, best_len),
        };
        if replace {
            best = Some((rank.0, rank.1, trimmed));
        }
    }
    best.map(|(_, _, text)| text.to_owned()).unwrap_or_default()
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
    if let Some(id) = link_id(value) {
        if !visited.insert(id.clone()) {
            return;
        }
        let Some(node) = nodes.get(&id) else {
            return;
        };
        for (key, input) in &node.inputs {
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
    let mut candidates: Vec<(String, String, String, String)> = Vec::new();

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
                if text_key_like(&key_lower) && !text.trim().is_empty() {
                    candidates.push((
                        text.trim().to_owned(),
                        key_lower,
                        class_lower.clone(),
                        node.title.to_lowercase(),
                    ));
                }
            }
        }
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
        let mut positive_candidates: Vec<(String, String, String, String)> = Vec::new();
        if let Some(positive_input) = node.inputs.get("positive") {
            collect_text_candidates(
                &nodes,
                positive_input,
                &mut positive_visited,
                0,
                &mut positive_candidates,
            );
        }
        let positive = pick_text_candidate(&positive_candidates, false, "");

        let mut negative_visited: HashSet<String> = HashSet::new();
        let mut negative_candidates: Vec<(String, String, String, String)> = Vec::new();
        if let Some(negative_input) = node.inputs.get("negative") {
            collect_text_candidates(
                &nodes,
                negative_input,
                &mut negative_visited,
                0,
                &mut negative_candidates,
            );
        }
        let negative = pick_text_candidate(&negative_candidates, true, &positive);

        if metadata.positive.is_empty() && !positive.is_empty() {
            metadata.positive = positive;
        }
        if metadata.negative.is_empty() && !negative.is_empty() && negative != metadata.positive {
            metadata.negative = negative;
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
        let positive = pick_text_candidate(&candidates, false, "");
        if !positive.is_empty() {
            metadata.positive = positive;
        }
    }
    if metadata.negative.is_empty() {
        let negative = pick_text_candidate(&candidates, true, &metadata.positive);
        if !negative.is_empty() && negative != metadata.positive {
            metadata.negative = negative;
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
