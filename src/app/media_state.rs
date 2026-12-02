//! Attachment state shared by the editor and its save worker.
use super::{import_staging::ImportJob, media_import::Report};
use crate::{
    domain::{
        ids::{CardId, MediaId},
        model::{Media, MediaKind},
    },
    storage::{
        card::MediaPayload,
        media_quality::{Candidate, Decision, Edits, Mode},
        transaction::checked_path,
    },
};
use iced::widget::image::Handle;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, Mutex},
};
#[derive(Default)]
pub struct MediaState {
    pub items: Vec<Media>,
    pub cover: Option<MediaId>,
    pub payloads: HashMap<MediaId, MediaPayload>,
    pub posters: HashMap<MediaId, Handle>,
    pub jobs: Vec<Arc<ImportJob>>,
    pub(crate) quality: Edits,
    pub(crate) quality_dirty: bool,
    pub(crate) quality_reviewed: HashSet<MediaId>,
    pub(crate) candidates: Vec<Candidate>,
}
impl MediaState {
    pub fn load(&mut self, items: Vec<Media>, cover: Option<MediaId>) {
        *self = Self {
            items,
            cover,
            ..Self::default()
        };
    }
    pub fn apply(&mut self, report: Report) -> Vec<(String, String)> {
        if !report.attachments.is_empty() {
            self.jobs.push(report.job);
        }
        for attachment in report.attachments {
            let id = attachment.media.id;
            if let Some(candidate) = attachment.quality {
                self.quality.insert(
                    id,
                    Decision {
                        hash: candidate.hash.clone(),
                        mode: Mode::Compact,
                    },
                );
                self.candidates.push(candidate);
            }
            if let Some(poster) = &attachment.poster {
                self.posters.insert(id, Handle::from_bytes(poster.clone()));
            }
            self.payloads.insert(
                id,
                MediaPayload::File {
                    source: attachment.source.path,
                    sha256: attachment.source.sha256,
                    bytes: attachment.source.bytes,
                    preview: attachment.poster,
                },
            );
            self.items.push(attachment.media);
        }
        if self.cover.is_none() {
            self.cover = self.items.first().map(|m| m.id);
        }
        report.failures
    }
    pub fn remove(&mut self, id: MediaId) {
        self.items.retain(|m| m.id != id);
        self.candidates.retain(|file| file.media.id != id);
        self.quality.remove(&id);
        self.quality_reviewed.remove(&id);
        self.payloads.remove(&id);
        self.posters.remove(&id);
        if self.cover == Some(id) {
            self.cover = self.items.first().map(|m| m.id);
        }
    }
}
pub fn cached_poster(root: &Path, card: CardId, id: MediaId) -> Option<Handle> {
    for ext in ["webp", "png"] {
        if let Ok(path) = checked_path(root, &format!("{card}/previews/{id}.{ext}"))
            && path.is_file()
        {
            return Some(Handle::from_path(path));
        }
    }
    None
}

pub fn stored_poster(
    root: &Path,
    library: &Mutex<crate::storage::library::Library>,
    card: CardId,
    item: &Media,
) -> Option<Handle> {
    if let Some(handle) = cached_poster(root, card, item.id) {
        return Some(handle);
    }
    let original = checked_path(root, &format!("{card}/{}", item.path)).ok()?;
    let bytes = match item.kind {
        MediaKind::Photo => {
            super::media_decode::encode_poster(super::photo_loader::decode_image(&original).ok()?)
                .ok()?
        }
        MediaKind::Video => super::media_decode::video_poster(
            &crate::platform::media_probe::video(&original)
                .ok()?
                .poster?,
        )
        .ok()?,
    };
    if let Ok(library) = library.lock()
        && library.root() == root
        && let Ok(card_data) = library.read_card(card)
        && card_data.card().manifest.media.contains(item)
        && let Ok(path) =
            crate::storage::media_assets::cache_poster(root, card, item.id, &original, &bytes)
    {
        return Some(Handle::from_path(path));
    }
    Some(Handle::from_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_legacy_preview_is_rendered_from_its_own_original() {
        let root = tempfile::tempdir().unwrap();
        let library = Mutex::new(crate::storage::library::Library::create(root.path()).unwrap());
        let card = CardId::new();
        let id = MediaId::new();
        let item = Media {
            id,
            path: format!("media/{id}.png"),
            original_name: "photo.png".into(),
            kind: MediaKind::Photo,
            width: 2,
            height: 1,
            duration_ms: None,
        };
        let original = root.path().join(card.to_string()).join(&item.path);
        std::fs::create_dir_all(original.parent().unwrap()).unwrap();
        let color = [21, 52, 91, 255];
        image::RgbaImage::from_pixel(2, 1, image::Rgba(color))
            .save(&original)
            .unwrap();
        let canonical = root.path().canonicalize().unwrap();
        let handle = stored_poster(&canonical, &library, card, &item).unwrap();
        let Handle::Bytes(_, bytes) = handle else {
            panic!("unregistered source uses in-memory thumbnail");
        };
        let thumbnail = image::load_from_memory(&bytes).unwrap().into_rgba8();
        assert_eq!(thumbnail.dimensions(), (2, 1));
        for (actual, expected) in thumbnail.get_pixel(0, 0).0.into_iter().zip(color) {
            assert!(actual.abs_diff(expected) <= 5);
        }
        assert!(!root.path().join(card.to_string()).join("previews").exists());
    }
}
