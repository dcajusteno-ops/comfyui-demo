use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};

use comfy_core::cache::{load_image_meta_cache, save_image_meta_cache};
use comfy_core::gallery::{scan_gallery, GalleryImage};
use comfy_core::library::{load_custom_roots, load_prompt_display_rows, PromptDisplayRow};
use comfy_core::metadata::{
    build_image_metadata, build_search_text, parse_png_text_chunks, read_image_dimensions,
};
use comfy_core::paths::{managed_image_roots, managed_roots_fingerprint, resolve_root_path};
use comfy_core::types::{CustomRoot, ImageMetaCacheEntry, ImageMetadata, METADATA_PARSER_VERSION};
use comfy_media::variants::{decode_rgba, ensure_variant};
use comfy_platform::watch::{watch_directories, DirectoryWatcher};

pub enum WorkerRequest {
    Scan {
        root_dir: PathBuf,
        output_dir: PathBuf,
        app_dir: Option<PathBuf>,
    },
    LoadThumb {
        root_dir: PathBuf,
        rel_path: String,
        kind: String,
    },
    LoadPreview {
        root_dir: PathBuf,
        rel_path: String,
    },
    ExtractMetadata {
        root_dir: PathBuf,
        rel_path: String,
        name: String,
        mod_time: String,
        size: i64,
    },
    LoadPromptLibrary,
    WarmVariants {
        root_dir: PathBuf,
        items: Vec<String>,
        preview_limit: usize,
    },
    FsChanged,
}

