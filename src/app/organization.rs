//! Explicit catalog commands; global deletion is distinct from card assignments.
use crate::{
    domain::{
        ids::TabId,
        model::{Catalog, SavedCard, Tab, Tag, name_key, normalized_name},
    },
    storage::{catalog::CatalogEntry, library::Library},
};
#[derive(Debug, Clone)]
pub enum Command {
    Name {
        entry: Option<CatalogEntry>,
        tags: bool,
        name: String,
    },
    Earlier(TabId),
    Later(TabId),
    Delete(CatalogEntry),
}
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub catalog: Catalog,
    pub search_index: super::search_index::SearchIndex,
    pub cards: Vec<SavedCard>,
    pub warning: Option<String>,
}
pub fn apply(library: &mut Library, command: Command) -> Result<Snapshot, String> {
    let base = library.catalog().clone();
    let outcome = match command {
        Command::Delete(entry) => library.delete_catalog_entry(&base, entry),
        command => {
            let mut next = base.clone();
            match command {
                Command::Name { entry, tags, name } => {
                    let name = normalized_name(&name);
                    if name.is_empty() {
                        return Err("Название не может быть пустым".into());
                    }
                    let key = name_key(&name);
                    match entry {
                        Some(CatalogEntry::Tag(id)) => {
                            let tag = next
                                .tags
                                .iter_mut()
                                .find(|tag| tag.id == id)
                                .ok_or("Тег отсутствует")?;
                            tag.name = name;
                            tag.key = key;
                        }
                        Some(CatalogEntry::Tab(id)) => {
                            let tab = next
                                .tabs
                                .iter_mut()
                                .find(|tab| tab.id == id)
                                .ok_or("Вкладка отсутствует")?;
                            tab.name = name;
                            tab.key = key;
                        }
                        None if tags => next.tags.push(Tag {
                            id: crate::domain::ids::TagId::new(),
                            name,
                            key,
                            color: None,
                        }),
                        None => next.tabs.push(Tab {
                            id: TabId::new(),
                            name,
                            key,
                        }),
                    }
                }
                Command::Earlier(id) | Command::Later(id) => {
                    let index = next
                        .tabs
                        .iter()
                        .position(|tab| tab.id == id)
                        .ok_or("Вкладка отсутствует")?;
                    let adjacent = if matches!(command, Command::Earlier(_)) {
                        index.checked_sub(1)
                    } else {
                        (index + 1 < next.tabs.len()).then_some(index + 1)
                    };
                    if let Some(adjacent) = adjacent {
                        next.tabs.swap(index, adjacent);
                    }
                }
                Command::Delete(_) => unreachable!(),
            }
            next.validate()?;
            library.save_catalog(&base, next)
        }
    }
    .map_err(|error| crate::storage::errors::describe(&*error))?;
    // Commit stays successful even when a projection cannot be refreshed.
    let mut warnings = vec![];
    if outcome.cleanup_pending {
        warnings.push("Очистка журнала будет повторена при открытии библиотеки".into());
    }
    if let Some(error) = outcome.index_error {
        warnings.push(format!("Индекс: {error}"));
    }
    let mut cards = vec![];
    match library.indexed_card_ids() {
        Ok(ids) => {
            for id in ids {
                match library.read_card(id) {
                    Ok(card) => cards.push(card.card().clone()),
                    Err(error) => warnings.push(error.to_string()),
                }
            }
        }
        Err(error) => warnings.push(error.to_string()),
    }
    let search_index = super::search_index::SearchIndex::new(&cards);
    Ok(Snapshot {
        search_index,
        catalog: library.catalog().clone(),
        cards,
        warning: (!warnings.is_empty()).then(|| warnings.join("\n")),
    })
}

pub fn affected_count(library: &Library, entry: CatalogEntry) -> Result<usize, String> {
    library
        .catalog_assignment_count(entry)
        .map_err(|e| crate::storage::errors::describe(&*e))
}
