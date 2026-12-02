//! File-backed card snapshots, including the human-readable text copy.
use super::{
    library::Library,
    transaction::{Result, checked_path, hash},
};
use crate::domain::{
    ids::{CardId, LibraryId},
    model::{CardManifest, Media, SavedCard},
};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
};
#[derive(Debug, Clone)]
pub enum MediaPayload {
    Bytes(Vec<u8>),
    File {
        source: std::path::PathBuf,
        sha256: String,
        bytes: u64,
        preview: Option<Vec<u8>>,
    },
}
impl MediaPayload {
    fn is_empty(&self) -> bool {
        match self {
            Self::Bytes(bytes) => bytes.is_empty(),
            Self::File { bytes, .. } => *bytes == 0,
        }
    }
    fn enqueue(
        &self,
        card: CardId,
        item: &Media,
        files: &mut Vec<super::transaction::WriteFile>,
        sources: &mut Vec<super::transaction::SourceFile>,
        expected: &mut HashMap<String, Option<String>>,
    ) {
        let path = format!("{card}/{}", item.path);
        expected.insert(path.clone(), None);
        match self {
            Self::Bytes(bytes) => files.push(super::transaction::WriteFile {
                path,
                bytes: bytes.clone(),
            }),
            Self::File {
                source,
                sha256,
                preview,
                ..
            } => {
                sources.push(super::transaction::SourceFile {
                    path,
                    source: source.clone(),
                    expected_hash: sha256.clone(),
                });
                if let Some(bytes) = preview {
                    let extension =
                        if matches!(image::guess_format(bytes), Ok(image::ImageFormat::WebP)) {
                            "webp"
                        } else {
                            "png"
                        };
                    let path = format!("{card}/previews/{}.{extension}", item.id);
                    expected.insert(path.clone(), None);
                    files.push(super::transaction::WriteFile {
                        path,
                        bytes: bytes.clone(),
                    });
                }
            }
        }
    }
}
pub(crate) type SaveChanges<'a> = (&'a BTreeMap<CardId, bool>, &'a super::media_quality::Edits);
const FILES: [&str; 4] = [
    "card.json",
    "description.json",
    "description.txt",
    "note.txt",
];
#[derive(Debug)]
pub struct LoadedCard {
    card: SavedCard,
    library: LibraryId,
    fingerprints: [String; 4],
}
impl LoadedCard {
    pub fn card(&self) -> &SavedCard {
        &self.card
    }
}
impl Library {
    pub fn read_card(&self, id: CardId) -> Result<LoadedCard> {
        self.read_card_at(id, &id.to_string())
    }
    pub(super) fn read_card_at(&self, id: CardId, folder: &str) -> Result<LoadedCard> {
        self.ensure_readable()?;
        let bytes = self.card_bytes_at(folder)?;
        let mut card = SavedCard {
            manifest: serde_json::from_slice(&bytes[0])?,
            description: serde_json::from_slice(&bytes[1])?,
            note: String::from_utf8(bytes[3].clone())?,
        };
        card.manifest
            .tags
            .retain(|id| !self.catalog().deleted_tags.contains(id));
        card.manifest
            .tabs
            .retain(|id| !self.catalog().deleted_tabs.contains(id));
        card.validate()?;
        if card.manifest.id != id {
            return Err("ID карточки не совпадает с именем папки".into());
        }
        if std::str::from_utf8(&bytes[2])? != card.description.plain() {
            return Err("description.txt отличается от форматированного описания; требуется разрешить конфликт".into());
        }
        // Recheck after parsing: do not publish a snapshot already changed on disk.
        let fingerprints = bytes.each_ref().map(|b| hash(b));
        if self.card_bytes_at(folder)?.each_ref().map(|b| hash(b)) != fingerprints {
            return Err("Файлы карточки изменились во время чтения".into());
        }
        Ok(LoadedCard {
            card,
            library: self.manifest().id,
            fingerprints,
        })
    }
    /// Must be repeated immediately before committing an edit. All four files
    /// matter: an external note/TXT edit does not necessarily change revision.
    pub fn check_unchanged(&self, base: &LoadedCard) -> Result<()> {
        self.check_unchanged_at(base, &base.card.manifest.id.to_string())
    }
    pub(super) fn check_unchanged_at(&self, base: &LoadedCard, folder: &str) -> Result<()> {
        self.ensure_readable()?;
        if base.library != self.manifest().id {
            return Err("Снимок принадлежит другой библиотеке".into());
        }
        let current = self.card_bytes_at(folder)?;
        if current.each_ref().map(|b| hash(b)) != base.fingerprints {
            return Err("Карточка изменена извне; сохранение поверх новых данных запрещено".into());
        }
        Ok(())
    }
    pub(super) fn ensure_readable(&self) -> Result<()> {
        if super::trash::pending(self.root())? {
            return Err(
                "Незавершённая операция корзины: откройте библиотеку для восстановления".into(),
            );
        }
        let staging = checked_path(self.root(), ".dreamlist/staging")?;
        if staging.exists() {
            for entry in fs::read_dir(staging)? {
                if !entry?.file_name().to_string_lossy().starts_with("done-") {
                    return Err(
                        "Незавершённая транзакция: перед чтением требуется восстановление".into(),
                    );
                }
            }
        }
        Ok(())
    }
    fn card_bytes_at(&self, folder: &str) -> Result<[Vec<u8>; 4]> {
        let mut bytes: [Vec<u8>; 4] = Default::default();
        for (index, name) in FILES.iter().enumerate() {
            bytes[index] = fs::read(checked_path(self.root(), &format!("{folder}/{name}"))?)?;
        }
        Ok(bytes)
    }
}

