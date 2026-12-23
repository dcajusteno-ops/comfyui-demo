use std::path::{Path, PathBuf};

/// Filesystem locations used by the app (mirrors Go app/data dir discovery).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub app_dir: PathBuf,
    pub data_dir: PathBuf,
}

fn is_target_profile_dir(dir: &Path) -> bool {
    let Some(name) = dir.file_name().and_then(|value| value.to_str()) else {
        return false;
    };
    if name != "debug" && name != "release" {
        return false;
    }
    dir.parent()
        .and_then(|parent| parent.file_name())
        .and_then(|value| value.to_str())
        .map(|value| value == "target")
        .unwrap_or(false)
}

pub fn discover() -> AppPaths {
    let app_dir = if let Some(override_dir) = std::env::var_os("COMFY_APP_DIR") {
        PathBuf::from(override_dir)
    } else {
        let exe = std::env::current_exe().unwrap_or_default();
        let exe_dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        if is_target_profile_dir(&exe_dir) {
            exe_dir
                .parent()
                .and_then(|target| target.parent())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| exe_dir.clone())
        } else {
            exe_dir
        }
    };
    let data_dir = if let Some(override_dir) = std::env::var_os("COMFY_DATA_DIR") {
        PathBuf::from(override_dir)
    } else {
        app_dir.join("data")
    };
    let _ = std::fs::create_dir_all(&data_dir);
    AppPaths { app_dir, data_dir }
}
