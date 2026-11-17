//! Open on a worker thread; retain the exclusive library lock for the UI session.
use crate::{
    domain::model::{SavedCard, Tab},
    storage::{library::Library, settings::SettingsStore},
};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
#[derive(Clone)]
pub struct Session {
    pub library: Arc<Mutex<Library>>,
    pub cards: Vec<SavedCard>,
    pub tabs: Vec<Tab>,
    pub reduce_motion: bool,
    pub diagnostics: Vec<String>,
}
impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("cards", &self.cards.len())
            .finish_non_exhaustive()
    }
}
impl Session {
    pub fn from_settings(directory: &Path) -> Result<Option<Self>, String> {
        let store = SettingsStore::open(directory).map_err(|e| e.to_string())?;
        let settings = store.load().map_err(|e| e.to_string())?;
        let Some(path) = settings.library_path else {
            return Ok(None);
        };
        let library = Library::open(&path).map_err(|e| e.to_string())?;
        let ids = library.indexed_card_ids().map_err(|e| e.to_string())?;
        let cards = ids
            .into_iter()
            .map(|id| {
                library
                    .read_card(id)
                    .map(|c| c.card().clone())
                    .map_err(|e| e.to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let tabs = library.catalog().tabs.clone();
        let diagnostics = library
            .diagnostics
            .iter()
            .map(|d| format!("{}: {}", d.path, d.reason))
            .collect();
        Ok(Some(Self {
            library: Arc::new(Mutex::new(library)),
            cards,
            tabs,
            reduce_motion: settings.reduce_motion,
            diagnostics,
        }))
    }
}