pub enum WorkerEvent {
    Scanned {
        images: Vec<GalleryImage>,
        custom_roots: Vec<CustomRoot>,
    },
    ThumbReady {
        rel_path: String,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        accent: [u8; 3],
        blur_width: u32,
        blur_height: u32,
        blur_rgba: Vec<u8>,
    },
    ThumbFailed {
        rel_path: String,
        error: String,
    },
    PreviewReady {
        rel_path: String,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    PreviewFailed {
        rel_path: String,
        error: String,
    },
    MetadataReady {
        entry: Box<ImageMetaCacheEntry>,
        metadata: Box<ImageMetadata>,
    },
    MetadataWarmed {
        entry: Box<ImageMetaCacheEntry>,
    },
    PromptLibraryReady {
        rows: Vec<PromptDisplayRow>,
    },
    OutputChanged,
    Error(String),
}

pub struct WorkerHandle {
    pub tx: Sender<WorkerRequest>,
    pub rx: Receiver<WorkerEvent>,
}

pub fn spawn(data_dir: PathBuf) -> WorkerHandle {
    let (request_tx, request_rx) = channel::<WorkerRequest>();
    let (event_tx, event_rx) = channel::<WorkerEvent>();
    let worker_request_tx = request_tx.clone();
    let thread_name = "comfy-worker".to_owned();
    let _ = std::thread::Builder::new()
        .name(thread_name)
        .spawn(move || worker_loop(request_rx, worker_request_tx, event_tx, data_dir));
    WorkerHandle {
        tx: request_tx,
        rx: event_rx,
    }
}

fn file_format_from_rel(rel_path: &str) -> String {
    let ext = rel_path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_lowercase();
    if ext.is_empty() {
        "png".to_owned()
    } else {
        ext
    }
}

fn scan_one_metadata(
    root_dir: &Path,
    rel_path: &str,
    name: &str,
    mod_time: &str,
    size: i64,
) -> Result<(ImageMetaCacheEntry, ImageMetadata), String> {
    let format = file_format_from_rel(rel_path);
    let abs_path = resolve_root_path(root_dir, rel_path)
        .map_err(|error| format!("resolve {rel_path}: {error}"))?;
    let (width, height) = read_image_dimensions(&abs_path);
    let chunks: BTreeMap<String, String> = if format == "png" {
        parse_png_text_chunks(&abs_path).unwrap_or_default()
    } else {
        BTreeMap::new()
    };
    let metadata = build_image_metadata(rel_path, &format, width, height, &chunks);
    let mut entry = ImageMetaCacheEntry {
        name: name.to_owned(),
        rel_path: rel_path.to_owned(),
        mod_time: mod_time.to_owned(),
        size,
        width,
        height,
        metadata_scanned: true,
        has_metadata: metadata.has_metadata,
        has_workflow: !metadata.workflow.is_empty(),
        positive: metadata.positive.clone(),
        negative: metadata.negative.clone(),
        model: metadata.model.clone(),
        sampler: metadata.sampler.clone(),
        loras: metadata.loras.clone(),
        search_text: String::new(),
        metadata_version: METADATA_PARSER_VERSION,
    };
    entry.search_text = build_search_text(&entry);
    Ok((entry, metadata))
}

fn flush_pending_cache(
    data_dir: &Path,
    pending: &mut BTreeMap<String, ImageMetaCacheEntry>,
) -> bool {
    if pending.is_empty() {
        return true;
    }
    let mut cache = load_image_meta_cache(data_dir);
    for (key, value) in pending.iter() {
        cache.insert(key.clone(), value.clone());
    }
    if save_image_meta_cache(data_dir, &cache).is_ok() {
        pending.clear();
        true
    } else {
        false
    }
}

struct WarmupTask {
    rel_path: String,
    name: String,
    mod_time: String,
    size: i64,
}

struct VariantTask {
    rel_path: String,
    preview: bool,
}

struct WorkerState {
    data_dir: PathBuf,
    diag: bool,
    pending_cache: BTreeMap<String, ImageMetaCacheEntry>,
    cache_dirty: bool,
    last_flush: Instant,
    warmup_root: PathBuf,
    warmup: VecDeque<WarmupTask>,
    warmup_skipped: HashSet<String>,
    warmup_done: usize,
    warmup_total: usize,
    variant_root: PathBuf,
    variant_warmup: VecDeque<VariantTask>,
    sync_root: Option<PathBuf>,
    sync_output: Option<PathBuf>,
    sync_app_dir: Option<PathBuf>,
    sync_custom_roots: Vec<CustomRoot>,
    sync_fingerprint: Option<u64>,
    sync_pending_fingerprint: Option<u64>,
    sync_pending_since: Option<Instant>,
    sync_watcher: Option<DirectoryWatcher>,
    sync_polling: bool,
    request_tx: Sender<WorkerRequest>,
}

impl WorkerState {
    fn flush_if_due(&mut self, interval: Duration) {
        if self.cache_dirty
            && self.last_flush.elapsed() >= interval
            && flush_pending_cache(&self.data_dir, &mut self.pending_cache)
        {
            self.cache_dirty = false;
            self.last_flush = Instant::now();
        }
    }

    fn current_fingerprint(&self) -> Option<u64> {
        let (Some(root_dir), Some(output_dir)) = (&self.sync_root, &self.sync_output) else {
            return None;
        };
        Some(managed_roots_fingerprint(
            root_dir,
            output_dir,
            &self.sync_custom_roots,
            self.sync_app_dir.as_deref(),
        ))
    }

    fn sync_after_quiet(&mut self, tx: &Sender<WorkerEvent>) {
        self.sync_pending_fingerprint = None;
        self.sync_pending_since = None;
        let Some(fingerprint) = self.current_fingerprint() else {
            return;
        };
        if self.sync_fingerprint != Some(fingerprint) {
            self.sync_fingerprint = Some(fingerprint);
            let _ = tx.send(WorkerEvent::OutputChanged);
        }
    }

