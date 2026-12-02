//! Prepare media outside the session lock. Publish only after checking the original again.
use super::{
    cinema::{Cinema, Title, cover_paths},
    library::Library,
    media_assets::{OptimizationCache, compact_cover},
    media_quality::{self, Decision, Mode, Policies},
    transaction::{self, Result, WriteFile, checked_path},
};
use crate::domain::{
    ids::CardId,
    model::{CardManifest, MediaKind},
};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Item {
    Note(CardId),
    Title(Uuid),
}

#[derive(Debug)]
pub struct Plan {
    pub items: Vec<Item>,
    pub(crate) cache: OptimizationCache,
}

#[derive(Debug)]
pub enum Prepared {
    Unchanged,
    Note {
        manifest: String,
        fingerprint: String,
        files: Vec<NoteFile>,
        previews: Vec<String>,
    },
    Title {
        id: Uuid,
        source: PathBuf,
        hash: String,
        cover: Option<Vec<u8>>,
    },
}

#[derive(Debug)]
pub struct NoteFile {
    path: String,
    hash: String,
    replacement: Option<Vec<u8>>,
    converted: Option<crate::domain::model::Media>,
    decision: Option<Mode>,
    media_id: crate::domain::ids::MediaId,
}

fn compressible_photo(m: &crate::domain::model::Media) -> bool {
    m.kind == MediaKind::Photo
        && [".jpg", ".jpeg", ".png"]
            .iter()
            .any(|s| m.path.ends_with(s))
}

fn legacy_cover(root: &Path, cinema: &Cinema, title: &Title) -> Option<PathBuf> {
    if !title.cover {
        return None;
    }
    cover_paths(
        root,
        title.id,
        cinema.catalog.trash.contains(&title.id),
        title.cover_digest.as_deref(),
    )
    .find(|path| path.is_file())
    .filter(|path| path.extension().is_some_and(|ext| ext != "webp"))
}

pub fn plan(root: &Path, notes: Vec<CardId>, cinema: &Cinema, cancel: &AtomicBool) -> Result<Plan> {
    plan_with_progress(root, notes, cinema, cancel, |_| {})
}

pub(crate) fn plan_with_progress(
    root: &Path,
    notes: Vec<CardId>,
    cinema: &Cinema,
    cancel: &AtomicBool,
    mut report_progress: impl FnMut(f64),
) -> Result<Plan> {
    let cache = OptimizationCache::load(root)?;
    let policies = Policies::load(root)?;
    let mut items = Vec::new();
    let titles = if cinema.needs_link_upgrade() {
        &[][..]
    } else {
        cinema.catalog.ids.as_slice()
    };
    let note_count = notes.len();
    let total = (note_count + titles.len()) as f64;
    for (index, id) in notes.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(Plan { items, cache });
        }
        report_progress(index as f64 / total);
        let manifest = checked_path(root, &format!("{id}/card.json"))?;
        let Ok(bytes) = fs::read(manifest) else {
            continue;
        };
        let Ok(note) = serde_json::from_slice::<CardManifest>(&bytes) else {
            continue;
        };
        if note.id != id || note.validate().is_err() {
            continue;
        }
        for media in &note.media {
            let relative = format!("{id}/{}", media.path);
            let original = checked_path(root, &relative)?;
            if !original.is_file() {
                continue;
            }
            let preview = checked_path(root, &format!("{id}/previews/{}.png", media.id))?;
            let stamp = policies.decision(id, media.id);
            let approved = if let Some(stamp) = stamp.filter(|stamp| stamp.mode == Mode::Compact) {
                transaction::hash_file(&original)? == stamp.hash
            } else {
                false
            };
            if preview.is_file()
                || approved
                || (compressible_photo(media)
                    && fs::metadata(&original)?.len() <= super::png_compaction::MAX_FILE_BYTES
                    && !cache.file_checked(&relative, &original)?)
            {
                items.push(Item::Note(id));
                break;
            }
        }
    }
    for (index, &id) in titles.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(Plan { items, cache });
        }
        report_progress((note_count + index) as f64 / total);
        if let Some(path) = cinema
            .titles
            .get(&id)
            .and_then(|title| legacy_cover(root, cinema, title))
            && !cache.file_checked(&path.strip_prefix(root)?.to_string_lossy(), &path)?
        {
            items.push(Item::Title(id));
        }
    }
    report_progress(1.0);
    Ok(Plan { items, cache })
}