/// A successful file commit stays successful even if later cleanup needs retry.
#[derive(Debug)]
pub struct SaveOutcome {
    pub snapshot: LoadedCard,
    pub(crate) updated_links: Vec<CardManifest>,
    pub cleanup_pending: bool,
    pub index_error: Option<String>,
}
impl Library {
    pub fn save_edit(
        &mut self,
        base: &LoadedCard,
        draft: &crate::domain::model::DraftCard,
        new_tags: &[crate::domain::model::Tag],
    ) -> Result<SaveOutcome> {
        self.save_edit_with_hook(base, draft, new_tags, |_| {})
    }
    #[doc(hidden)]
    pub fn save_edit_with_hook(
        &mut self,
        base: &LoadedCard,
        draft: &crate::domain::model::DraftCard,
        new_tags: &[crate::domain::model::Tag],
        hook: impl FnMut(&str),
    ) -> Result<SaveOutcome> {
        self.save_edit_media_with_hook(
            base,
            draft,
            new_tags,
            &std::collections::HashMap::new(),
            hook,
        )
    }
    pub fn save_edit_media(
        &mut self,
        base: &LoadedCard,
        draft: &crate::domain::model::DraftCard,
        new_tags: &[crate::domain::model::Tag],
        media: &std::collections::HashMap<crate::domain::ids::MediaId, Vec<u8>>,
    ) -> Result<SaveOutcome> {
        self.save_edit_media_with_hook(base, draft, new_tags, media, |_| {})
    }
    #[doc(hidden)]
    pub fn save_edit_media_with_hook(
        &mut self,
        base: &LoadedCard,
        draft: &crate::domain::model::DraftCard,
        new_tags: &[crate::domain::model::Tag],
        media: &std::collections::HashMap<crate::domain::ids::MediaId, Vec<u8>>,
        hook: impl FnMut(&str),
    ) -> Result<SaveOutcome> {
        let media = media
            .iter()
            .map(|(id, bytes)| (*id, MediaPayload::Bytes(bytes.clone())))
            .collect();
        self.save_edit_payloads_with_hook(
            base,
            draft,
            new_tags,
            &media,
            (&BTreeMap::new(), &BTreeMap::new()),
            hook,
        )
    }
    pub fn save_edit_payloads(
        &mut self,
        base: &LoadedCard,
        draft: &crate::domain::model::DraftCard,
        new_tags: &[crate::domain::model::Tag],
        media: &std::collections::HashMap<crate::domain::ids::MediaId, MediaPayload>,
    ) -> Result<SaveOutcome> {
        self.save_edit_payloads_with_quality(
            base,
            draft,
            new_tags,
            media,
            (&BTreeMap::new(), &BTreeMap::new()),
        )
    }
    pub(crate) fn save_edit_payloads_with_quality(
        &mut self,
        base: &LoadedCard,
        draft: &crate::domain::model::DraftCard,
        new_tags: &[crate::domain::model::Tag],
        media: &std::collections::HashMap<crate::domain::ids::MediaId, MediaPayload>,
        changes: SaveChanges<'_>,
    ) -> Result<SaveOutcome> {
        self.save_edit_payloads_with_hook(base, draft, new_tags, media, changes, |_| {})
    }
    fn save_edit_payloads_with_hook(
        &mut self,
        base: &LoadedCard,
        draft: &crate::domain::model::DraftCard,
        new_tags: &[crate::domain::model::Tag],
        media: &std::collections::HashMap<crate::domain::ids::MediaId, MediaPayload>,
        changes: SaveChanges<'_>,
        hook: impl FnMut(&str),
    ) -> Result<SaveOutcome> {
        let (incoming, quality) = changes;
        let mut sources = vec![];
        use super::transaction::{self, WriteFile};
        use crate::domain::model::{Catalog, normalized_title};
        transaction::recover(self.root(), |_| {})?;
        self.check_unchanged(base)?;
        if draft.id != base.card.manifest.id {
            return Err("Нельзя изменить ID существующей карточки".into());
        }
        let catalog_path = checked_path(self.root(), ".dreamlist/catalog.json")?;
        let catalog_bytes = fs::read(&catalog_path)?;
        let mut catalog: Catalog = serde_json::from_slice(&catalog_bytes)?;
        catalog.validate()?;
        if catalog != *self.catalog() {
            return Err("Справочник изменён извне; требуется повторное открытие".into());
        }
        if !new_tags.is_empty() {
            catalog.tags.extend_from_slice(new_tags);
            catalog.revision = catalog
                .revision
                .next()
                .ok_or("Ревизии справочника исчерпаны")?;
            catalog.validate()?;
        }
        let mut card = base.card.clone();
        let m = &mut card.manifest;
        m.revision = m.revision.next().ok_or("Ревизии карточки исчерпаны")?;
        m.updated_at = chrono::Utc::now().max(m.updated_at);
        m.title = normalized_title(draft.title.as_deref());
        m.dream_at = draft.dream_at;
        m.tags.clone_from(&draft.tags);
        m.tabs.clone_from(&draft.tabs);
        m.outgoing.clone_from(&draft.outgoing);
        m.media.clone_from(&draft.media);
        m.cover = draft.cover;
        card.description = draft.description.clone();
        card.description.normalize();
        card.note.clone_from(&draft.note);
        card.validate()?;
        card.manifest.validate_assignments(&catalog)?;
        for (id, bytes) in media {
            if bytes.is_empty()
                || base.card.manifest.media.iter().any(|m| m.id == *id)
                || !card.manifest.media.iter().any(|m| m.id == *id)
            {
                return Err("Подготовленное медиа не является новым вложением карточки".into());
            }
        }
        for item in &card.manifest.media {
            let path = checked_path(self.root(), &format!("{}/{}", draft.id, item.path))?;
            if media.contains_key(&item.id) {
                if path.exists() {
                    return Err("Оригинал медиа уже существует; перезапись запрещена".into());
                }
            } else if !path.is_file() {
                return Err("Файл вложения отсутствует; сохранение не выполнено".into());
            }
        }
        let bytes = [
            serde_json::to_vec_pretty(&card.manifest)?,
            serde_json::to_vec_pretty(&card.description)?,
            card.description.plain().into_bytes(),
            card.note.as_bytes().to_vec(),
        ];
        let fingerprints = bytes.each_ref().map(|b| hash(b));
        let mut files: Vec<_> = FILES
            .iter()
            .zip(bytes)
            .map(|(name, bytes)| WriteFile {
                path: format!("{}/{name}", draft.id),
                bytes,
            })
            .collect();
        if !new_tags.is_empty() {
            files.push(WriteFile {
                path: ".dreamlist/catalog.json".into(),
                bytes: serde_json::to_vec_pretty(&catalog)?,
            });
        }
        self.check_unchanged(base)?;
        if fs::read(&catalog_path)? != catalog_bytes {
            return Err("Справочник изменён во время подготовки сохранения".into());
        }
        let mut expected: std::collections::HashMap<_, _> = FILES
            .iter()
            .zip(&base.fingerprints)
            .map(|(name, fingerprint)| (format!("{}/{name}", draft.id), Some(fingerprint.clone())))
            .collect();
        for item in &card.manifest.media {
            if let Some(bytes) = media.get(&item.id) {
                bytes.enqueue(draft.id, item, &mut files, &mut sources, &mut expected);
            }
        }
        let removed: Vec<_> = base
            .card
            .manifest
            .media
            .iter()
            .filter(|old| !card.manifest.media.iter().any(|item| item.id == old.id))
            .cloned()
            .collect();
        if let Some((cleanup, fingerprint)) =
            super::media_cleanup::prepare(self.root(), draft.id, &removed, &HashMap::new())?
        {
            expected.insert(cleanup.path.clone(), fingerprint);
            files.push(cleanup);
        }
        expected.insert(".dreamlist/catalog.json".into(), Some(hash(&catalog_bytes)));
        let updated_links =
            self.stage_incoming_links(draft.id, incoming, &mut files, &mut expected)?;
        if !quality.is_empty() {
            super::media_quality::Policies::load(self.root())?.stage(
                draft.id,
                quality.clone(),
                &mut files,
                &mut expected,
            )?;
        }
        let outcome =
            transaction::commit_with_sources(self.root(), files, sources, &expected, hook)?;
        let media_cleanup_pending =
            !outcome.cleanup_pending && super::media_cleanup::run(self.root(), draft.id).is_err();
        self.catalog = catalog;
        let index_error = self.index_saved_links(&card.manifest, &updated_links);
        // No fallible read after COMMITTED: a cleanup/read/index failure must
        // never tell the editor that an already committed edit was not saved.
        self.index_error.clone_from(&index_error);
        Ok(SaveOutcome {
            snapshot: LoadedCard {
                card,
                library: self.manifest().id,
                fingerprints,
            },
            updated_links,
            cleanup_pending: outcome.cleanup_pending || media_cleanup_pending,
            index_error,
        })
    }
}

