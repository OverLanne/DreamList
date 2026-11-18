//! Open on a worker thread; retain the exclusive library lock for the UI session.
use crate::{
    domain::model::{SavedCard, Tab, Tag},
    storage::{library::Library, settings::SettingsStore},
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
#[derive(Clone)]
pub struct Session {
    pub library: Arc<Mutex<Library>>,
    pub cards: Vec<SavedCard>,
    pub search_index: super::search_index::SearchIndex,
    pub path: PathBuf,
    pub tags: Vec<Tag>,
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
#[derive(Debug, Clone)]
pub struct BootState {
    pub reduce_motion: bool,
    pub session: Result<Option<Session>, String>,
}
impl Session {
    pub fn from_settings(directory: &Path) -> Result<Option<Self>, String> {
        Self::boot_state(directory)?.session
    }
    pub fn boot_state(directory: &Path) -> Result<BootState, String> {
        let store = SettingsStore::open(directory).map_err(|e| e.to_string())?;
        let settings = store.load().map_err(|e| e.to_string())?;
        let session = match settings.library_path {
            None => Ok(None),
            Some(path) => Library::open(&path)
                .map_err(|e| e.to_string())
                .and_then(|library| Self::from_library(library, settings.reduce_motion))
                .map(Some),
        };
        Ok(BootState {
            reduce_motion: settings.reduce_motion,
            session,
        })
    }
    pub fn connect(
        settings_dir: &Path,
        path: &Path,
        create: bool,
        reduce_motion: bool,
    ) -> Result<Self, String> {
        let library = if create {
            Library::create(path)
        } else {
            Library::open(path)
        }
        .map_err(|e| e.to_string())?;
        let session = Self::from_library(library, reduce_motion)?;
        let mut store = SettingsStore::open(settings_dir).map_err(|e| e.to_string())?;
        store
            .save(&crate::storage::settings::Settings {
                library_path: Some(session.path.clone()),
                reduce_motion,
            })
            .map_err(|e| e.to_string())?;
        Ok(session)
    }
    fn from_library(library: Library, reduce_motion: bool) -> Result<Self, String> {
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
        Ok(Self {
            path: library.root().to_path_buf(),
            tags: library.catalog().tags.clone(),
            library: Arc::new(Mutex::new(library)),
            search_index: super::search_index::SearchIndex::new(&cards),
            cards,
            tabs,
            reduce_motion,
            diagnostics,
        })
    }
}
