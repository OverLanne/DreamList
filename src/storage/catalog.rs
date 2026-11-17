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
