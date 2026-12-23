use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use base64::Engine;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

use crate::library::generated_id;
use crate::store::{read_json, write_json_atomic};

/// Mirrors Go `LauncherTool` JSON shape (all fields always serialized).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct LauncherTool {
    pub id: String,
    pub name: String,
    pub path: String,
    pub icon: String,
    pub args: String,
}

pub fn launcher_tools_file(data_dir: &Path) -> PathBuf {
    data_dir.join("launcher-tools.json")
}

pub fn icons_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("icons")
}

/// Mirrors Go `loadLauncherTools`: missing or malformed files yield an empty list.
pub fn load_launcher_tools(data_dir: &Path) -> Vec<LauncherTool> {
    read_json::<Vec<LauncherTool>>(&launcher_tools_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub fn save_launcher_tools(data_dir: &Path, tools: &[LauncherTool]) -> Result<()> {
    write_json_atomic(&launcher_tools_file(data_dir), tools)
}

pub fn add_launcher_tool(data_dir: &Path, mut tool: LauncherTool) -> Result<LauncherTool> {
    let mut tools = load_launcher_tools(data_dir);
    tool.id = generated_id("tool");
    tools.push(tool.clone());
    save_launcher_tools(data_dir, &tools)?;
    Ok(tool)
}

pub fn update_launcher_tool(data_dir: &Path, id: &str, tool: &LauncherTool) -> Result<()> {
    let mut tools = load_launcher_tools(data_dir);
    let Some(existing) = tools.iter_mut().find(|item| item.id == id) else {
        bail!("tool not found");
    };
    existing.name = tool.name.clone();
    existing.path = tool.path.clone();
    existing.icon = tool.icon.clone();
    existing.args = tool.args.clone();
    save_launcher_tools(data_dir, &tools)
}

pub fn delete_launcher_tool(data_dir: &Path, id: &str) -> Result<()> {
    let mut tools = load_launcher_tools(data_dir);
    tools.retain(|item| item.id != id);
    save_launcher_tools(data_dir, &tools)
}

/// Mirrors Go `RunLauncherTool`: validates the target, splits args on whitespace, and spawns
/// either `cmd.exe /c start "" target ...` for shell/web files or the executable directly.
pub fn run_launcher_tool(data_dir: &Path, id: &str) -> Result<()> {
    let tools = load_launcher_tools(data_dir);
    let Some(tool) = tools.iter().find(|item| item.id == id) else {
        bail!("tool not found");
    };
    let target_path = tool.path.trim();
    if target_path.is_empty() {
        bail!("tool path is empty");
    }
    let target = Path::new(target_path);
    match std::fs::metadata(target) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            bail!("tool file not found");
        }
        Err(error) => return Err(error.into()),
    }

    let args: Vec<&str> = if tool.args.trim().is_empty() {
        Vec::new()
    } else {
        tool.args.split_whitespace().collect()
    };
    let ext = target
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .unwrap_or_default();
    let mut command = match ext.as_str() {
        "bat" | "cmd" | "html" | "htm" | "url" => {
            let mut command = Command::new("cmd.exe");
            command.arg("/c").arg("start").arg("").arg(target_path);
            command
        }
        _ => Command::new(target_path),
    };
    command.args(args);
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            command.current_dir(parent);
        }
    }
    command.spawn().context("spawn launcher tool")?;
    Ok(())
}

