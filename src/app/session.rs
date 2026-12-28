//! Open on a worker thread; retain the exclusive library lock for the UI session.
use crate::{
    domain::model::{SavedCard, Tab, Tag},
    storage::{
        compatibility::{self, RestoreOffer},
        library::{Library, MigrationRequired},
        settings::SettingsStore,
    },
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
#[derive(Clone)]
pub struct Session {
    pub cinema: Result<crate::storage::cinema::Cinema, String>,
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
#[derive(Debug, Clone)]
pub enum LibraryOpen {
    Ready(Box<Session>),
    Confirm(MigrationRequired),
    Restore(RestoreOffer),
    Unconfigured,
}

impl Session {
    pub fn from_settings(directory: &Path) -> Result<Option<Self>, String> {
        let store = SettingsStore::open(directory).map_err(|e| e.to_string())?;
        let settings = store.load().map_err(|e| e.to_string())?;
        let Some(path) = settings.library_path else {
            return Ok(None);
        };
        let library = Library::open_for_ui(&path).map_err(|e| e.to_string())?;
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
            Library::create_for_ui(path)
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
    pub fn boot_with_consent(directory: &Path) -> Result<(LibraryOpen, bool), String> {
        let settings = SettingsStore::open(directory)
            .and_then(|store| store.load())
            .map_err(|e| e.to_string())?;
        Self::open_configured(directory, &settings)
    }

    pub(super) fn open_configured(
        directory: &Path,
        settings: &crate::storage::settings::Settings,
    ) -> Result<(LibraryOpen, bool), String> {
        let open = match &settings.library_path {
            Some(path) => {
                Self::open_with_consent(directory, path, false, settings.reduce_motion, None)?
            }
            None => LibraryOpen::Unconfigured,
        };
        Ok((open, settings.reduce_motion))
    }

    pub fn open_with_consent(
        settings_dir: &Path,
        path: &Path,
        create: bool,
        reduce_motion: bool,
        approved: Option<crate::domain::ids::LibraryId>,
    ) -> Result<LibraryOpen, String> {
        if create {
            return Self::connect(settings_dir, path, true, reduce_motion)
                .map(|s| LibraryOpen::Ready(Box::new(s)));
        }
        if let Some(offer) = compatibility::recovery_offer(path).map_err(|e| e.to_string())? {
            return Ok(LibraryOpen::Restore(offer));
        }
        let library = match Library::open_with_migration_consent(path, approved) {
            Ok(library) => library,
            Err(error) => {
                return match error.downcast::<MigrationRequired>() {
                    Ok(request) => Ok(LibraryOpen::Confirm(*request)),
                    Err(error) => Err(error.to_string()),
                };
            }
        };
        let session = Self::first_page(library, reduce_motion)?;
        SettingsStore::open(settings_dir)
            .and_then(|mut store| {
                store.save(&crate::storage::settings::Settings {
                    library_path: Some(session.path.clone()),
                    reduce_motion,
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(LibraryOpen::Ready(Box::new(session)))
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
            cinema: library.cinema().map_err(|e| e.to_string()),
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
    pub fn finish_scan(session: Self) -> Result<Self, String> {
        Self::read_indexed(session, true)
    }
    pub(super) fn read_indexed(mut session: Self, recover: bool) -> Result<Self, String> {
        let (cards, tabs, tags, diagnostics) = {
            let mut library = session
                .library
                .lock()
                .map_err(|_| "Библиотека недоступна".to_string())?;
            let diagnostics = if recover || library.index_error.is_some() {
                library
                    .retry_access()
                    .map_err(|e| e.to_string())?
                    .diagnostics
            } else {
                library.diagnostics.clone()
            };
            let mut cards = vec![];
            let mut diagnostics: Vec<_> = diagnostics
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
        let shared = Arc::new(Mutex::new(library));
        let guard = shared.lock().map_err(|e| e.to_string())?;
        Self::snapshot(&guard, shared.clone(), reduce_motion)
    }
    pub(crate) fn snapshot(
        library: &Library,
        shared: Arc<Mutex<Library>>,
        reduce_motion: bool,
    ) -> Result<Self, String> {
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
            cinema: library.cinema().map_err(|e| e.to_string()),
            path: library.root().to_path_buf(),
            tags: library.catalog().tags.clone(),
            library: shared,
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