    fn poll_output_sync(&mut self, tx: &Sender<WorkerEvent>, now: Instant) {
        let Some(fingerprint) = self.current_fingerprint() else {
            return;
        };
        match self.sync_fingerprint {
            None => {
                self.sync_fingerprint = Some(fingerprint);
            }
            Some(baseline) if fingerprint == baseline => {
                self.sync_pending_fingerprint = None;
                self.sync_pending_since = None;
            }
            _ => {
                if self.sync_pending_fingerprint != Some(fingerprint) {
                    self.sync_pending_fingerprint = Some(fingerprint);
                    self.sync_pending_since = Some(now);
                } else if self
                    .sync_pending_since
                    .map(|since| now.duration_since(since) >= Duration::from_millis(400))
                    .unwrap_or(true)
                {
                    self.sync_fingerprint = Some(fingerprint);
                    self.sync_pending_fingerprint = None;
                    self.sync_pending_since = None;
                    let _ = tx.send(WorkerEvent::OutputChanged);
                }
            }
        }
    }

    fn handle_request(&mut self, request: WorkerRequest, tx: &Sender<WorkerEvent>) {
        match request {
            WorkerRequest::Scan {
                root_dir,
                output_dir,
                app_dir,
            } => {
                let roots = load_custom_roots(&self.data_dir);
                let fingerprint =
                    managed_roots_fingerprint(&root_dir, &output_dir, &roots, app_dir.as_deref());
                self.sync_root = Some(root_dir.clone());
                self.sync_output = Some(output_dir.clone());
                self.sync_app_dir = app_dir.clone();
                self.sync_custom_roots = roots.clone();
                self.sync_fingerprint = Some(fingerprint);
                self.sync_pending_fingerprint = None;
                self.sync_pending_since = None;
                self.sync_watcher = None;
                let watch_roots = managed_image_roots(&root_dir, &output_dir, &roots);
                let watch_tx = self.request_tx.clone();
                let watcher = watch_directories(&watch_roots, move || {
                    let _ = watch_tx.send(WorkerRequest::FsChanged);
                });
                self.sync_polling = watcher.is_none();
                self.sync_watcher = watcher;
                let cache = load_image_meta_cache(&self.data_dir);
                let images =
                    scan_gallery(&root_dir, &output_dir, app_dir.as_deref(), &roots, &cache);
                drop(cache);
                let mut warmup = VecDeque::new();
                for image in &images {
                    if !image.metadata_scanned || image.width == 0 || image.height == 0 {
                        warmup.push_back(WarmupTask {
                            rel_path: image.rel_path.clone(),
                            name: image.name.clone(),
                            mod_time: image.mod_time.clone(),
                            size: image.size,
                        });
                    }
                }
                self.warmup_root = root_dir;
                self.warmup = warmup;
                self.warmup_skipped.clear();
                self.warmup_done = 0;
                self.warmup_total = self.warmup.len();
                self.variant_warmup.clear();
                if self.diag {
                    eprintln!("[diag] metadata warmup queued {} images", self.warmup_total);
                }
                let _ = tx.send(WorkerEvent::Scanned {
                    images,
                    custom_roots: roots,
                });
            }
            WorkerRequest::LoadThumb {
                root_dir,
                rel_path,
                kind,
            } => {
                let result = ensure_variant(&self.data_dir, &root_dir, &kind, &rel_path)
                    .and_then(|path| decode_rgba(&path));
                match result {
                    Ok(decoded) => {
                        let accent = average_accent(&decoded.rgba);
                        let blur = blur_thumbnail(&decoded.rgba, decoded.width, decoded.height, 16);
                        let _ = tx.send(WorkerEvent::ThumbReady {
                            rel_path,
                            width: decoded.width,
                            height: decoded.height,
                            rgba: decoded.rgba,
                            accent,
                            blur_width: 16,
                            blur_height: 16,
                            blur_rgba: blur,
                        });
                    }
                    Err(error) => {
                        let _ = tx.send(WorkerEvent::ThumbFailed {
                            rel_path,
                            error: error.to_string(),
                        });
                    }
                }
            }
            WorkerRequest::LoadPreview { root_dir, rel_path } => {
                let result = ensure_variant(&self.data_dir, &root_dir, "preview", &rel_path)
                    .and_then(|path| decode_rgba(&path));
                match result {
                    Ok(decoded) => {
                        let _ = tx.send(WorkerEvent::PreviewReady {
                            rel_path,
                            width: decoded.width,
                            height: decoded.height,
                            rgba: decoded.rgba,
                        });
                    }
                    Err(error) => {
                        let _ = tx.send(WorkerEvent::PreviewFailed {
                            rel_path,
                            error: error.to_string(),
                        });
                    }
                }
            }
            WorkerRequest::ExtractMetadata {
                root_dir,
                rel_path,
                name,
                mod_time,
                size,
            } => {
                self.warmup_skipped.insert(rel_path.clone());
                match scan_one_metadata(&root_dir, &rel_path, &name, &mod_time, size) {
                    Ok((entry, metadata)) => {
                        self.pending_cache.insert(rel_path, entry.clone());
                        self.cache_dirty = true;
                        let _ = tx.send(WorkerEvent::MetadataReady {
                            entry: Box::new(entry),
                            metadata: Box::new(metadata),
                        });
                    }
                    Err(error) => {
                        let _ = tx.send(WorkerEvent::Error(error));
                    }
                }
            }
            WorkerRequest::LoadPromptLibrary => {
                let rows = load_prompt_display_rows(&self.data_dir);
                let _ = tx.send(WorkerEvent::PromptLibraryReady { rows });
            }
            WorkerRequest::WarmVariants {
                root_dir,
                items,
                preview_limit,
            } => {
                self.variant_root = root_dir;
                self.variant_warmup.clear();
                for (index, rel_path) in items.into_iter().enumerate() {
                    self.variant_warmup.push_back(VariantTask {
                        rel_path,
                        preview: index < preview_limit,
                    });
                }
                if self.diag {
                    eprintln!(
                        "[diag] variant warmup queued {} images (preview {})",
                        self.variant_warmup.len(),
                        preview_limit
                    );
                }
            }
            WorkerRequest::FsChanged => {
                self.sync_pending_fingerprint = None;
                self.sync_pending_since = Some(Instant::now());
            }
        }
    }