pub(crate) fn prepare(
    root: &Path,
    item: Item,
    cinema: Option<&Cinema>,
    cache: &OptimizationCache,
    cancel: &AtomicBool,
) -> Result<Prepared> {
    match item {
        Item::Note(id) => {
            let manifest = format!("{id}/card.json");
            let path = checked_path(root, &manifest)?;
            if !path.is_file() {
                return Ok(Prepared::Unchanged);
            }
            let bytes = fs::read(path)?;
            let note: CardManifest = serde_json::from_slice(&bytes)?;
            note.validate()?;
            if note.id != id {
                return Err("Манифест заметки изменился.".into());
            }
            let mut files = Vec::new();
            let mut previews = Vec::new();
            let policies = Policies::load(root)?;
            for media in &note.media {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(Prepared::Unchanged);
                }
                let path = format!("{id}/{}", media.path);
                let original = checked_path(root, &path)?;
                if !original.is_file() {
                    continue;
                }
                let preview = format!("{id}/previews/{}.png", media.id);
                if checked_path(root, &preview)?.is_file() {
                    previews.push(preview);
                }
                let possible_compact = policies
                    .decision(id, media.id)
                    .is_some_and(|decision| decision.mode == Mode::Compact);
                if (!compressible_photo(media) && !possible_compact)
                    || fs::metadata(&original)?.len() > super::png_compaction::MAX_FILE_BYTES
                {
                    continue;
                }
                let original = fs::read(original)?;
                let hash = transaction::hash(&original);
                let mode = policies.get(id, media.id, &hash);
                if mode == Some(Mode::Compact) {
                    let encoded = media_quality::compact(&original, false)?;
                    let converted = encoded.as_ref().map(|result| {
                        let mut updated = media.clone();
                        updated.path = format!("media/{}.webp", media.id);
                        (updated.width, updated.height) = (result.width, result.height);
                        updated
                    });
                    if converted.is_some() {
                        previews.push(format!("{id}/previews/{}.webp", media.id));
                    }
                    files.push(NoteFile {
                        path,
                        hash,
                        replacement: encoded.map(|result| result.bytes),
                        converted,
                        decision: Some(Mode::Finished),
                        media_id: media.id,
                    });
                    continue;
                }
                if compressible_photo(media) && !cache.checked(&path, &hash) {
                    let png = media.path.ends_with(".png");
                    let webp = if png {
                        super::png_compaction::lossless_webp(&original)?
                    } else {
                        None
                    };
                    let converted = webp.as_ref().map(|_| {
                        let mut updated = media.clone();
                        updated.path = format!("media/{}.webp", media.id);
                        updated
                    });
                    let replacement = match webp {
                        Some(bytes) => Some(bytes),
                        None if png => super::png_compaction::optimize(&original, 2)?,
                        None => super::jpeg_compaction::optimize(&original)?,
                    };
                    files.push(NoteFile {
                        path,
                        hash,
                        replacement,
                        converted,
                        decision: mode,
                        media_id: media.id,
                    });
                }
            }
            if files.is_empty() && previews.is_empty() {
                return Ok(Prepared::Unchanged);
            }
            Ok(Prepared::Note {
                manifest,
                fingerprint: transaction::hash(&bytes),
                files,
                previews,
            })
        }
        Item::Title(id) => {
            let cinema = cinema.ok_or("Каталог Кинотеки недоступен.")?;
            let Some(title) = cinema.titles.get(&id) else {
                return Ok(Prepared::Unchanged);
            };
            let Some(source) = legacy_cover(root, cinema, title) else {
                return Ok(Prepared::Unchanged);
            };
            let hash = transaction::hash_file(&source)?;
            if title
                .cover_digest
                .as_ref()
                .is_some_and(|digest| digest != &hash)
            {
                return Err("Обложка изменена извне.".into());
            }
            let key = source.strip_prefix(root)?.to_string_lossy();
            if cancel.load(Ordering::Relaxed) || cache.checked(&key, &hash) {
                return Ok(Prepared::Unchanged);
            }
            let bytes = compact_cover(&source)?;
            let cover = ((bytes.len() as u64) < fs::metadata(&source)?.len()).then_some(bytes);
            Ok(Prepared::Title {
                id,
                source,
                hash,
                cover,
            })
        }
    }
}

