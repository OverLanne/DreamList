//! Derived previews can be rebuilt; stored cover images are display assets.
use super::transaction::{Result, physical_path};
use crate::domain::{
    ids::{CardId, MediaId},
    model::CardManifest,
};
use image::{DynamicImage, ImageDecoder, ImageReader};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

pub(crate) fn encode_webp(
    image: &DynamicImage,
    quality: f32,
) -> std::result::Result<Vec<u8>, String> {
    let converted;
    let pixels = if let Some(pixels) = image.as_rgba8() {
        pixels
    } else {
        converted = image.to_rgba8();
        &converted
    };
    webp::Encoder::from_rgba(pixels.as_raw(), pixels.width(), pixels.height())
        .encode_simple(false, quality)
        .map(|data| data.to_vec())
        .map_err(|error| format!("Не удалось закодировать WebP: {error:?}"))
}

pub(crate) fn compact_cover(path: &Path) -> std::result::Result<Vec<u8>, String> {
    let mut reader = ImageReader::open(path)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(512 * 1024 * 1024);
    limits.max_image_width = Some(24_000);
    limits.max_image_height = Some(24_000);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    image.apply_orientation(orientation);
    if image.width().max(image.height()) > 4000 {
        image = image.thumbnail(3200, 3200);
    }
    if image.width().max(image.height()) > 1200 {
        image = image.resize(1200, 1200, image::imageops::FilterType::Lanczos3);
    }
    const TARGET_BYTES: usize = 128 * 1024;
    let mut smallest = encode_webp(&image, 87.)?;
    for (max_edge, quality) in [(1200, 80.), (1000, 82.), (850, 80.), (720, 78.), (540, 74.)] {
        if smallest.len() <= TARGET_BYTES {
            break;
        }
        if image.width().max(image.height()) > max_edge {
            image = image.resize(max_edge, max_edge, image::imageops::FilterType::Lanczos3);
        }
        let bytes = encode_webp(&image, quality)?;
        if bytes.len() < smallest.len() {
            smallest = bytes;
        }
    }
    Ok(smallest)
}

pub(super) fn is_directory(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(metadata.is_dir()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// Only omit derived files for a known attachment with a present original.
pub(super) fn previews(root: &Path) -> Result<HashSet<PathBuf>> {
    let mut result = HashSet::new();
    for parent in ["", "notes", ".dreamlist/trash", ".dreamlist/trash/notes"] {
        let dir = if parent.is_empty() {
            root.to_path_buf()
        } else {
            physical_path(root, parent)?
        };
        if !is_directory(&dir)? {
            continue;
        }
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let name = entry.file_name();
            let Some(card) = name
                .to_str()
                .and_then(|name| name.parse::<CardId>().ok())
                .filter(|card| name == card.to_string().as_str())
            else {
                continue;
            };
            let relative = if parent.is_empty() {
                card.to_string()
            } else {
                format!("{parent}/{card}")
            };
            let manifest_path = physical_path(root, &format!("{relative}/card.json"))?;
            let Ok(bytes) = fs::read(manifest_path) else {
                continue;
            };
            let Ok(manifest) = serde_json::from_slice::<CardManifest>(&bytes) else {
                continue;
            };
            if manifest.id != card || manifest.validate().is_err() {
                continue;
            }
            let preview_dir = physical_path(root, &format!("{relative}/previews"))?;
            if !is_directory(&preview_dir)? {
                continue;
            }
            for media in manifest.media {
                if !physical_path(root, &format!("{relative}/{}", media.path))?.is_file() {
                    continue;
                }
                for extension in ["webp", "png"] {
                    let path = preview_dir.join(format!("{}.{extension}", media.id));
                    if fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
                        result.insert(path);
                    }
                }
            }
        }
    }
    Ok(result)
}