impl Library {
    pub fn save_new(
        &mut self,
        draft: &crate::domain::model::DraftCard,
        new_tags: &[crate::domain::model::Tag],
        media: &std::collections::HashMap<crate::domain::ids::MediaId, Vec<u8>>,
    ) -> Result<SaveOutcome> {
        self.save_new_with_hook(draft, new_tags, media, |_| {})
    }
    #[doc(hidden)]
    pub fn save_new_with_hook(
        &mut self,
        draft: &crate::domain::model::DraftCard,
        new_tags: &[crate::domain::model::Tag],
        media: &std::collections::HashMap<crate::domain::ids::MediaId, Vec<u8>>,
        hook: impl FnMut(&str),
    ) -> Result<SaveOutcome> {
        let media = media
            .iter()
            .map(|(id, bytes)| (*id, MediaPayload::Bytes(bytes.clone())))
            .collect();
        self.save_new_payloads_with_hook(
            draft,
            new_tags,
            &media,
            (&BTreeMap::new(), &BTreeMap::new()),
            hook,
        )
    }
    pub fn save_new_payloads(
        &mut self,
        draft: &crate::domain::model::DraftCard,
        new_tags: &[crate::domain::model::Tag],
        media: &std::collections::HashMap<crate::domain::ids::MediaId, MediaPayload>,
    ) -> Result<SaveOutcome> {
        self.save_new_payloads_with_quality(
            draft,
            new_tags,
            media,
            (&BTreeMap::new(), &BTreeMap::new()),
        )
    }
    pub(crate) fn save_new_payloads_with_quality(
        &mut self,
        draft: &crate::domain::model::DraftCard,
        new_tags: &[crate::domain::model::Tag],
        media: &std::collections::HashMap<crate::domain::ids::MediaId, MediaPayload>,
        changes: SaveChanges<'_>,
    ) -> Result<SaveOutcome> {
        self.save_new_payloads_with_hook(draft, new_tags, media, changes, |_| {})
    }
    fn save_new_payloads_with_hook(
        &mut self,
        draft: &crate::domain::model::DraftCard,
        new_tags: &[crate::domain::model::Tag],
        media: &std::collections::HashMap<crate::domain::ids::MediaId, MediaPayload>,
        changes: SaveChanges<'_>,
        hook: impl FnMut(&str),
    ) -> Result<SaveOutcome> {
        let (incoming, quality) = changes;
        let mut sources = vec![];
        use super::transaction::{self, WriteFile};
        use crate::domain::{
            ids::{CardNumber, Revision},
            model::{CardManifest, Catalog, SCHEMA, normalized_title},
        };
        transaction::recover(self.root(), |_| {})?;
        if checked_path(self.root(), &draft.id.to_string())?.exists() {
            return Err("Карточка с этим ID уже существует".into());
        }
        let catalog_bytes = fs::read(checked_path(self.root(), ".dreamlist/catalog.json")?)?;
        let mut catalog: Catalog = serde_json::from_slice(&catalog_bytes)?;
        if catalog != *self.catalog() {
            return Err("Справочник изменён извне".into());
        }
        if !new_tags.is_empty() {
            catalog.tags.extend_from_slice(new_tags);
            catalog.revision = catalog.revision.next().ok_or("Ревизии исчерпаны")?;
        }
        catalog.validate()?;
        let now = chrono::Utc::now();
        let mut card = SavedCard {
            manifest: CardManifest {
                version: SCHEMA,
                id: draft.id,
                number: CardNumber::new(1).unwrap(),
                revision: Revision::first(),
                title: normalized_title(draft.title.as_deref()),
                dream_at: draft.dream_at,
                created_at: now,
                updated_at: now,
                tags: draft.tags.clone(),
                tabs: draft.tabs.clone(),
                outgoing: draft.outgoing.clone(),
                media: draft.media.clone(),
                cover: draft.cover,
            },
            description: draft.description.clone(),
            note: draft.note.clone(),
        };
        card.description.normalize();
        card.validate()?;
        card.manifest.validate_assignments(&catalog)?;
        if media.len() != card.manifest.media.len()
            || card
                .manifest
                .media
                .iter()
                .any(|m| media.get(&m.id).is_none_or(MediaPayload::is_empty))
        {
            return Err("Подготовленные вложения не соответствуют карточке".into());
        }
        card.manifest.number = self.reserve_number()?;
        let bytes = [
            serde_json::to_vec_pretty(&card.manifest)?,
            serde_json::to_vec_pretty(&card.description)?,
            card.description.plain().into_bytes(),
            card.note.as_bytes().to_vec(),
        ];
        let fingerprints = bytes.each_ref().map(|b| hash(b));
        let mut files: Vec<_> = FILES
            .iter()
            .zip(bytes)
            .map(|(name, bytes)| WriteFile {
                path: format!("{}/{name}", draft.id),
                bytes,
            })
            .collect();
        let mut expected = std::collections::HashMap::new();
        for item in &card.manifest.media {
            media[&item.id].enqueue(draft.id, item, &mut files, &mut sources, &mut expected);
        }
        expected.insert(".dreamlist/catalog.json".into(), Some(hash(&catalog_bytes)));
        if !new_tags.is_empty() {
            files.push(WriteFile {
                path: ".dreamlist/catalog.json".into(),
                bytes: serde_json::to_vec_pretty(&catalog)?,
            });
        }
        if fs::read(checked_path(self.root(), ".dreamlist/catalog.json")?)? != catalog_bytes {
            return Err("Справочник изменён во время сохранения".into());
        }
        let updated_links =
            self.stage_incoming_links(draft.id, incoming, &mut files, &mut expected)?;
        if !quality.is_empty() {
            super::media_quality::Policies::load(self.root())?.stage(
                draft.id,
                quality.clone(),
                &mut files,
                &mut expected,
            )?;
        }
        let outcome = transaction::commit_new_card_with_sources(
            self.root(),
            &draft.id.to_string(),
            files,
            sources,
            &expected,
            hook,
        )?;
        self.catalog = catalog;
        let index_error = self.index_saved_links(&card.manifest, &updated_links);
        self.index_error.clone_from(&index_error);
        Ok(SaveOutcome {
            snapshot: LoadedCard {
                card,
                library: self.manifest().id,
                fingerprints,
            },
            updated_links,
            cleanup_pending: outcome.cleanup_pending,
            index_error,
        })
    }
}