impl Library {
    pub(crate) fn apply_queued_optimization(&self, prepared: &Prepared) -> Result<Option<Cinema>> {
        transaction::recover(self.root(), |_| {})?;
        self.ensure_readable()?;
        let root = self.root();
        let mut cache = OptimizationCache::load(root)?;
        match prepared {
            Prepared::Unchanged => {}
            Prepared::Note {
                manifest,
                fingerprint,
                files,
                previews,
            } => {
                let manifest_bytes = fs::read(checked_path(root, manifest)?)?;
                if transaction::hash(&manifest_bytes) != *fingerprint {
                    return Ok(None);
                }
                let mut writes = Vec::new();
                let mut expected = HashMap::new();
                let mut changed: CardManifest = serde_json::from_slice(&manifest_bytes)?;
                let mut removed = Vec::new();
                let mut source_hashes = HashMap::new();
                let mut edits = media_quality::Edits::new();
                let mut manifest_changed = false;
                for file in files {
                    if let Some(mode) = file.decision {
                        let hash = file
                            .replacement
                            .as_deref()
                            .map(transaction::hash)
                            .unwrap_or_else(|| file.hash.clone());
                        edits.insert(file.media_id, Decision { hash, mode });
                    }
                    if let Some(bytes) = &file.replacement {
                        let mut destination = file.path.clone();
                        let mut fingerprint = Some(file.hash.clone());
                        if let Some(updated) = &file.converted {
                            let media = changed
                                .media
                                .iter_mut()
                                .find(|m| m.id == updated.id)
                                .ok_or("Вложение изменено")?;
                            if media.path != updated.path {
                                removed.push(media.clone());
                                source_hashes.insert(media.path.clone(), file.hash.clone());
                                destination = format!("{}/{}", changed.id, updated.path);
                                fingerprint = None;
                            }
                            manifest_changed |= *media != *updated;
                            *media = updated.clone();
                        }
                        cache.record(&destination, transaction::hash(bytes));
                        expected.insert(destination.clone(), fingerprint);
                        writes.push(WriteFile {
                            path: destination,
                            bytes: bytes.clone(),
                        });
                    } else {
                        cache.record(&file.path, file.hash.clone());
                    }
                }
                if manifest_changed {
                    changed.validate()?;
                    expected.insert(manifest.clone(), Some(fingerprint.clone()));
                    writes.push(WriteFile {
                        path: manifest.clone(),
                        bytes: serde_json::to_vec_pretty(&changed)?,
                    });
                }
                if !edits.is_empty() {
                    Policies::load(root)?.stage(changed.id, edits, &mut writes, &mut expected)?;
                }
                if !removed.is_empty()
                    && let Some((cleanup, previous)) =
                        super::media_cleanup::prepare(root, changed.id, &removed, &source_hashes)?
                {
                    expected.insert(cleanup.path.clone(), previous);
                    writes.push(cleanup);
                }
                if !writes.is_empty() {
                    transaction::commit_checked(root, writes, &expected, |_| {})?;
                }
                if !removed.is_empty() {
                    super::media_cleanup::run(root, changed.id)?;
                }
                for file in previews {
                    match fs::remove_file(checked_path(root, file)?) {
                        Ok(()) => {}
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                        Err(error) => return Err(error.into()),
                    }
                }
            }
            Prepared::Title {
                id,
                source,
                hash,
                cover,
            } => {
                let current = self.cinema()?;
                let Some(title) = current.titles.get(id) else {
                    return Ok(None);
                };
                if legacy_cover(root, &current, title).as_ref() != Some(source)
                    || transaction::hash_file(source)? != *hash
                {
                    return Ok(None);
                }
                if let Some(bytes) = cover {
                    let updated =
                        self.save_cinema(&current, current.clone(), Some((*id, bytes.clone())))?;
                    if title.cover_digest.is_none()
                        && transaction::hash_file(source).ok().as_ref() == Some(hash)
                    {
                        // The new cover is already committed. Leaving the legacy file is recoverable.
                        let _ = fs::remove_file(source);
                    }
                    return Ok(Some(updated));
                }
                cache.record(&source.strip_prefix(root)?.to_string_lossy(), hash.clone());
            }
        }
        cache.save(root)?;
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        ids::MediaId,
        model::{DraftCard, Media},
    };

