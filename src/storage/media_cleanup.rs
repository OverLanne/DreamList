//! Durable, idempotent cleanup of explicitly removed attachments after card commit.
use super::transaction::{Result, WriteFile, checked_path, hash, hash_file};
use crate::domain::{
    ids::CardId,
    model::{CardManifest, Media},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::Path,
};
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Queue {
    version: u32,
    entries: Vec<Entry>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    media: Media,
    sha256: String,
}
fn relative(card: CardId) -> String {
    format!("{card}/media_cleanup.json")
}
fn read(root: &Path, card: CardId) -> Result<(Queue, Option<String>)> {
    let path = checked_path(root, &relative(card))?;
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Ok((
                Queue {
                    version: 1,
                    entries: vec![],
                },
                None,
            ));
        }
        Err(e) => return Err(e.into()),
    };
    let queue: Queue = serde_json::from_slice(&bytes)?;
    if queue.version != 1 {
        return Err("Неизвестная версия очереди удаления медиа".into());
    }
    let mut seen = HashSet::new();
    for entry in &queue.entries {
        entry.media.validate()?;
        if entry.sha256.len() != 64
            || !entry.sha256.bytes().all(|v| v.is_ascii_hexdigit())
            || !seen.insert(entry.media.id)
        {
            return Err("Некорректная очередь удаления медиа".into());
        }
    }
    Ok((queue, Some(hash(&bytes))))
}
pub(super) fn prepare(
    root: &Path,
    card: CardId,
    removed: &[Media],
    expected_hashes: &HashMap<String, String>,
) -> Result<Option<(WriteFile, Option<String>)>> {
    let (mut queue, old_hash) = read(root, card)?;
    for media in removed {
        if queue.entries.iter().any(|entry| entry.media.id == media.id) {
            continue;
        }
        let source = checked_path(root, &format!("{card}/{}", media.path))?;
        match hash_file(&source) {
            Ok(sha256)
                if expected_hashes
                    .get(&media.path)
                    .is_some_and(|expected| expected != &sha256) =>
            {
                return Err("Вложение изменено во время оптимизации".into());
            }
            Ok(sha256) => queue.entries.push(Entry {
                media: media.clone(),
                sha256,
            }),
            Err(e)
                if !expected_hashes.contains_key(&media.path)
                    && e.downcast_ref::<io::Error>()
                        .is_some_and(|e| e.kind() == io::ErrorKind::NotFound) => {}
            Err(e) => return Err(e),
        }
    }
    if queue.entries.is_empty() {
        return Ok(None);
    }
    Ok(Some((
        WriteFile {
            path: relative(card),
            bytes: serde_json::to_vec_pretty(&queue)?,
        },
        old_hash,
    )))
}
pub(super) fn run(root: &Path, card: CardId) -> Result<()> {
    let (queue, _) = read(root, card)?;
    if queue.entries.is_empty() {
        return Ok(());
    }
    let manifest: CardManifest = serde_json::from_slice(&fs::read(checked_path(
        root,
        &format!("{card}/card.json"),
    )?)?)?;
    manifest.validate()?;
    if manifest.id != card {
        return Err("ID очереди не совпадает с карточкой".into());
    }
    let removed: Vec<_> = queue
        .entries
        .iter()
        .filter(|entry| !manifest.media.iter().any(|m| m.path == entry.media.path))
        .collect();
    // Validate every original before deleting any file; never erase external replacements.
    for entry in &removed {
        let path = checked_path(root, &format!("{card}/{}", entry.media.path))?;
        match hash_file(&path) {
            Ok(actual) if actual != entry.sha256 => {
                return Err("Удаляемое вложение изменено извне".into());
            }
            Ok(_) => {}
            Err(e)
                if e.downcast_ref::<io::Error>()
                    .is_some_and(|e| e.kind() == io::ErrorKind::NotFound) => {}
            Err(e) => return Err(e),
        }
    }
    for entry in removed {
        let mut paths = vec![format!("{card}/{}", entry.media.path)];
        if !manifest.media.iter().any(|m| m.id == entry.media.id) {
            paths.extend(
                ["png", "webp"].map(|ext| format!("{card}/previews/{}.{ext}", entry.media.id)),
            );
        }
        for relative in paths {
            let path = checked_path(root, &relative)?;
            match fs::remove_file(&path) {
                Ok(()) => File::open(path.parent().ok_or("Нет родительской папки")?)?.sync_all()?,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
    let directory = checked_path(root, &card.to_string())?;
    let temporary = directory.join(format!(".media-cleanup-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(&serde_json::to_vec(&Queue {
            version: 1,
            entries: vec![],
        })?)?;
        file.sync_all()?;
        fs::rename(&temporary, checked_path(root, &relative(card))?)?;
        File::open(directory)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}
pub(super) fn run_all(root: &Path) -> Vec<super::index::Diagnostic> {
    let mut diagnostics = vec![];
    let Ok(entries) = super::layout::notes(root).and_then(|dir| Ok(fs::read_dir(dir)?)) else {
        return diagnostics;
    };
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Ok(card) = name.parse::<CardId>() else {
            continue;
        };
        if let Err(error) = run(root, card) {
            diagnostics.push(super::index::Diagnostic {
                path: relative(card),
                reason: format!("Очистка вложений отложена: {error}"),
            });
        }
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{card_session::CardSession, import_staging::ImportJob, media_decode::decode},
        storage::{card::MediaPayload, library::Library},
    };
    use std::{collections::HashMap, sync::atomic::AtomicBool};
    #[test]
    fn committed_removal_resumes_after_crash_and_preserves_external_replacements() {
        for replace in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let source = tempfile::tempdir().unwrap();
            let photo = source.path().join("photo.png");
            image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 0, 0, 255]))
                .save(&photo)
                .unwrap();
            let mut library = Library::create(root.path()).unwrap();
            let mut job = ImportJob::new(root.path(), 1).unwrap();
            let prepared = job
                .copy_source(&photo, &AtomicBool::new(false), |_, _| {})
                .unwrap()
                .clone();
            let media = decode(&prepared).unwrap().media;
            let mut editor = CardSession::new("2026-11-18T12:00:00+03:00".parse().unwrap(), None);
            editor.draft_mut().unwrap().media.push(media.clone());
            editor.draft_mut().unwrap().note = "Attachment regression fixture".into();
            editor
                .save_payloads(
                    &mut library,
                    &HashMap::from([(
                        media.id,
                        MediaPayload::File {
                            source: prepared.path,
                            sha256: prepared.sha256,
                            bytes: prepared.bytes,
                            preview: None,
                        },
                    )]),
                )
                .unwrap();
            let id = editor.saved().unwrap().manifest.id;
            let base = library.read_card(id).unwrap();
            let mut draft = crate::domain::model::DraftCard::from(base.card());
            draft.media.clear();
            draft.cover = None;
            let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                library
                    .save_edit_with_hook(&base, &draft, &[], |stage| {
                        if stage == "committed" {
                            panic!("simulated interruption before media cleanup");
                        }
                    })
                    .unwrap();
            }));
            assert!(interrupted.is_err());
            let original = root.path().join(id.to_string()).join(&media.path);
            assert!(original.exists());
            if replace {
                fs::write(&original, b"external replacement").unwrap();
            }
            drop(library);
            let reopened = Library::open(root.path()).unwrap();
            assert!(
                reopened
                    .read_card(id)
                    .unwrap()
                    .card()
                    .manifest
                    .media
                    .is_empty()
            );
            if replace {
                assert_eq!(fs::read(original).unwrap(), b"external replacement");
                assert!(
                    reopened
                        .diagnostics
                        .iter()
                        .any(|d| d.reason.contains("Очистка вложений отложена"))
                );
            } else {
                assert!(!original.exists());
                run(root.path(), id).unwrap(); // idempotent retry
            }
            assert!(photo.exists());
        }
    }
}