    fn process_one_variant(&mut self) -> bool {
        let Some(task) = self.variant_warmup.pop_front() else {
            return false;
        };
        if self.variant_root.as_os_str().is_empty() {
            return false;
        }
        let kind = if task.preview { "preview" } else { "thumb" };
        if let Err(error) = ensure_variant(&self.data_dir, &self.variant_root, kind, &task.rel_path)
        {
            if self.diag {
                eprintln!(
                    "[diag] variant warmup failed {} ({kind}): {error}",
                    task.rel_path
                );
            }
        }
        true
    }

    fn process_one_warmup(&mut self, tx: &Sender<WorkerEvent>) -> bool {
        let Some(task) = self.warmup.pop_front() else {
            return false;
        };
        if self.warmup_skipped.remove(&task.rel_path) {
            return true;
        }
        let root_dir = self.warmup_root.clone();
        match scan_one_metadata(
            &root_dir,
            &task.rel_path,
            &task.name,
            &task.mod_time,
            task.size,
        ) {
            Ok((entry, _metadata)) => {
                self.pending_cache
                    .insert(task.rel_path.clone(), entry.clone());
                self.cache_dirty = true;
                let _ = tx.send(WorkerEvent::MetadataWarmed {
                    entry: Box::new(entry),
                });
            }
            Err(error) => {
                if self.diag {
                    eprintln!("[diag] metadata warmup failed {}: {error}", task.rel_path);
                }
            }
        }
        self.warmup_done += 1;
        if self.warmup.is_empty() && self.diag {
            eprintln!(
                "[diag] metadata warmup finished ({}/{})",
                self.warmup_done, self.warmup_total
            );
        }
        true
    }
}

fn worker_loop(
    rx: Receiver<WorkerRequest>,
    request_tx: Sender<WorkerRequest>,
    tx: Sender<WorkerEvent>,
    data_dir: PathBuf,
) {
    let diag = std::env::var_os("COMFY_DIAG").is_some();
    let mut state = WorkerState {
        data_dir,
        diag,
        pending_cache: BTreeMap::new(),
        cache_dirty: false,
        last_flush: Instant::now(),
        warmup_root: PathBuf::new(),
        warmup: VecDeque::new(),
        warmup_skipped: HashSet::new(),
        warmup_done: 0,
        warmup_total: 0,
        variant_root: PathBuf::new(),
        variant_warmup: VecDeque::new(),
        sync_root: None,
        sync_output: None,
        sync_app_dir: None,
        sync_custom_roots: Vec::new(),
        sync_fingerprint: None,
        sync_pending_fingerprint: None,
        sync_pending_since: None,
        sync_watcher: None,
        sync_polling: false,
        request_tx,
    };
    let explicit_interval = Duration::from_millis(600);
    let warmup_interval = Duration::from_millis(2500);

    loop {
        if !state.warmup.is_empty() || !state.variant_warmup.is_empty() {
            match rx.try_recv() {
                Ok(request) => {
                    state.handle_request(request, &tx);
                    state.flush_if_due(if state.warmup.is_empty() {
                        explicit_interval
                    } else {
                        warmup_interval
                    });
                    continue;
                }
                Err(TryRecvError::Empty) => {
                    if !state.variant_warmup.is_empty() {
                        state.process_one_variant();
                    } else {
                        state.process_one_warmup(&tx);
                    }
                    state.flush_if_due(if state.warmup.is_empty() {
                        explicit_interval
                    } else {
                        warmup_interval
                    });
                    continue;
                }
                Err(TryRecvError::Disconnected) => break,
            }
        }

        let request = if let Some(since) = state.sync_pending_since {
            let wait = Duration::from_millis(400).saturating_sub(since.elapsed());
            match rx.recv_timeout(wait) {
                Ok(request) => request,
                Err(RecvTimeoutError::Timeout) => {
                    state.flush_if_due(explicit_interval);
                    state.sync_after_quiet(&tx);
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else if state.sync_polling {
            match rx.recv_timeout(Duration::from_millis(800)) {
                Ok(request) => request,
                Err(RecvTimeoutError::Timeout) => {
                    state.flush_if_due(explicit_interval);
                    state.poll_output_sync(&tx, Instant::now());
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else if state.cache_dirty {
            match rx.recv_timeout(explicit_interval) {
                Ok(request) => request,
                Err(RecvTimeoutError::Timeout) => {
                    state.flush_if_due(explicit_interval);
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(request) => request,
                Err(_) => break,
            }
        };
        state.handle_request(request, &tx);
        state.flush_if_due(explicit_interval);
    }
    if state.cache_dirty {
        let _ = flush_pending_cache(&state.data_dir, &mut state.pending_cache);
    }
}

fn average_accent(rgba: &[u8]) -> [u8; 3] {
    let pixels = rgba.len() / 4;
    if pixels == 0 {
        return [128, 128, 128];
    }
    let step = (pixels / 4096).max(1);
    let mut sum = [0u64; 3];
    let mut count = 0u64;
    let mut index = 0usize;
    while index < pixels {
        let offset = index * 4;
        if rgba[offset + 3] > 0 {
            sum[0] += rgba[offset] as u64;
            sum[1] += rgba[offset + 1] as u64;
            sum[2] += rgba[offset + 2] as u64;
            count += 1;
        }
        index += step;
    }
    if count == 0 {
        return [128, 128, 128];
    }
    [
        (sum[0] / count) as u8,
        (sum[1] / count) as u8,
        (sum[2] / count) as u8,
    ]
}

fn blur_thumbnail(rgba: &[u8], width: u32, height: u32, size: u32) -> Vec<u8> {
    let size = size.max(1);
    let mut out = vec![0u8; (size * size * 4) as usize];
    if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
        return out;
    }
    for by in 0..size {
        for bx in 0..size {
            let x0 = bx * width / size;
            let x1 = (((bx + 1) * width / size).max(x0 + 1)).min(width);
            let y0 = by * height / size;
            let y1 = (((by + 1) * height / size).max(y0 + 1)).min(height);
            let mut sum = [0u64; 4];
            let mut count = 0u64;
            for y in y0..y1 {
                for x in x0..x1 {
                    let idx = ((y * width + x) * 4) as usize;
                    for channel in 0..4 {
                        sum[channel] += rgba[idx + channel] as u64;
                    }
                    count += 1;
                }
            }
            let idx = ((by * size + bx) * 4) as usize;
            for channel in 0..4 {
                out[idx + channel] = (sum[channel] / count.max(1)) as u8;
            }
        }
    }
    let mut blurred = out.clone();
    for by in 0..size {
        for bx in 0..size {
            let mut sum = [0u32; 4];
            let mut count = 0u32;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let x = (bx as i32 + dx).clamp(0, size as i32 - 1) as u32;
                    let y = (by as i32 + dy).clamp(0, size as i32 - 1) as u32;
                    let idx = ((y * size + x) * 4) as usize;
                    for channel in 0..4 {
                        sum[channel] += out[idx + channel] as u32;
                    }
                    count += 1;
                }
            }
            let idx = ((by * size + bx) * 4) as usize;
            for channel in 0..4 {
                blurred[idx + channel] = (sum[channel] / count.max(1)) as u8;
            }
        }
    }
    blurred
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn detects_new_output_image_and_notifies() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base =
            std::env::temp_dir().join(format!("comfy-sync-test-{}-{stamp}", std::process::id()));
        let data_dir = base.join("data");
        let root_dir = base.join("ComfyUI");
        let output_dir = root_dir.join("output");
        let day_dir = output_dir.join("2027-01-01");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(&day_dir).unwrap();

        let handle = spawn(data_dir);
        handle
            .tx
            .send(WorkerRequest::Scan {
                root_dir: root_dir.clone(),
                output_dir: output_dir.clone(),
                app_dir: None,
            })
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut scanned = false;
        while Instant::now() < deadline {
            match handle.rx.recv_timeout(Duration::from_millis(200)) {
                Ok(WorkerEvent::Scanned { .. }) => {
                    scanned = true;
                    break;
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
        }
        assert!(scanned, "initial scan should complete");

        fs::write(day_dir.join("new.png"), b"not-a-real-png").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut changed = false;
        while Instant::now() < deadline {
            match handle.rx.recv_timeout(Duration::from_millis(200)) {
                Ok(WorkerEvent::OutputChanged) => {
                    changed = true;
                    break;
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
        }
        drop(handle.tx);
        assert!(changed, "worker should emit OutputChanged after new image");
        std::thread::sleep(Duration::from_millis(500));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn ignores_changes_inside_app_data_dir() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "comfy-sync-ignore-test-{}-{stamp}",
            std::process::id()
        ));
        let root_dir = base.join("ComfyUI");
        let output_dir = root_dir.join("output");
        let data_dir = output_dir.join("appdata");
        fs::create_dir_all(&data_dir).unwrap();

        let handle = spawn(data_dir.clone());
        handle
            .tx
            .send(WorkerRequest::Scan {
                root_dir: root_dir.clone(),
                output_dir: output_dir.clone(),
                app_dir: Some(data_dir.clone()),
            })
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut scanned = false;
        while Instant::now() < deadline {
            match handle.rx.recv_timeout(Duration::from_millis(200)) {
                Ok(WorkerEvent::Scanned { .. }) => {
                    scanned = true;
                    break;
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
        }
        assert!(scanned, "initial scan should complete");

        fs::write(data_dir.join("cache.json"), b"{}").unwrap();
        let deadline = Instant::now() + Duration::from_millis(1200);
        let mut changed = false;
        while Instant::now() < deadline {
            match handle.rx.recv_timeout(Duration::from_millis(100)) {
                Ok(WorkerEvent::OutputChanged) => {
                    changed = true;
                    break;
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
        }
        drop(handle.tx);
        std::thread::sleep(Duration::from_millis(500));
        let _ = fs::remove_dir_all(&base);
        assert!(!changed, "app data writes should not trigger output sync");
    }
}
