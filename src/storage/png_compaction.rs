//! Recompress compatible note PNGs without changing file paths, pixels, or PNG metadata.
use super::{
    layout,
    transaction::{self, Result, WriteFile, checked_path},
};
use crate::domain::{
    ids::CardId,
    model::{CardManifest, MediaKind},
};
use std::{collections::HashMap, fs, path::Path, time::Duration};

pub(super) const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PIXEL_BYTES: usize = 128 * 1024 * 1024;

pub(super) fn run(root: &Path, cache: &mut super::media_assets::OptimizationCache) -> Result<()> {
    let mut failed = 0;
    for entry in fs::read_dir(layout::notes(root)?)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|s| s.parse::<CardId>().ok()) else {
            continue;
        };
        if name != id.to_string().as_str() {
            continue;
        }
        let relative = format!("{id}/card.json");
        let Ok(manifest_bytes) = fs::read(checked_path(root, &relative)?) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_slice::<CardManifest>(&manifest_bytes) else {
            continue;
        };
        if manifest.id != id || manifest.validate().is_err() {
            continue;
        }
        for media in manifest.media {
            if media.kind == MediaKind::Photo && media.path.ends_with(".png") {
                let path = format!("{id}/{}", media.path);
                if compact(root, &path, &relative, &manifest_bytes, cache).is_err() {
                    failed += 1;
                    transaction::recover(root, |_| {})?;
                }
            }
        }
    }
    if failed > 0 {
        return Err(format!("Не удалось проверить или сжать PNG-вложения: {failed}.").into());
    }
    Ok(())
}

fn compact(
    root: &Path,
    relative: &str,
    manifest: &str,
    manifest_bytes: &[u8],
    cache: &mut super::media_assets::OptimizationCache,
) -> Result<()> {
    let path = checked_path(root, relative)?;
    if !path.is_file() || fs::metadata(&path)?.len() > MAX_FILE_BYTES {
        return Ok(());
    }
    let original = fs::read(path)?;
    let hash = transaction::hash(&original);
    if cache.checked(relative, &hash) {
        return Ok(());
    }
    let Some(bytes) = optimize(&original, 2)? else {
        cache.record(relative, hash);
        return Ok(());
    };
    let optimized_hash = transaction::hash(&bytes);
    if fs::read(checked_path(root, manifest)?)? != manifest_bytes {
        return Err("Карточка изменилась во время сжатия PNG.".into());
    }
    transaction::commit_checked(
        root,
        vec![WriteFile {
            path: relative.into(),
            bytes,
        }],
        &HashMap::from([(relative.into(), Some(hash))]),
        |_| {},
    )?;
    cache.record(relative, optimized_hash);
    Ok(())
}

pub(super) fn optimize(original: &[u8], preset: u8) -> Result<Option<Vec<u8>>> {
    let meta = metadata(original)?;
    if meta.iter().any(|chunk| {
        let kind = &chunk[..4];
        matches!(kind, b"acTL" | b"fcTL" | b"fdAT" | b"iDOT" | b"dSIG")
            || (kind[3].is_ascii_uppercase()
                && !matches!(
                    kind,
                    b"IHDR"
                        | b"IEND"
                        | b"PLTE"
                        | b"iCCP"
                        | b"sRGB"
                        | b"gAMA"
                        | b"cHRM"
                        | b"sBIT"
                        | b"tRNS"
                        | b"bKGD"
                        | b"hIST"
                        | b"cICP"
                        | b"mDCV"
                        | b"cLLI"
                ))
    }) {
        return Ok(None);
    }
    let options = oxipng::Options {
        interlace: None,
        bit_depth_reduction: false,
        color_type_reduction: false,
        palette_reduction: false,
        grayscale_reduction: false,
        timeout: Some(Duration::from_secs(3)),
        max_decompressed_size: Some(MAX_PIXEL_BYTES),
        ..oxipng::Options::from_preset(preset)
    };
    let encoded = oxipng::optimize_from_memory(original, &options)?;
    if encoded.len() >= original.len() || metadata(&encoded)? != meta {
        return Ok(None);
    }
    let decode = |bytes| -> Result<image::DynamicImage> {
        let mut reader =
            image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(MAX_PIXEL_BYTES as u64);
        reader.limits(limits);
        Ok(reader.decode()?)
    };
    if decode(original)? != decode(&encoded)? {
        return Err("Не совпадают пиксели после сжатия PNG.".into());
    }
    Ok(Some(encoded))
}

/// Compare every non-IDAT chunk byte for byte, including private metadata and checksums.
fn metadata(mut bytes: &[u8]) -> Result<Vec<&[u8]>> {
    bytes = bytes
        .strip_prefix(b"\x89PNG\r\n\x1a\n")
        .ok_or("Неверная сигнатура PNG.")?;
    let mut chunks = Vec::new();
    loop {
        let length =
            u32::from_be_bytes(bytes.get(..4).ok_or("Усечённый PNG.")?.try_into()?) as usize;
        let (chunk, rest) = bytes
            .split_at_checked(length.checked_add(12).ok_or("Повреждённый PNG.")?)
            .ok_or("Усечённый PNG.")?;
        let kind = &chunk[4..8];
        if kind != b"IDAT" {
            chunks.push(&chunk[4..]);
        }
        if kind == b"IEND" {
            if !rest.is_empty() {
                return Err("Данные после конца PNG не будут изменены.".into());
            }
            return Ok(chunks);
        }
        bytes = rest;
    }
}
