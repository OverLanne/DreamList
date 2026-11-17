//! File-backed card snapshots, including the human-readable text copy.
use super::{
    library::Library,
    transaction::{Result, checked_path, hash},
};
use crate::domain::{
    ids::{CardId, LibraryId},
    model::SavedCard,
};
use std::fs;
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
        self.ensure_readable()?;
        let bytes = self.card_bytes(id)?;
        let card = SavedCard {
            manifest: serde_json::from_slice(&bytes[0])?,
            description: serde_json::from_slice(&bytes[1])?,
            note: String::from_utf8(bytes[3].clone())?,
        };
        card.validate()?;
        if card.manifest.id != id {
            return Err("ID карточки не совпадает с именем папки".into());
        }
        if std::str::from_utf8(&bytes[2])? != card.description.plain() {
            return Err("description.txt отличается от форматированного описания; требуется разрешить конфликт".into());
        }
        // Recheck after parsing: do not publish a snapshot already changed on disk.
        let fingerprints = bytes.each_ref().map(|b| hash(b));
        if self.card_bytes(id)?.each_ref().map(|b| hash(b)) != fingerprints {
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
        self.ensure_readable()?;
        if base.library != self.manifest().id {
            return Err("Снимок принадлежит другой библиотеке".into());
        }
        let current = self.card_bytes(base.card.manifest.id)?;
        if current.each_ref().map(|b| hash(b)) != base.fingerprints {
            return Err("Карточка изменена извне; сохранение поверх новых данных запрещено".into());
        }
        Ok(())
    }
    fn ensure_readable(&self) -> Result<()> {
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
    fn card_bytes(&self, id: CardId) -> Result<[Vec<u8>; 4]> {
        let mut bytes: [Vec<u8>; 4] = Default::default();
        for (index, name) in FILES.iter().enumerate() {
            bytes[index] = fs::read(checked_path(self.root(), &format!("{id}/{name}"))?)?;
        }
        Ok(bytes)
    }
}

/// A successful file commit stays successful even if later cleanup needs retry.
#[derive(Debug)]
pub struct SaveOutcome {
    pub snapshot: LoadedCard,
    pub cleanup_pending: bool,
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
        for media in &card.manifest.media {
            if !checked_path(self.root(), &format!("{}/{}", draft.id, media.path))?.is_file() {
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
        expected.insert(".dreamlist/catalog.json".into(), Some(hash(&catalog_bytes)));
        let outcome = transaction::commit_checked(self.root(), files, &expected, hook)?;
        self.catalog = catalog;
        // No fallible read after COMMITTED: a cleanup/read/index failure must
        // never tell the editor that an already committed edit was not saved.
        Ok(SaveOutcome {
            snapshot: LoadedCard {
                card,
                library: self.manifest().id,
                fingerprints,
            },
            cleanup_pending: outcome.cleanup_pending,
        })
    }
}