impl Library {
    fn stage_incoming_links(
        &self,
        target: CardId,
        incoming: &BTreeMap<CardId, bool>,
        files: &mut Vec<super::transaction::WriteFile>,
        expected: &mut std::collections::HashMap<String, Option<String>>,
    ) -> Result<Vec<CardManifest>> {
        let mut updated = Vec::new();
        for (&source, &linked) in incoming {
            if source == target {
                return Err("Карточка не может ссылаться на себя".into());
            }
            let path = format!("{source}/card.json");
            let bytes = fs::read(checked_path(self.root(), &path)?)?;
            let mut manifest: CardManifest = serde_json::from_slice(&bytes)?;
            manifest.validate()?;
            if manifest.id != source {
                return Err("ID связанной карточки не совпадает с папкой".into());
            }
            if manifest.outgoing.contains(&target) == linked {
                updated.push(manifest);
                continue;
            }
            if linked {
                manifest.outgoing.push(target);
            } else {
                manifest.outgoing.retain(|id| *id != target);
            }
            manifest.revision = manifest
                .revision
                .next()
                .ok_or("Ревизии карточки исчерпаны")?;
            manifest.updated_at = chrono::Utc::now().max(manifest.updated_at);
            manifest.validate()?;
            expected.insert(path.clone(), Some(hash(&bytes)));
            files.push(super::transaction::WriteFile {
                path,
                bytes: serde_json::to_vec_pretty(&manifest)?,
            });
            updated.push(manifest);
        }
        Ok(updated)
    }

    fn index_saved_links(
        &mut self,
        saved: &CardManifest,
        linked: &[CardManifest],
    ) -> Option<String> {
        let mut errors = Vec::new();
        for manifest in std::iter::once(saved).chain(linked) {
            if let Err(error) = self.index_saved_card(manifest) {
                errors.push(error.to_string());
            }
        }
        (!errors.is_empty()).then(|| {
            errors.join(
                "
",
            )
        })
    }
}
