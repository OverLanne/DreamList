//! Attachment state shared by the editor and its save worker.
use super::{import_staging::ImportJob, media_import::Report};
use crate::{
    domain::{
        ids::{CardId, MediaId},
        model::Media,
    },
    storage::{card::MediaPayload, transaction::checked_path},
};
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    sync::Arc,
};
#[derive(Default)]
pub struct MediaState {
    pub items: Vec<Media>,
    pub cover: Option<MediaId>,
    pub payloads: HashMap<MediaId, MediaPayload>,
    pub posters: HashMap<MediaId, iced::widget::image::Handle>,
    pub poster_bytes: HashMap<MediaId, Vec<u8>>,
    pub jobs: Vec<Arc<ImportJob>>,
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
            self.payloads.insert(
                id,
                MediaPayload::File {
                    source: attachment.source.path,
                    sha256: attachment.source.sha256,
                    bytes: attachment.source.bytes,
                },
            );
            if let Some(poster) = attachment.poster {
                self.posters
                    .insert(id, iced::widget::image::Handle::from_bytes(poster.clone()));
                self.poster_bytes.insert(id, poster);
            }
            self.items.push(attachment.media);
        }
        if self.cover.is_none() {
            self.cover = self.items.first().map(|m| m.id);
        }
        report.failures
    }
    pub fn remove(&mut self, id: MediaId) {
        self.items.retain(|m| m.id != id);
        self.payloads.remove(&id);
        self.posters.remove(&id);
        self.poster_bytes.remove(&id);
        if self.cover == Some(id) {
            self.cover = self.items.first().map(|m| m.id);
        }
    }
}
pub fn cache_posters(
    root: &Path,
    card: CardId,
    posters: &HashMap<MediaId, Vec<u8>>,
) -> Result<(), String> {
    if posters.is_empty() {
        return Ok(());
    }
    let directory = checked_path(root, &format!("{card}/previews")).map_err(|e| e.to_string())?;
    fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    for (id, bytes) in posters {
        let target =
            checked_path(root, &format!("{card}/previews/{id}.png")).map_err(|e| e.to_string())?;
        let temporary = directory.join(format!(".preview-{}.tmp", uuid::Uuid::new_v4()));
        let result = (|| -> std::io::Result<()> {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            fs::rename(&temporary, &target)?;
            std::fs::File::open(&directory)?.sync_all()
        })();
        if let Err(error) = result {
            let _ = fs::remove_file(temporary);
            return Err(error.to_string());
        }
    }
    Ok(())
}