/// Cache failures should leave the encoded in-memory poster usable.
pub(crate) fn cache_poster(
    root: &Path,
    card: CardId,
    id: MediaId,
    original: &Path,
    bytes: &[u8],
) -> Result<PathBuf> {
    use super::transaction::checked_path;
    use std::io::Write;
    let path = checked_path(root, &format!("{card}/previews/{id}.webp"))?;
    let parent = path.parent().unwrap();
    if !original.is_file() || !parent.parent().unwrap().is_dir() {
        return Err("Исходное вложение перемещено.".into());
    }
    if let Err(error) = fs::create_dir(parent)
        && error.kind() != std::io::ErrorKind::AlreadyExists
    {
        return Err(error.into());
    }
    let temp = parent.join(format!(".preview-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut file = fs::File::options()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(bytes)?;
        if !original.is_file() {
            return Err("Исходное вложение перемещено.".into());
        }
        match super::trash::rename_exclusive(&temp, &path) {
            Ok(()) => Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(path),
            Err(error) => Err(error.into()),
        }
    })();
    if temp.exists() {
        let _ = fs::remove_file(temp);
    }
    result
}

// Bump the filename when the optimization policy changes.
const OPTIMIZATION_CACHE: &str = ".dreamlist/media-optimization-v2.json";

#[derive(Debug, Default)]
pub(crate) struct OptimizationCache {
    hashes: std::collections::BTreeMap<String, String>,
    changed: bool,
}

impl OptimizationCache {
    pub(super) fn load(root: &Path) -> Result<Self> {
        let path = physical_path(root, OPTIMIZATION_CACHE)?;
        let hashes = match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Default::default(),
            Err(error) => return Err(error.into()),
        };
        Ok(Self {
            hashes,
            changed: false,
        })
    }

    pub(super) fn checked(&self, path: &str, hash: &str) -> bool {
        self.hashes.get(path).is_some_and(|value| value == hash)
    }

    pub(super) fn file_checked(&self, key: &str, path: &Path) -> Result<bool> {
        match self.hashes.get(key) {
            Some(hash) => Ok(super::transaction::hash_file(path)? == *hash),
            None => Ok(false),
        }
    }

    pub(super) fn record(&mut self, path: &str, hash: String) {
        self.hashes.insert(path.to_owned(), hash);
        self.changed = true;
    }

    pub(super) fn save(&self, root: &Path) -> Result<()> {
        if self.changed {
            super::transaction::commit(
                root,
                vec![super::transaction::WriteFile {
                    path: OPTIMIZATION_CACHE.into(),
                    bytes: serde_json::to_vec(&self.hashes)?,
                }],
                |_| {},
            )?;
        }
        Ok(())
    }
}

impl super::library::Library {
    pub fn optimize_media_storage(&self) -> Result<()> {
        self.prepare_archive_management()?;
        self.ensure_readable()?;
        use super::queued_optimization;
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let mut cinema = self.cinema()?;
        let plan =
            queued_optimization::plan(self.root(), self.indexed_card_ids()?, &cinema, &cancel)?;
        let mut warnings = Vec::new();
        for item in plan.items {
            let result = queued_optimization::prepare(
                self.root(),
                item,
                Some(&cinema),
                &plan.cache,
                &cancel,
            )
            .and_then(|prepared| self.apply_queued_optimization(&prepared));
            match result {
                Ok(Some(updated)) => cinema = updated,
                Ok(None) => {}
                Err(error) => warnings.push(format!("{item:?}: {error}")),
            }
        }
        self.remove_previews(|p| p.extension().is_some_and(|ext| ext == "png"))?;
        if warnings.is_empty() {
            Ok(())
        } else {
            Err(warnings.join("\n").into())
        }
    }

    /// Replace an oversized title cover only after the smaller asset is committed.
    pub fn compact_cinema_covers(&self) -> Result<()> {
        let mut cache = OptimizationCache::load(self.root())?;
        self.compact_cinema_covers_with_cache(&mut cache)?;
        cache.save(self.root())
    }

