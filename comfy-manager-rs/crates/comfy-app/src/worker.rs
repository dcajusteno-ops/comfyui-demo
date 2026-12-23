use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use comfy_core::cache::{load_image_meta_cache, save_image_meta_cache};
use comfy_core::gallery::{scan_gallery, GalleryImage};
use comfy_core::library::{load_custom_roots, load_prompt_display_rows, PromptDisplayRow};
use comfy_core::metadata::{
    build_image_metadata, build_search_text, parse_png_text_chunks, read_image_dimensions,
};
use comfy_core::paths::resolve_root_path;
use comfy_core::types::{CustomRoot, ImageMetaCacheEntry, ImageMetadata};
use comfy_media::variants::{decode_rgba, ensure_variant};

pub enum WorkerRequest {
    Scan {
        root_dir: PathBuf,
        output_dir: PathBuf,
        app_dir: Option<PathBuf>,
    },
    LoadThumb {
        root_dir: PathBuf,
        rel_path: String,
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
    PromptLibraryReady {
        rows: Vec<PromptDisplayRow>,
    },
    Error(String),
}

pub struct WorkerHandle {
    pub tx: Sender<WorkerRequest>,
    pub rx: Receiver<WorkerEvent>,
}

pub fn spawn(data_dir: PathBuf) -> WorkerHandle {
    let (request_tx, request_rx) = channel::<WorkerRequest>();
    let (event_tx, event_rx) = channel::<WorkerEvent>();
    let thread_name = "comfy-worker".to_owned();
    let _ = std::thread::Builder::new()
        .name(thread_name)
        .spawn(move || worker_loop(request_rx, event_tx, data_dir));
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

fn worker_loop(rx: Receiver<WorkerRequest>, tx: Sender<WorkerEvent>, data_dir: PathBuf) {
    let mut pending_cache: BTreeMap<String, ImageMetaCacheEntry> = BTreeMap::new();
    let mut cache_dirty = false;
    let mut last_flush = Instant::now();
    let flush_interval = Duration::from_millis(600);

    loop {
        let request = if cache_dirty {
            match rx.recv_timeout(flush_interval) {
                Ok(request) => Some(request),
                Err(RecvTimeoutError::Timeout) => {
                    if flush_pending_cache(&data_dir, &mut pending_cache) {
                        cache_dirty = false;
                        last_flush = Instant::now();
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(request) => Some(request),
                Err(_) => break,
            }
        };

        let Some(request) = request else {
            break;
        };
        match request {
            WorkerRequest::Scan {
                root_dir,
                output_dir,
                app_dir,
            } => {
                let roots = load_custom_roots(&data_dir);
                let cache = load_image_meta_cache(&data_dir);
                let images =
                    scan_gallery(&root_dir, &output_dir, app_dir.as_deref(), &roots, &cache);
                drop(cache);
                let _ = tx.send(WorkerEvent::Scanned {
                    images,
                    custom_roots: roots,
                });
            }
            WorkerRequest::LoadThumb { root_dir, rel_path } => {
                let result = ensure_variant(&data_dir, &root_dir, "thumb", &rel_path)
                    .and_then(|path| decode_rgba(&path));
                match result {
                    Ok(decoded) => {
                        let _ = tx.send(WorkerEvent::ThumbReady {
                            rel_path,
                            width: decoded.width,
                            height: decoded.height,
                            rgba: decoded.rgba,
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
                let result = ensure_variant(&data_dir, &root_dir, "preview", &rel_path)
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
                let format = file_format_from_rel(&rel_path);
                let abs_path = match resolve_root_path(&root_dir, &rel_path) {
                    Ok(path) => path,
                    Err(error) => {
                        let _ = tx.send(WorkerEvent::Error(format!("resolve {rel_path}: {error}")));
                        continue;
                    }
                };
                let (width, height) = read_image_dimensions(&abs_path);
                let chunks: BTreeMap<String, String> = if format == "png" {
                    parse_png_text_chunks(&abs_path).unwrap_or_default()
                } else {
                    BTreeMap::new()
                };
                let metadata = build_image_metadata(&rel_path, &format, width, height, &chunks);
                let mut entry = ImageMetaCacheEntry {
                    name,
                    rel_path: rel_path.clone(),
                    mod_time,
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
                };
                entry.search_text = build_search_text(&entry);
                pending_cache.insert(rel_path, entry.clone());
                cache_dirty = true;
                let _ = tx.send(WorkerEvent::MetadataReady {
                    entry: Box::new(entry),
                    metadata: Box::new(metadata),
                });
            }
            WorkerRequest::LoadPromptLibrary => {
                let rows = load_prompt_display_rows(&data_dir);
                let _ = tx.send(WorkerEvent::PromptLibraryReady { rows });
            }
        }

        if cache_dirty
            && last_flush.elapsed() >= flush_interval
            && flush_pending_cache(&data_dir, &mut pending_cache)
        {
            cache_dirty = false;
            last_flush = Instant::now();
        }
    }
    if cache_dirty {
        let _ = flush_pending_cache(&data_dir, &mut pending_cache);
    }
}
