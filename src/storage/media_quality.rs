//! Per-attachment quality decisions follow the exact source bytes.
use super::{
    card::MediaPayload,
    library::Library,
    transaction::{self, Result, WriteFile, checked_path},
};
use crate::domain::{
    ids::{CardId, MediaId},
    model::{CardManifest, Media, MediaKind, SavedCard},
};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, metadata::Orientation};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::{self, Cursor},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub(crate) const STORE: &str = ".dreamlist/media-quality-v1.json";
const MIN_BYTES: usize = 256_000;
const MAX_EDGE: u32 = 2560;
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PIXELS: u64 = 32 * 1024 * 1024;

pub(crate) fn supports_size(bytes: u64) -> bool {
    (MIN_BYTES as u64..=MAX_BYTES).contains(&bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Compact,
    Original,
    Finished,
    Ineligible,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    pub hash: String,
    pub mode: Mode,
}
pub(crate) type Edits = BTreeMap<MediaId, Decision>;

#[derive(Debug, Default)]
pub(crate) struct Policies {
    notes: BTreeMap<CardId, Edits>,
    fingerprint: Option<String>,
}
impl Policies {
    pub(crate) fn load(root: &Path) -> Result<Self> {
        match fs::read(checked_path(root, STORE)?) {
            Ok(bytes) => Ok(Self {
                notes: serde_json::from_slice(&bytes)?,
                fingerprint: Some(transaction::hash(&bytes)),
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }
    pub(crate) fn decision(&self, card: CardId, id: MediaId) -> Option<&Decision> {
        self.notes.get(&card)?.get(&id)
    }

    pub(crate) fn get(&self, card: CardId, id: MediaId, hash: &str) -> Option<Mode> {
        self.decision(card, id)
            .filter(|decision| decision.hash == hash)
            .map(|decision| decision.mode)
    }

    pub(crate) fn for_note(&self, card: CardId) -> Edits {
        self.notes.get(&card).cloned().unwrap_or_default()
    }
    pub(crate) fn stage(
        &mut self,
        card: CardId,
        edits: Edits,
        files: &mut Vec<WriteFile>,
        expected: &mut HashMap<String, Option<String>>,
    ) -> Result<()> {
        if edits.is_empty() {
            return Ok(());
        }
        self.notes.entry(card).or_default().extend(edits);
        self.enqueue(files, expected)
    }
    fn enqueue(
        &self,
        files: &mut Vec<WriteFile>,
        expected: &mut HashMap<String, Option<String>>,
    ) -> Result<()> {
        expected.insert(STORE.into(), self.fingerprint.clone());
        files.push(WriteFile {
            path: STORE.into(),
            bytes: serde_json::to_vec(&self.notes)?,
        });
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub card: Option<CardId>,
    pub media: Media,
    pub hash: String,
    pub before: u64,
    pub after: u64,
    pub dimensions: (u32, u32),
    pub preview: Option<iced::widget::image::Handle>,
    external: Option<PathBuf>,
}

pub(crate) struct Encoded {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub source_size: (u32, u32),
    pub preview: Option<Vec<u8>>,
}

fn chunks(bytes: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    let mut rest = bytes.get(12..).unwrap_or_default();
    std::iter::from_fn(move || {
        let tag = rest.get(..4)?;
        let size = u32::from_le_bytes(rest.get(4..8)?.try_into().ok()?) as usize;
        let data = rest.get(8..8 + size)?;
        rest = rest.get(8 + size + size % 2..)?;
        Some((tag, data))
    })
}

pub(crate) fn compact(bytes: &[u8], preview: bool) -> Result<Option<Encoded>> {
    Ok(match encode_profile(bytes, preview, MAX_EDGE, 88., true)? {
        Encoding::Smaller(encoded) => Some(encoded),
        Encoding::NotSmaller(_) | Encoding::Skipped => None,
    })
}

pub(crate) enum Encoding {
    Smaller(Encoded),
    // Report the candidate size, but never publish or retain its bytes.
    NotSmaller(u64),
    Skipped,
}

pub(super) fn encode_profile(
    bytes: &[u8],
    preview: bool,
    edge: u32,
    quality: f32,
    standard: bool,
) -> Result<Encoding> {
    if bytes.len() > MAX_BYTES as usize || (standard && bytes.len() < MIN_BYTES) {
        return Ok(Encoding::Skipped);
    }
    let format = image::guess_format(bytes)?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::WebP | ImageFormat::Jpeg
    ) {
        return Ok(Encoding::Skipped);
    }
    if format == ImageFormat::Jpeg && !super::jpeg_compaction::is_single_image(bytes) {
        return Ok(Encoding::Skipped);
    }
    if format == ImageFormat::WebP && chunks(bytes).any(|(tag, _)| tag == b"ANIM") {
        return Ok(Encoding::Skipped);
    }
    if format == ImageFormat::Png
        && image::codecs::png::PngDecoder::new(Cursor::new(bytes))?.is_apng()?
    {
        return Ok(Encoding::Skipped);
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16383);
    limits.max_image_height = Some(16383);
    limits.max_alloc = Some(MAX_PIXELS * 4);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let (w, h) = decoder.dimensions();
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Ok(Encoding::Skipped);
    }
    let orientation = decoder.orientation()?;
    let icc = decoder.icc_profile()?;
    let exif = decoder.exif_metadata()?;
    let xmp = decoder.xmp_metadata()?;
    let png_metadata = (format == ImageFormat::WebP)
        .then(|| {
            chunks(bytes)
                .find(|(tag, _)| *tag == b"PNGM")
                .map(|(_, data)| data)
        })
        .flatten();
    if icc.is_some()
        && !matches!(
            decoder.color_type(),
            image::ColorType::Rgb8 | image::ColorType::Rgba8
        )
    {
        // A grayscale ICC profile cannot be copied to an RGB WebP.
        return Ok(Encoding::Skipped);
    }
    let image = DynamicImage::from_decoder(decoder)?;
    let poster = if preview {
        let mut thumbnail = image.thumbnail(256, 256);
        thumbnail.apply_orientation(orientation);
        super::media_assets::encode_webp(&thumbnail, 82.).ok()
    } else {
        None
    };
    let resized = if w.max(h) > edge {
        image.resize(edge, edge, image::imageops::FilterType::Lanczos3)
    } else {
        image
    };
    let mut config = webp::WebPConfig::new().map_err(|_| "Не удалось подготовить WebP.")?;
    config.quality = quality;
    config.method = 2;
    let pixels = resized.into_rgba8();
    let (width, height) = pixels.dimensions();
    let encoded = webp::Encoder::from_rgba(&pixels, width, height)
        .encode_advanced(&config)
        .map_err(|error| format!("WebP: {error:?}"))?;
    let alpha = pixels.pixels().any(|pixel| pixel[3] != 255);
    let mut result = b"RIFF\0\0\0\0WEBP".to_vec();
    fn append(out: &mut Vec<u8>, tag: &[u8], data: &[u8]) {
        out.extend_from_slice(tag);
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
        if !data.len().is_multiple_of(2) {
            out.push(0);
        }
    }
    let mut header = [0; 10];
    header[0] = (u8::from(icc.is_some()) << 5)
        | (u8::from(alpha) << 4)
        | (u8::from(exif.is_some()) << 3)
        | (u8::from(xmp.is_some()) << 2);
    header[4..7].copy_from_slice(&(width - 1).to_le_bytes()[..3]);
    header[7..10].copy_from_slice(&(height - 1).to_le_bytes()[..3]);
    append(&mut result, b"VP8X", &header);
    if let Some(data) = &icc {
        append(&mut result, b"ICCP", data);
    }
    for (tag, data) in chunks(&encoded) {
        if matches!(tag, b"ALPH" | b"VP8 ") {
            append(&mut result, tag, data);
        }
    }
    for (tag, data) in [
        (b"EXIF", exif.as_deref()),
        (b"XMP ", xmp.as_deref()),
        (b"PNGM", png_metadata),
    ] {
        if let Some(data) = data {
            append(&mut result, tag, data);
        }
    }
    let size = (result.len() - 8) as u32;
    result[4..8].copy_from_slice(&size.to_le_bytes());
    let saved = bytes.len().saturating_sub(result.len());
    if saved == 0 {
        return Ok(Encoding::NotSmaller(result.len() as u64));
    }
    if standard && (saved < 20_000 || saved * 100 < bytes.len() * 15) {
        return Ok(Encoding::Skipped);
    }
    let mut verified =
        ImageReader::with_format(Cursor::new(&result), ImageFormat::WebP).into_decoder()?;
    if verified.dimensions() != (width, height)
        || verified.orientation()? != orientation
        || verified.icc_profile()? != icc
        || verified.exif_metadata()? != exif
        || verified.xmp_metadata()? != xmp
    {
        return Ok(Encoding::Skipped);
    }
    DynamicImage::from_decoder(verified)?;
    let dims = |w, h| match orientation {
        Orientation::Rotate90
        | Orientation::Rotate270
        | Orientation::Rotate90FlipH
        | Orientation::Rotate270FlipH => (h, w),
        _ => (w, h),
    };
    let (width, height) = dims(width, height);
    Ok(Encoding::Smaller(Encoded {
        bytes: result,
        width,
        height,
        source_size: dims(w, h),
        preview: poster,
    }))
}

impl Candidate {
    /// Preview a snapshot, never a writable library file or an import staging file.
    pub(crate) fn preview_copy(
        &self,
        root: &Path,
        staged: Option<&Path>,
        dir: &Path,
    ) -> Result<PathBuf> {
        let source = if let Some(card) = self.card {
            let relative = if let Some(external) = &self.external {
                let name = external
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or("Нет имени файла")?;
                format!("{card}/media/{name}")
            } else {
                format!("{card}/{}", self.media.path)
            };
            checked_path(root, &relative)?
        } else {
            staged.ok_or("Исходный файл недоступен")?.to_owned()
        };
        let meta = fs::symlink_metadata(&source)?;
        if !meta.is_file() || meta.len() != self.before || meta.len() > MAX_BYTES {
            return Err("Файл изменился после проверки".into());
        }
        // Bound the read even if the source grows after the metadata check.
        use std::io::Read;
        let mut bytes = Vec::with_capacity(self.before as usize + 1);
        fs::File::open(source)?
            .take(self.before + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 != self.before || transaction::hash(&bytes) != self.hash {
            return Err("Файл изменился после проверки".into());
        }
        let ext = match image::guess_format(&bytes)? {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
            ImageFormat::WebP => "webp",
            _ => return Err("Неподдерживаемое изображение".into()),
        };
        // Preview can modify a snapshot. Never return edited bytes or overwrite
        // a copy that is still open. A new revision can also retain its media ID.
        // If a snapshot was edited, cache its replacement too. Otherwise every
        // subsequent click leaves another full-size temporary copy behind.
        let stem = format!("{}-{}", self.media.id, self.hash);
        let mut path = dir.join(format!("{stem}.{ext}"));
        let mut revision = 0usize;
        loop {
            match fs::symlink_metadata(&path) {
                Ok(cached)
                    if cached.is_file()
                        && cached.len() == self.before
                        && transaction::hash_file(&path)? == self.hash =>
                {
                    return Ok(path);
                }
                Ok(_) => {
                    revision += 1;
                    path = dir.join(format!("{stem}-{revision}.{ext}"));
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => break,
                Err(e) => return Err(e.into()),
            }
        }
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        std::io::Write::write_all(&mut tmp, &bytes)?;
        tmp.persist_noclobber(&path)?;
        Ok(path)
    }

    pub(crate) fn from_encoded(
        card: Option<CardId>,
        media: Media,
        hash: String,
        before: u64,
        encoded: Encoded,
        preview: Option<iced::widget::image::Handle>,
    ) -> Self {
        Self {
            card,
            media,
            hash,
            before,
            after: encoded.bytes.len() as u64,
            dimensions: (encoded.width, encoded.height),
            preview: preview
                .or_else(|| encoded.preview.map(iced::widget::image::Handle::from_bytes)),
            external: None,
        }
    }
}

#[derive(Debug, Default)]
pub struct Scan {
    pub candidates: Vec<Candidate>,
    checked: BTreeMap<CardId, Edits>,
    redundant: Vec<Duplicate>,
}

#[derive(Debug)]
struct Duplicate {
    card: CardId,
    registered: MediaId,
    source: String,
    hash: String,
}

#[derive(Debug, Clone, Default)]
pub struct RecordedQuality {
    pub cards: BTreeMap<CardId, SavedCard>,
    pub warning: Option<String>,
}

impl Scan {
    pub(crate) fn external_cards(&self) -> impl Iterator<Item = CardId> + '_ {
        self.candidates
            .iter()
            .filter(|file| file.external.is_some())
            .filter_map(|file| file.card)
    }
}

pub(crate) fn scan(
    root: &Path,
    notes: &[CardId],
    cancel: &AtomicBool,
    mut report_progress: impl FnMut(f64),
) -> Result<Scan> {
    let policy = Policies::load(root)?;
    let mut result = Scan::default();
    let total = notes.len() as f64;
    for (note_index, &card) in notes.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(Scan::default());
        }
        report_progress(note_index as f64 / total);
        let path = checked_path(root, &format!("{card}/card.json"))?;
        let Ok(data) = fs::read(path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_slice::<CardManifest>(&data) else {
            continue;
        };
        if manifest.id != card || manifest.validate().is_err() {
            continue;
        }
        let folder = checked_path(root, &format!("{card}/media"))?;
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        let tracked: HashMap<_, _> = manifest
            .media
            .iter()
            .map(|item| (item.path.as_str(), item))
            .collect();
        let mut paths: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
        paths.sort();
        let file_count = paths.len() as f64;
        for (file_index, path) in paths.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Ok(Scan::default());
            }
            if file_index > 0 {
                report_progress((note_index as f64 + file_index as f64 / file_count) / total);
            }
            if !fs::symlink_metadata(&path).is_ok_and(|stat| {
                stat.is_file() && (MIN_BYTES as u64..=MAX_BYTES).contains(&stat.len())
            }) {
                continue;
            }
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let relative = format!("media/{name}");
            let tracked = tracked.get(relative.as_str()).copied();
            if tracked.is_some_and(|item| item.kind != MediaKind::Photo)
                || !path
                    .extension()
                    .and_then(|value| value.to_str())
                    .is_some_and(|ext| {
                        ["jpeg", "jpg", "png", "webp"].contains(&ext.to_ascii_lowercase().as_str())
                    })
            {
                continue;
            }
            let Ok(path) = checked_path(root, &format!("{card}/{relative}")) else {
                continue;
            };
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let hash = transaction::hash(&bytes);
            if let Some(media) = tracked
                && policy.get(card, media.id, &hash).is_some()
            {
                continue;
            }
            // A stable ID allows a copied file to be cleaned up after interrupted publication.
            let external_id = if tracked.is_none() {
                let key = transaction::hash(format!("{card}/{name}/{hash}").as_bytes());
                let id = uuid::Uuid::parse_str(&key[..32])?
                    .to_string()
                    .parse::<MediaId>()?;
                if let Some(item) = manifest.media.iter().find(|item| item.id == id) {
                    let registered = checked_path(root, &format!("{card}/{}", item.path))?;
                    if transaction::hash_file(&registered).ok().as_ref() == Some(&hash) {
                        result.redundant.push(Duplicate {
                            card,
                            registered: id,
                            source: relative,
                            hash,
                        });
                    }
                    continue;
                }
                Some(id)
            } else {
                None
            };
            let Ok(encoded) = compact(&bytes, true) else {
                continue;
            };
            let Some(encoded) = encoded else {
                if let Some(media) = tracked {
                    result.checked.entry(card).or_default().insert(
                        media.id,
                        Decision {
                            hash,
                            mode: Mode::Ineligible,
                        },
                    );
                }
                continue;
            };
            let media = if let Some(media) = tracked {
                media.clone()
            } else {
                let id = external_id.expect("external attachment ID");
                let ext = match image::guess_format(&bytes)? {
                    ImageFormat::Png => "png",
                    ImageFormat::WebP => "webp",
                    _ => "jpg",
                };
                Media {
                    id,
                    path: format!("media/{id}.{ext}"),
                    original_name: name.into(),
                    kind: MediaKind::Photo,
                    width: encoded.source_size.0,
                    height: encoded.source_size.1,
                    duration_ms: None,
                }
            };
            let mut candidate =
                Candidate::from_encoded(Some(card), media, hash, bytes.len() as u64, encoded, None);
            if tracked.is_none() {
                candidate.external = Some(path);
            }
            result.candidates.push(candidate);
        }
    }
    report_progress(1.0);
    Ok(result)
}

impl Library {
    pub(crate) fn record_media_quality(
        &mut self,
        scan: &Scan,
        choices: &HashMap<MediaId, Mode>,
        excluded: &HashSet<CardId>,
        cancel: &AtomicBool,
    ) -> RecordedQuality {
        let mut report = RecordedQuality::default();
        report.warning = self
            .record_quality_choices(scan, choices, excluded, cancel, &mut report.cards)
            .err()
            .map(|error| error.to_string());
        report
    }

    fn record_quality_choices(
        &mut self,
        scan: &Scan,
        choices: &HashMap<MediaId, Mode>,
        excluded: &HashSet<CardId>,
        cancel: &AtomicBool,
        changed: &mut BTreeMap<CardId, SavedCard>,
    ) -> Result<()> {
        let mut edits = scan.checked.clone();
        for file in &scan.candidates {
            if cancel.load(Ordering::Relaxed) {
                return Ok(());
            }
            let Some(card) = file.card.filter(|id| !excluded.contains(id)) else {
                continue;
            };
            let Some(&mode) = choices.get(&file.media.id) else {
                continue;
            };
            if let Some(path) = &file.external {
                let path = checked_path(
                    self.root(),
                    &format!(
                        "{card}/media/{}",
                        path.file_name()
                            .and_then(|p| p.to_str())
                            .ok_or("Некорректный путь вложения")?
                    ),
                )?;
                if transaction::hash_file(&path).ok().as_ref() != Some(&file.hash) {
                    continue;
                }
                let base = self.read_card(card)?;
                let mut draft = crate::domain::model::DraftCard::from(base.card());
                draft.media.push(file.media.clone());
                let payload = MediaPayload::File {
                    source: path.clone(),
                    sha256: file.hash.clone(),
                    bytes: file.before,
                    preview: None,
                };
                let decision = BTreeMap::from([(
                    file.media.id,
                    Decision {
                        hash: file.hash.clone(),
                        mode,
                    },
                )]);
                let outcome = self.save_edit_payloads_with_quality(
                    &base,
                    &draft,
                    &[],
                    &HashMap::from([(file.media.id, payload)]),
                    (&BTreeMap::new(), &decision),
                )?;
                changed.insert(card, outcome.snapshot.card().clone());
                if !outcome.cleanup_pending
                    && transaction::hash_file(&path).ok().as_ref() == Some(&file.hash)
                {
                    let _ = fs::remove_file(path);
                }
            } else {
                edits.entry(card).or_default().insert(
                    file.media.id,
                    Decision {
                        hash: file.hash.clone(),
                        mode,
                    },
                );
            }
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        edits.retain(|id, _| !excluded.contains(id));
        if !edits.is_empty() {
            let root = self.root();
            let mut policy = Policies::load(root)?;
            for (card, edits) in edits {
                policy.notes.entry(card).or_default().extend(edits);
            }
            let (mut writes, mut expected) = (Vec::new(), HashMap::new());
            policy.enqueue(&mut writes, &mut expected)?;
            transaction::commit_checked(root, writes, &expected, |_| {})?;
        }
        for duplicate in &scan.redundant {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            if !excluded.contains(&duplicate.card) {
                self.remove_verified_duplicate(duplicate)?;
            }
        }
        Ok(())
    }

    fn remove_verified_duplicate(&self, duplicate: &Duplicate) -> Result<()> {
        let Ok(snapshot) = self.read_card(duplicate.card) else {
            return Ok(());
        };
        let media = &snapshot.card().manifest.media;
        if media.iter().any(|item| item.path == duplicate.source) {
            return Ok(());
        }
        let Some(registered) = media.iter().find(|item| item.id == duplicate.registered) else {
            return Ok(());
        };
        let root = self.root();
        let registered = checked_path(root, &format!("{}/{}", duplicate.card, registered.path))?;
        let source = checked_path(root, &format!("{}/{}", duplicate.card, duplicate.source))?;
        if transaction::hash_file(&registered).ok().as_ref() == Some(&duplicate.hash)
            && transaction::hash_file(&source).ok().as_ref() == Some(&duplicate.hash)
        {
            let _ = fs::remove_file(source);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{
        ImageEncoder,
        codecs::png::{CompressionType, FilterType, PngEncoder},
    };

    fn photo(value: u8) -> Vec<u8> {
        let pixels = image::RgbImage::from_pixel(2800, 650, image::Rgb([value, 24, 56]));
        let mut png = Vec::new();
        PngEncoder::new_with_quality(
            &mut png,
            CompressionType::Uncompressed,
            FilterType::NoFilter,
        )
        .write_image(&pixels, 2800, 650, image::ExtendedColorType::Rgb8)
        .unwrap();
        png
    }

    #[test]
    fn preview_copies_preserve_staging_and_library_sources() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::create_for_ui(root.path()).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let card = CardId::new();
        let id = MediaId::new();
        let folder = checked_path(library.root(), &format!("{card}/media")).unwrap();
        fs::create_dir_all(&folder).unwrap();
        let staged = root.path().join("staged-without-extension");
        let mut data = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(3, 2)
            .write_to(&mut data, ImageFormat::Png)
            .unwrap();
        let bytes = data.into_inner();
        fs::write(&staged, &bytes).unwrap();
        let mut file = Candidate {
            card: None,
            media: Media {
                id,
                path: format!("media/{id}.png"),
                original_name: "фото.png".into(),
                kind: MediaKind::Photo,
                width: 3,
                height: 2,
                duration_ms: None,
            },
            hash: transaction::hash(&bytes),
            before: bytes.len() as u64,
            after: 0,
            dimensions: (3, 2),
            preview: None,
            external: None,
        };
        let copy = |file: &Candidate, source: Option<&Path>| {
            file.preview_copy(library.root(), source, temp.path())
        };
        assert!(copy(&file, None).is_err());
        let snapshot = copy(&file, Some(&staged)).unwrap();
        assert_eq!(snapshot.parent(), Some(temp.path()));
        assert_eq!(snapshot.extension().unwrap(), "png");
        assert_eq!(fs::read(&snapshot).unwrap(), bytes);
        assert_eq!(copy(&file, Some(&staged)).unwrap(), snapshot);
        let mut edited = bytes.clone();
        *edited.last_mut().unwrap() ^= 1;
        fs::write(&snapshot, &edited).unwrap();
        assert_eq!(fs::read(&staged).unwrap(), bytes);
        let fresh = copy(&file, Some(&staged)).unwrap();
        assert_eq!(fs::read(&fresh).unwrap(), bytes);
        assert_eq!(copy(&file, Some(&staged)).unwrap(), fresh);
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
        assert_eq!(fs::read(&snapshot).unwrap(), edited);
        fs::write(&staged, &edited).unwrap();
        assert!(copy(&file, Some(&staged)).is_err());

        file.card = Some(card);
        let registered = folder.join(format!("{id}.png"));
        fs::write(&registered, &bytes).unwrap();
        let registered_copy = copy(&file, None).unwrap();
        assert_eq!(fs::read(&registered_copy).unwrap(), bytes);
        let external = folder.join("из Finder.png");
        fs::rename(&registered, &external).unwrap();
        assert!(copy(&file, None).is_err());
        file.external = Some(external.clone());
        let external_copy = copy(&file, None).unwrap();
        assert_eq!(fs::read(&external_copy).unwrap(), bytes);
        temp.close().unwrap();
        assert!(!fresh.exists() && !registered_copy.exists() && !external_copy.exists());
        assert_eq!(fs::read(&external).unwrap(), bytes);
        assert_eq!(fs::read(&staged).unwrap(), edited);
    }

    #[test]
    fn choices_control_external_and_registered_files_and_follow_the_published_bytes() {
        use super::super::queued_optimization as queue;

        let root = tempfile::tempdir().unwrap();
        let mut library = Library::create_for_ui(root.path()).unwrap();
        let mut draft =
            crate::domain::model::DraftCard::new("2026-12-02T09:00:00+03:00".parse().unwrap());
        let id = MediaId::new();
        draft.title = Some("Фото".into());
        draft.cover = Some(id);
        let media = Media {
            id,
            path: format!("media/{id}.png"),
            original_name: "protected.png".into(),
            kind: MediaKind::Photo,
            width: 2800,
            height: 650,
            duration_ms: None,
        };
        draft.media.push(media.clone());
        library
            .save_new(&draft, &[], &HashMap::from([(id, photo(10))]))
            .unwrap();
        let path = checked_path(
            library.root(),
            &format!("{}/media/from-finder.png", draft.id),
        )
        .unwrap();
        fs::write(&path, photo(25)).unwrap();
        let cancel = AtomicBool::new(false);
        let mut progress = Vec::new();
        let found = scan(library.root(), &[draft.id], &cancel, |fraction| {
            progress.push(fraction);
        })
        .unwrap();
        assert_eq!(progress, [0.0, 0.5, 1.0]);
        assert!(path.is_file());
        assert_eq!(found.candidates.len(), 2);
        let external = found
            .candidates
            .iter()
            .find(|item| item.external.is_some())
            .unwrap();
        let external_id = external.media.id;
        let choices = HashMap::from([(id, Mode::Original), (external_id, Mode::Compact)]);
        cancel.store(true, Ordering::Relaxed);
        let stopped = library.record_media_quality(&found, &choices, &HashSet::new(), &cancel);
        assert!(stopped.warning.is_none() && stopped.cards.is_empty());
        assert!(path.is_file());
        assert_eq!(
            library
                .read_card(draft.id)
                .unwrap()
                .card()
                .manifest
                .media
                .len(),
            1
        );
        cancel.store(false, Ordering::Relaxed);

        let report = library.record_media_quality(&found, &choices, &HashSet::new(), &cancel);
        assert!(report.warning.is_none());
        assert_eq!(report.cards.len(), 1);
        assert!(!path.exists());

        // An interrupted cleanup can leave the Finder source beside its registered copy.
        let registered = checked_path(
            library.root(),
            &format!("{}/{}", draft.id, external.media.path),
        )
        .unwrap();
        let registered_bytes = fs::read(&registered).unwrap();
        fs::write(&path, &registered_bytes).unwrap();
        let retry = scan(library.root(), &[draft.id], &cancel, |_| {}).unwrap();
        assert_eq!(retry.redundant.len(), 1);
        fs::remove_file(&registered).unwrap();
        library.record_media_quality(&retry, &HashMap::new(), &HashSet::new(), &cancel);
        assert_eq!(fs::read(&path).unwrap(), registered_bytes);
        fs::write(&registered, &registered_bytes).unwrap();
        library.record_media_quality(&retry, &HashMap::new(), &HashSet::new(), &cancel);
        assert!(!path.exists());
        assert!(
            scan(library.root(), &[draft.id], &cancel, |_| {})
                .unwrap()
                .candidates
                .is_empty()
        );

        let cinema = library.cinema().unwrap();
        let plan = queue::plan(library.root(), vec![draft.id], &cinema, &cancel).unwrap();
        assert_eq!(plan.items, vec![queue::Item::Note(draft.id)]);
        let prepared =
            queue::prepare(library.root(), plan.items[0], None, &plan.cache, &cancel).unwrap();
        library.apply_queued_optimization(&prepared).unwrap();
        let saved = library.read_card(draft.id).unwrap();
        let manifest = &saved.card().manifest;
        assert_eq!(manifest.cover, Some(id));
        assert_eq!(manifest.media[0].width, 2800);
        assert_eq!(manifest.media[1].width, 2560);
        assert!(manifest.media[1].path.ends_with(".webp"));
        assert_eq!(
            Policies::load(library.root())
                .unwrap()
                .decision(draft.id, external_id)
                .unwrap()
                .mode,
            Mode::Finished
        );
        assert!(
            scan(library.root(), &[draft.id], &cancel, |_| {})
                .unwrap()
                .candidates
                .is_empty()
        );
        assert!(
            queue::plan(library.root(), vec![draft.id], &cinema, &cancel)
                .unwrap()
                .items
                .is_empty()
        );

        let replaced = checked_path(
            library.root(),
            &format!("{}/{}", draft.id, manifest.media[0].path),
        )
        .unwrap();
        let replacement = if manifest.media[0].path.ends_with(".webp") {
            let mut data = Vec::new();
            let image = image::RgbImage::from_fn(2800, 650, |x, y| {
                image::Rgb([x as u8, y as u8, (x * y) as u8])
            });
            image::codecs::webp::WebPEncoder::new_lossless(&mut data)
                .write_image(&image, 2800, 650, image::ExtendedColorType::Rgb8)
                .unwrap();
            data
        } else {
            photo(96)
        };
        fs::write(replaced, replacement).unwrap();
        assert_eq!(
            scan(library.root(), &[draft.id], &cancel, |_| {})
                .unwrap()
                .candidates
                .len(),
            1
        );
    }

    #[test]
    fn recording_failure_returns_previously_committed_attachments() {
        let root = tempfile::tempdir().unwrap();
        let mut library = Library::create_for_ui(root.path()).unwrap();
        let mut draft =
            crate::domain::model::DraftCard::new("2026-12-02T09:00:00+03:00".parse().unwrap());
        draft.title = Some("Фото".into());
        library.save_new(&draft, &[], &HashMap::new()).unwrap();
        let folder = checked_path(library.root(), &format!("{}/media", draft.id)).unwrap();
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("a.png"), photo(10)).unwrap();
        fs::write(folder.join("b.png"), photo(20)).unwrap();
        let cancel = AtomicBool::new(false);
        let scan = scan(library.root(), &[draft.id], &cancel, |_| {}).unwrap();
        assert_eq!(scan.candidates.len(), 2);
        let conflict = checked_path(
            library.root(),
            &format!("{}/{}", draft.id, scan.candidates[1].media.path),
        )
        .unwrap();
        fs::write(&conflict, b"external destination").unwrap();
        let choices = scan
            .candidates
            .iter()
            .map(|file| (file.media.id, Mode::Original))
            .collect();
        let report = library.record_media_quality(&scan, &choices, &HashSet::new(), &cancel);
        assert!(report.warning.is_some());
        assert_eq!(
            report.cards[&draft.id].manifest.media,
            vec![scan.candidates[0].media.clone()]
        );
        assert_eq!(
            library.read_card(draft.id).unwrap().card(),
            &report.cards[&draft.id]
        );
        assert!(!folder.join("a.png").exists());
        assert!(folder.join("b.png").exists());
        assert_eq!(fs::read(conflict).unwrap(), b"external destination");
    }
}
