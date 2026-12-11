//! Durable upper bound, independent of card and trash deletion.
use super::{
    library::Library,
    transaction::{self, Result, WriteFile, checked_path},
};
use crate::domain::{
    ids::{CardId, CardNumber, LibraryId},
    model::{CardManifest, LibraryManifest, SCHEMA, schema},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs};
const RESERVATIONS: &str = ".dreamlist/reservations.json";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reservations {
    version: u32,
    library_id: LibraryId,
    next_number: CardNumber,
}
impl Library {
    /// Reserve before first save. An unused number is an intentional gap.
    pub fn reserve_number(&mut self) -> Result<CardNumber> {
        self.reserve_number_with_hook(|_| {})
    }
    /// Fault-injection hook; production callers use reserve_number.
    #[doc(hidden)]
    pub fn reserve_number_with_hook(&mut self, hook: impl FnMut(&str)) -> Result<CardNumber> {
        self.reserve_numbers(1, hook)
    }
    pub(super) fn reserve_numbers(
        &mut self,
        count: u64,
        hook: impl FnMut(&str),
    ) -> Result<CardNumber> {
        // Finish a failed prior operation before computing the next bound.
        transaction::recover(self.root(), |_| {})?;
        self.ensure_readable()?;
        let manifest_bytes = fs::read(checked_path(self.root(), "library.json")?)?;
        let mut manifest: LibraryManifest = serde_json::from_slice(&manifest_bytes)?;
        manifest.validate()?;
        if manifest.id != self.manifest().id {
            return Err("Библиотека заменена извне".into());
        }
        let mut next = manifest
            .next_number
            .get()
            .max(self.manifest().next_number.get());
        let reservation_path = checked_path(self.root(), RESERVATIONS)?;
        let reservation_bytes = match fs::read(&reservation_path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        if let Some(bytes) = reservation_bytes.as_ref() {
            let reservations: Reservations = serde_json::from_slice(bytes)?;
            schema(reservations.version)?;
            if reservations.library_id != manifest.id {
                return Err("Журнал номеров другой библиотеки".into());
            }
            next = next.max(reservations.next_number.get());
        }
        let mut ids = HashSet::new();
        let mut numbers = HashSet::new();
        for prefix in ["", ".dreamlist/trash"] {
            let folder = if prefix.is_empty() {
                super::layout::notes(self.root())?
            } else {
                checked_path(self.root(), prefix)?
            };
            if !folder.exists() {
                continue;
            }
            for entry in fs::read_dir(folder)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if prefix.is_empty() && (name == ".dreamlist" || name == "library.json") {
                    continue;
                }
                if !entry.file_type()?.is_dir() && !entry.file_type()?.is_symlink() {
                    continue;
                }
                let id: CardId = name
                    .parse()
                    .map_err(|_| "Неизвестная папка; нумерация требует диагностики библиотеки")?;
                let relative = if prefix.is_empty() {
                    format!("{name}/card.json")
                } else {
                    format!("{prefix}/{name}/card.json")
                };
                let card: CardManifest =
                    serde_json::from_slice(&fs::read(checked_path(self.root(), &relative)?)?)?;
                card.validate()?;
                if id != card.id || !ids.insert(card.id) || !numbers.insert(card.number) {
                    return Err(
                        "Конфликт ID или номера карточки; автоматическая перенумерация запрещена"
                            .into(),
                    );
                }
                next = next.max(card.number.get().checked_add(1).ok_or("Номера исчерпаны")?);
            }
        }
        let number = CardNumber::new(next).ok_or("Неверная граница номеров")?;
        manifest.next_number =
            CardNumber::new(next.checked_add(count).ok_or("Номера исчерпаны")?).unwrap();
        let reservations = Reservations {
            version: SCHEMA,
            library_id: manifest.id,
            next_number: manifest.next_number,
        };
        // Detect a change made while scanning rather than overwriting it.
        if fs::read(checked_path(self.root(), "library.json")?)? != manifest_bytes {
            return Err("Счётчик изменён извне во время резервирования".into());
        }
        let current_reservations = match fs::read(checked_path(self.root(), RESERVATIONS)?) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        if current_reservations != reservation_bytes {
            return Err("Журнал номеров изменён извне во время резервирования".into());
        }
        transaction::commit(
            self.root(),
            vec![
                WriteFile {
                    path: "library.json".into(),
                    bytes: serde_json::to_vec_pretty(&manifest)?,
                },
                WriteFile {
                    path: RESERVATIONS.into(),
                    bytes: serde_json::to_vec_pretty(&reservations)?,
                },
            ],
            hook,
        )?;
        self.manifest = manifest;
        Ok(number)
    }
}
