use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::store::{read_json, write_json_atomic};
use crate::types::ImageMetaCache;

pub fn image_meta_cache_file(data_dir: &Path) -> PathBuf {
    data_dir.join("image-meta-cache.json")
}

pub fn load_image_meta_cache(data_dir: &Path) -> ImageMetaCache {
    read_json::<ImageMetaCache>(&image_meta_cache_file(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub fn save_image_meta_cache(data_dir: &Path, cache: &ImageMetaCache) -> Result<()> {
    write_json_atomic(&image_meta_cache_file(data_dir), cache)
}