    #[test]
    fn lossless_conversion_preserves_attachment_identity_cover_and_cached_preview() {
        use image::{
            ImageEncoder,
            codecs::png::{CompressionType, FilterType, PngEncoder},
        };
        let temporary = tempfile::tempdir().unwrap();
        let mut library = Library::create_for_ui(temporary.path()).unwrap();
        let mut draft = DraftCard::new("2026-11-25T08:00:00+03:00".parse().unwrap());
        let id = MediaId::new();
        let media = Media {
            id,
            path: format!("media/{id}.png"),
            original_name: "original.png".into(),
            kind: MediaKind::Photo,
            width: 256,
            height: 256,
            duration_ms: None,
        };
        draft.note = "Fixture".into();
        draft.cover = Some(id);
        draft.media.push(media.clone());
        let pixels = image::RgbaImage::from_pixel(256, 256, image::Rgba([10, 20, 30, 200]));
        let mut bytes = Vec::new();
        PngEncoder::new_with_quality(
            &mut bytes,
            CompressionType::Uncompressed,
            FilterType::NoFilter,
        )
        .write_image(&pixels, 256, 256, image::ExtendedColorType::Rgba8)
        .unwrap();
        library
            .save_new(&draft, &[], &HashMap::from([(id, bytes)]))
            .unwrap();
        let root = library.root();
        let original = checked_path(root, &format!("{}/{}", draft.id, media.path)).unwrap();
        let preview = super::super::media_assets::cache_poster(
            root,
            draft.id,
            id,
            &original,
            b"fixture poster",
        )
        .unwrap();

        library.optimize_media_storage().unwrap();

        let card = library.read_card(draft.id).unwrap();
        let manifest = &card.card().manifest;
        assert_eq!(manifest.cover, Some(id));
        assert_eq!(
            manifest.media,
            [Media {
                path: format!("media/{id}.webp"),
                ..media
            }]
        );
        let destination =
            checked_path(root, &format!("{}/{}", draft.id, manifest.media[0].path)).unwrap();
        assert_eq!(image::open(destination).unwrap().into_rgba8(), pixels);
        assert!(!original.exists());
        assert_eq!(fs::read(preview).unwrap(), b"fixture poster");
        assert!(
            plan(
                root,
                vec![draft.id],
                &library.cinema().unwrap(),
                &AtomicBool::new(false)
            )
            .unwrap()
            .items
            .is_empty()
        );
    }

    #[test]
    fn cache_skips_checked_assets_and_changed_media_return_to_the_queue() {
        let temporary = tempfile::tempdir().unwrap();
        let mut library = Library::create_for_ui(temporary.path()).unwrap();
        let mut draft = DraftCard::new("2026-11-25T08:00:00+03:00".parse().unwrap());
        let id = MediaId::new();
        let path = format!("media/{id}.png");
        draft.note = "Fixture".into();
        draft.media.push(Media {
            id,
            path: path.clone(),
            original_name: "test.png".into(),
            kind: MediaKind::Photo,
            width: 10,
            height: 10,
            duration_ms: None,
        });
        let png = |color| {
            let mut output = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(10, 10, image::Rgb(color)))
                .write_to(&mut output, image::ImageFormat::Png)
                .unwrap();
            output.into_inner()
        };
        library
            .save_new(&draft, &[], &HashMap::from([(id, png([10, 20, 30]))]))
            .unwrap();
        let root = library.root();
        let cinema = library.cinema().unwrap();
        let cancelled = AtomicBool::new(false);
        let first = plan(root, vec![draft.id], &cinema, &cancelled).unwrap();
        let item = Item::Note(draft.id);
        assert_eq!(first.items, [item]);
        let prepared = prepare(root, item, None, &first.cache, &cancelled).unwrap();
        assert!(matches!(prepared, Prepared::Note { .. }));
        library.apply_queued_optimization(&prepared).unwrap();
        assert!(
            plan(root, vec![draft.id], &cinema, &cancelled)
                .unwrap()
                .items
                .is_empty()
        );

        let file = checked_path(root, &format!("{}/{path}", draft.id)).unwrap();
        let changed = png([30, 20, 10]);
        fs::write(&file, &changed).unwrap();
        assert_eq!(
            plan(root, vec![draft.id], &cinema, &cancelled)
                .unwrap()
                .items,
            [item]
        );
        cancelled.store(true, Ordering::Relaxed);
        assert!(
            plan(root, vec![draft.id], &cinema, &cancelled)
                .unwrap()
                .items
                .is_empty()
        );
        assert!(matches!(
            prepare(root, item, None, &first.cache, &cancelled).unwrap(),
            Prepared::Unchanged
        ));
        assert_eq!(fs::read(&file).unwrap(), changed);
    }
}
