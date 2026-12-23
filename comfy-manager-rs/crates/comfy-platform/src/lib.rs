//! Windows platform integration (hotkeys, single instance, shell, icons, dialogs, window).
//! Currently exposes the process memory readout used by the HUD and the native folder picker.

use std::path::PathBuf;

pub struct MemorySnapshot {
    /// Working set in bytes.
    pub working_set_bytes: u64,
    /// Private working set in bytes (pagefile-backed usage).
    pub private_bytes: u64,
}

/// Current process working set in bytes.
#[cfg(windows)]
pub fn current_rss_bytes() -> Option<u64> {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) != 0 {
            Some(counters.WorkingSetSize as u64)
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
pub fn current_rss_bytes() -> Option<u64> {
    None
}

#[cfg(windows)]
pub fn current_memory_snapshot() -> Option<MemorySnapshot> {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) != 0 {
            Some(MemorySnapshot {
                working_set_bytes: counters.WorkingSetSize as u64,
                private_bytes: counters.PagefileUsage as u64,
            })
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
pub fn current_memory_snapshot() -> Option<MemorySnapshot> {
    None
}

/// Opens the native folder picker dialog. Returns `None` when cancelled.
pub fn pick_folder(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).pick_folder()
}

/// Opens the native file picker dialog with optional extension filters (e.g. `["txt", "csv"]`).
pub fn pick_file(title: &str, extensions: &[&str]) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title(title);
    if !extensions.is_empty() {
        dialog = dialog.add_filter("支持的文件", extensions);
        dialog = dialog.add_filter("所有文件", &["*"]);
    }
    dialog.pick_file()
}
