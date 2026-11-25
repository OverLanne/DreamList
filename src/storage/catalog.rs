use super::{
    library::Library,
    transaction::{self, Result, WriteFile, checked_path, hash},
};
use crate::domain::model::Catalog;
use std::{collections::HashMap, fs};
#[derive(Debug)]
pub struct CatalogOutcome {
    pub cleanup_pending: bool,
    pub index_error: Option<String>,
}
impl Library {
    /// Add, rename and reorder catalog entries. Deletion uses the dedicated
    /// tombstone migration in the organization service, not a blind replacement.
    pub fn save_catalog(&mut self, base: &Catalog, mut next: Catalog) -> Result<CatalogOutcome> {
        transaction::recover(self.root(), |_| {})?;
        self.ensure_readable()?;
        let path = checked_path(self.root(), ".dreamlist/catalog.json")?;
        let bytes = fs::read(path)?;
        let current: Catalog = serde_json::from_slice(&bytes)?;
        if current != *base || current != *self.catalog() {
            return Err("Справочник изменился; перечитайте данные".into());
        }
        if current
            .tags
            .iter()
            .any(|t| !next.tags.iter().any(|n| n.id == t.id))
            || current
                .tabs
                .iter()
                .any(|t| !next.tabs.iter().any(|n| n.id == t.id))
            || current.deleted_tags != next.deleted_tags
            || current.deleted_tabs != next.deleted_tabs
        {
            return Err("Удаление справочника требует операции снятия назначений".into());
        }
        next.revision = current.revision.next().ok_or("Ревизии исчерпаны")?;
        next.validate()?;
        let expected = HashMap::from([(".dreamlist/catalog.json".into(), Some(hash(&bytes)))]);
        let outcome = transaction::commit_checked(
            self.root(),
            vec![WriteFile {
                path: ".dreamlist/catalog.json".into(),
                bytes: serde_json::to_vec_pretty(&next)?,
            }],
            &expected,
            |_| {},
        )?;
        self.catalog = next;
        let index_error = self.rebuild_index().err().map(|e| e.to_string());
        Ok(CatalogOutcome {
            cleanup_pending: outcome.cleanup_pending,
            index_error,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogEntry {
    Tag(crate::domain::ids::TagId),
    Tab(crate::domain::ids::TabId),
}
impl Library {
    /// One journal covers the tombstone and assignment removal, including trashed cards.
    pub fn delete_catalog_entry(
        &mut self,
        base: &Catalog,
        entry: CatalogEntry,
    ) -> Result<CatalogOutcome> {
        self.delete_catalog_entry_with_hook(base, entry, |_| {})
    }
    #[doc(hidden)]
    pub fn delete_catalog_entry_with_hook(
        &mut self,
        base: &Catalog,
        entry: CatalogEntry,
        hook: impl FnMut(&str),
    ) -> Result<CatalogOutcome> {
        transaction::recover(self.root(), |_| {})?;
        self.ensure_readable()?;
        let path = checked_path(self.root(), ".dreamlist/catalog.json")?;
        let bytes = fs::read(path)?;
        let current: Catalog = serde_json::from_slice(&bytes)?;
        if current != *base || current != *self.catalog() {
            return Err("Справочник изменился; перечитайте данные".into());
        }
        let mut next = current.clone();
        match entry {
            CatalogEntry::Tag(id) => {
                if !next.tags.iter().any(|tag| tag.id == id) {
                    return Err("Тег уже отсутствует".into());
                }
                next.tags.retain(|tag| tag.id != id);
                next.deleted_tags.push(id);
            }
            CatalogEntry::Tab(id) => {
                if !next.tabs.iter().any(|tab| tab.id == id) {
                    return Err("Вкладка уже отсутствует".into());
                }
                next.tabs.retain(|tab| tab.id != id);
                next.deleted_tabs.push(id);
            }
        }
        next.revision = next.revision.next().ok_or("Ревизии исчерпаны")?;
        next.validate()?;
        let mut files = vec![WriteFile {
            path: ".dreamlist/catalog.json".into(),
            bytes: serde_json::to_vec_pretty(&next)?,
        }];
        let mut expected = HashMap::from([(".dreamlist/catalog.json".into(), Some(hash(&bytes)))]);
        for prefix in ["", ".dreamlist/trash/"] {
            let folder = if prefix.is_empty() {
                super::layout::notes(self.root())?
            } else {
                checked_path(self.root(), ".dreamlist/trash")?
            };
            if !folder.exists() {
                continue;
            }
            for item in fs::read_dir(folder)? {
                let item = item?;
                let name = item.file_name().to_string_lossy().into_owned();
                let Ok(id) = name.parse::<crate::domain::ids::CardId>() else {
                    continue;
                };
                let relative = format!("{prefix}{id}");
                let loaded = self.read_card_at(id, &relative)?;
                let mut manifest = loaded.card().manifest.clone();
                let affected = match entry {
                    CatalogEntry::Tag(id) => {
                        let affected = manifest.tags.contains(&id);
                        manifest.tags.retain(|value| *value != id);
                        affected
                    }
                    CatalogEntry::Tab(id) => {
                        let affected = manifest.tabs.contains(&id);
                        manifest.tabs.retain(|value| *value != id);
                        affected
                    }
                };
                if !affected {
                    continue;
                }
                manifest.revision = manifest
                    .revision
                    .next()
                    .ok_or("Ревизии карточки исчерпаны")?;
                manifest.updated_at = chrono::Utc::now().max(manifest.updated_at);
                manifest.validate()?;
                manifest.validate_assignments(&next)?;
                let path = format!("{relative}/card.json");
                let old = fs::read(checked_path(self.root(), &path)?)?;
                self.check_unchanged_at(&loaded, &relative)?;
                expected.insert(path.clone(), Some(hash(&old)));
                files.push(WriteFile {
                    path,
                    bytes: serde_json::to_vec_pretty(&manifest)?,
                });
            }
        }
        let outcome = transaction::commit_checked(self.root(), files, &expected, hook)?;
        self.catalog = next;
        let index_error = self.rebuild_index().err().map(|error| error.to_string());
        self.index_error.clone_from(&index_error);
        Ok(CatalogOutcome {
            cleanup_pending: outcome.cleanup_pending,
            index_error,
        })
    }
}

impl Library {
    pub fn catalog_assignment_count(&self, entry: CatalogEntry) -> Result<usize> {
        let mut count = 0;
        for prefix in ["", ".dreamlist/trash/"] {
            let folder = if prefix.is_empty() {
                super::layout::notes(self.root())?
            } else {
                checked_path(self.root(), ".dreamlist/trash")?
            };
            if !folder.exists() {
                continue;
            }
            for item in fs::read_dir(folder)? {
                let item = item?;
                let Ok(id) = item
                    .file_name()
                    .to_string_lossy()
                    .parse::<crate::domain::ids::CardId>()
                else {
                    continue;
                };
                let card = self.read_card_at(id, &format!("{prefix}{id}"))?;
                if match entry {
                    CatalogEntry::Tag(id) => card.card().manifest.tags.contains(&id),
                    CatalogEntry::Tab(id) => card.card().manifest.tabs.contains(&id),
                } {
                    count += 1;
                }
            }
        }
        Ok(count)
    }
}
