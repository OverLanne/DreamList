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
        if base.library != self.manifest().id {
            return Err("Снимок принадлежит другой библиотеке".into());
        }
        let current = self.card_bytes(base.card.manifest.id)?;
        if current.each_ref().map(|b| hash(b)) != base.fingerprints {
            return Err("Карточка изменена извне; сохранение поверх новых данных запрещено".into());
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