/// Mirrors Go `ExtractIcon`: extracts the associated executable icon via PowerShell into
/// `data/icons/<md5(path)>.png` and returns it as a PNG data URL.
pub fn extract_icon(data_dir: &Path, path: &str) -> Result<String> {
    let dir = icons_dir(data_dir);
    std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    let mut hasher = Md5::new();
    hasher.update(path.as_bytes());
    let hash = hasher.finalize();
    let mut filename = String::with_capacity(hash.len() * 2 + 4);
    for byte in hash {
        use std::fmt::Write as _;
        let _ = write!(filename, "{byte:02x}");
    }
    filename.push_str(".png");
    let icon_path = dir.join(filename);
    if !icon_path.exists() {
        #[cfg(windows)]
        {
            let escape = |value: &str| value.replace('\'', "''");
            let script = format!(
                "Add-Type -AssemblyName System.Drawing; $icon = [System.Drawing.Icon]::ExtractAssociatedIcon('{}'); if ($icon) {{ $bitmap = $icon.ToBitmap(); $bitmap.Save('{}', [System.Drawing.Imaging.ImageFormat]::Png); $bitmap.Dispose(); $icon.Dispose() }}",
                escape(path),
                escape(&icon_path.to_string_lossy())
            );
            let output = Command::new("powershell")
                .arg("-NoProfile")
                .arg("-Command")
                .arg(format!("& {{{script}}}"))
                .output()
                .context("run powershell icon extraction")?;
            if !output.status.success() {
                bail!(
                    "powershell icon extraction failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                );
            }
        }
        #[cfg(not(windows))]
        {
            bail!("icon extraction is only supported on Windows");
        }
    }
    let bytes = std::fs::read(&icon_path)
        .with_context(|| format!("read extracted icon {}", icon_path.display()))?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:image/png;base64,{encoded}"))
}

/// Decodes a PNG data URL stored in `LauncherTool.icon` (Go-compatible).
pub fn decode_icon_data_url(data_url: &str) -> Option<Vec<u8>> {
    let encoded = data_url.strip_prefix("data:image/png;base64,")?;
    base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        let dir = std::env::temp_dir().join(format!(
            "comfy-launcher-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn crud_round_trip() {
        let dir = temp_dir("crud");
        assert!(load_launcher_tools(&dir).is_empty());

        let added = add_launcher_tool(
            &dir,
            LauncherTool {
                name: "模型合并器".to_owned(),
                path: "D:/tools/merge.exe".to_owned(),
                icon: "Terminal".to_owned(),
                args: "--listen 0.0.0.0".to_owned(),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!added.id.is_empty());
        let loaded = load_launcher_tools(&dir);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0], added);

        update_launcher_tool(
            &dir,
            &added.id,
            &LauncherTool {
                id: "ignored".to_owned(),
                name: "模型合并器 Pro".to_owned(),
                path: "D:/tools/merge-pro.exe".to_owned(),
                icon: "Wrench".to_owned(),
                args: "--port 8188".to_owned(),
            },
        )
        .unwrap();
        let loaded = load_launcher_tools(&dir);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, added.id);
        assert_eq!(loaded[0].name, "模型合并器 Pro");
        assert_eq!(loaded[0].path, "D:/tools/merge-pro.exe");
        assert_eq!(loaded[0].icon, "Wrench");
        assert_eq!(loaded[0].args, "--port 8188");

        delete_launcher_tool(&dir, &added.id).unwrap();
        assert!(load_launcher_tools(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_missing_tool_errors() {
        let dir = temp_dir("missing-update");
        let error = update_launcher_tool(&dir, "nope", &LauncherTool::default()).unwrap_err();
        assert!(error.to_string().contains("tool not found"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_file_loads_as_empty() {
        let dir = temp_dir("malformed");
        std::fs::write(launcher_tools_file(&dir), b"{not json").unwrap();
        assert!(load_launcher_tools(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_reports_missing_tool_empty_path_and_missing_file() {
        let dir = temp_dir("run-errors");
        let error = run_launcher_tool(&dir, "nope").unwrap_err();
        assert!(error.to_string().contains("tool not found"));

        let empty = add_launcher_tool(
            &dir,
            LauncherTool {
                name: "Empty".to_owned(),
                path: "   ".to_owned(),
                ..Default::default()
            },
        )
        .unwrap();
        let error = run_launcher_tool(&dir, &empty.id).unwrap_err();
        assert!(error.to_string().contains("tool path is empty"));

        let missing = add_launcher_tool(
            &dir,
            LauncherTool {
                name: "Missing".to_owned(),
                path: "Z:/definitely/missing/comfy-tool.exe".to_owned(),
                ..Default::default()
            },
        )
        .unwrap();
        let error = run_launcher_tool(&dir, &missing.id).unwrap_err();
        assert!(error.to_string().contains("tool file not found"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn decode_icon_data_url_handles_valid_and_invalid_values() {
        assert_eq!(
            decode_icon_data_url("data:image/png;base64,aGVsbG8=").unwrap(),
            b"hello"
        );
        assert!(decode_icon_data_url("Terminal").is_none());
        assert!(decode_icon_data_url("data:image/png;base64,***").is_none());
    }
}