    fn compact_cinema_covers_with_cache(&self, cache: &mut OptimizationCache) -> Result<()> {
        use super::transaction::{self, hash_file};
        let mut current = self.cinema()?;
        if current.needs_link_upgrade() {
            return Err("Сначала подтвердите обновление связей в Кинотеке.".into());
        }
        let ids: Vec<_> = current.titles.keys().copied().collect();
        let mut failed = 0;
        for id in ids {
            let result = (|| -> Result<()> {
                let trash = current.catalog.trash.contains(&id);
                let title = &current.titles[&id];
                let Some(path) = title
                    .cover
                    .then(|| {
                        super::cinema::cover_paths(
                            self.root(),
                            id,
                            trash,
                            title.cover_digest.as_deref(),
                        )
                        .find(|path| path.is_file())
                    })
                    .flatten()
                else {
                    return Ok(());
                };
                if path.extension().is_some_and(|suffix| suffix == "webp") {
                    return Ok(());
                }
                let hash = hash_file(&path)?;
                if title
                    .cover_digest
                    .as_ref()
                    .is_some_and(|digest| digest != &hash)
                {
                    return Err("Обложка изменена извне.".into());
                }
                let key = path.strip_prefix(self.root())?.to_string_lossy();
                if cache.checked(&key, &hash) {
                    return Ok(());
                }
                let bytes = compact_cover(&path)?;
                if hash_file(&path)? != hash {
                    return Err("Обложка изменилась во время оптимизации.".into());
                }
                if bytes.len() as u64 >= fs::metadata(&path)?.len() {
                    cache.record(&key, hash);
                    return Ok(());
                }
                let is_legacy = title.cover_digest.is_none();
                current = self.save_cinema(&current, current.clone(), Some((id, bytes)))?;
                if is_legacy && hash_file(&path).ok().as_ref() == Some(&hash) {
                    fs::remove_file(&path)?;
                    fs::File::open(path.parent().unwrap())?.sync_all()?;
                }
                Ok(())
            })();
            if result.is_err() {
                // Do not continue using a potentially stale catalog after an I/O error.
                transaction::recover(self.root(), |_| {})?;
                current = self.cinema()?;
                failed += 1;
            }
        }
        if failed > 0 {
            return Err(format!(
                "Не удалось оптимизировать обложки: {failed}. Проверьте целостность файлов."
            )
            .into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optimization_cache_matches_only_the_checked_file_contents() {
        let root = tempfile::tempdir().unwrap();
        let library = super::super::library::Library::create_for_ui(root.path()).unwrap();
        let mut cache = OptimizationCache::load(library.root()).unwrap();
        assert!(!cache.checked("cover.png", "first"));
        cache.record("cover.png", "first".into());
        cache.save(library.root()).unwrap();
        let reopened = OptimizationCache::load(library.root()).unwrap();
        assert!(reopened.checked("cover.png", "first"));
        assert!(!reopened.checked("cover.png", "second"));
        assert!(!reopened.checked("other.png", "first"));
    }

    #[test]
    fn imported_cover_from_a_forty_megabyte_png_is_bounded() {
        use image::{
            ColorType, ImageEncoder,
            codecs::png::{CompressionType, FilterType, PngEncoder},
        };
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("cover.png");
        let (width, height) = (3_850, 3_600);
        let mut pixels = vec![0; 3 * width as usize * height as usize];
        let mut state = 0xac64e32b_u32;
        for byte in &mut pixels {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            *byte = state as u8;
        }
        PngEncoder::new_with_quality(
            fs::File::create(&source).unwrap(),
            CompressionType::Fast,
            FilterType::NoFilter,
        )
        .write_image(&pixels, width, height, ColorType::Rgb8.into())
        .unwrap();
        drop(pixels);
        assert!(fs::metadata(&source).unwrap().len() > 40_000_000);
        let bytes = compact_cover(&source).unwrap();
        assert!(bytes.len() <= 128 * 1024);
        let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::WebP).unwrap();
        assert!(image.width() <= 1200 && image.height() <= 1200);
        assert!(image.width().max(image.height()) >= 540);
    }
}
