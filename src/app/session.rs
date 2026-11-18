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
    pub partial: bool,
    pub total_hint: usize,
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
        let store = SettingsStore::open(directory).map_err(|e| e.to_string())?;
        let settings = store.load().map_err(|e| e.to_string())?;
        let Some(path) = settings.library_path else {
            return Ok(None);
        };
        let library = Library::open(&path).map_err(|e| e.to_string())?;
        Self::from_library(library, settings.reduce_motion).map(Some)
    }
    pub fn boot_state(directory: &Path) -> Result<BootState, String> {
        let store = SettingsStore::open(directory).map_err(|e| e.to_string())?;
        let settings = store.load().map_err(|e| e.to_string())?;
        let session = match settings.library_path {
            None => Ok(None),
            Some(path) => Library::open_for_ui(&path)
                .map_err(|e| e.to_string())
                .and_then(|library| Self::first_page(library, settings.reduce_motion))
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
            Library::open_for_ui(path)
        }
        .map_err(|e| e.to_string())?;
        let session = if create {
            Self::from_library(library, reduce_motion)?
        } else {
            Self::first_page(library, reduce_motion)?
        };
        let mut store = SettingsStore::open(settings_dir).map_err(|e| e.to_string())?;
        store
            .save(&crate::storage::settings::Settings {
                library_path: Some(session.path.clone()),
                reduce_motion,
            })
            .map_err(|e| e.to_string())?;
        Ok(session)
    }
    fn first_page(library: Library, reduce_motion: bool) -> Result<Self, String> {
        let ids = library.indexed_card_ids().map_err(|e| e.to_string())?;
        let total_hint = ids.len();
        let mut cards = vec![];
        let mut diagnostics: Vec<_> = library
            .diagnostics
            .iter()
            .map(|d| format!("{}: {}", d.path, d.reason))
            .collect();
        for id in ids.into_iter().take(64) {
            match library.read_card(id) {
                Ok(card) => cards.push(card.card().clone()),
                Err(error) => diagnostics.push(format!("{id}: {error}")),
            }
        }
        Ok(Self {
            path: library.root().to_owned(),
            tags: library.catalog().tags.clone(),
            tabs: library.catalog().tabs.clone(),
            library: Arc::new(Mutex::new(library)),
            search_index: super::search_index::SearchIndex::new(&cards),
            cards,
            reduce_motion,
            diagnostics,
            partial: true,
            total_hint,
        })
    }
    pub fn finish_scan(mut session: Self) -> Result<Self, String> {
        let (cards, tabs, tags, diagnostics) = {
            let mut library = session
                .library
                .lock()
                .map_err(|_| "Библиотека недоступна".to_string())?;
            let report = library.retry_access().map_err(|e| e.to_string())?;
            let mut cards = vec![];
            let mut diagnostics: Vec<_> = report
                .diagnostics
                .into_iter()
                .map(|d| format!("{}: {}", d.path, d.reason))
                .collect();
            for id in library.indexed_card_ids().map_err(|e| e.to_string())? {
                match library.read_card(id) {
                    Ok(card) => cards.push(card.card().clone()),
                    Err(error) => diagnostics.push(format!("{id}: {error}")),
                }
            }
            (
                cards,
                library.catalog().tabs.clone(),
                library.catalog().tags.clone(),
                diagnostics,
            )
        };
        session.search_index = super::search_index::SearchIndex::new(&cards);
        session.total_hint = cards.len();
        session.cards = cards;
        session.tabs = tabs;
        session.tags = tags;
        session.diagnostics = diagnostics;
        session.partial = false;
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
            total_hint: cards.len(),
            partial: false,
            cards,
            tabs,
            reduce_motion,
            diagnostics,
        })
    }
}
