use crate::{
    domain::{ids::CardId, model::SavedCard},
    storage::{library::Library, trash::Action},
};
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub catalog: crate::domain::model::Catalog,
    pub cards: Vec<SavedCard>,
    pub trash: Vec<SavedCard>,
    pub search_index: super::search_index::SearchIndex,
    pub warning: Option<String>,
}
pub fn run(library: &mut Library, action: Option<(CardId, Action)>) -> Result<Snapshot, String> {
    let mut warnings = vec![];
    if let Some((id, action)) = action {
        let outcome = library
            .move_card(id, action)
            .map_err(|e| crate::storage::errors::describe(&*e))?;
        if outcome.cleanup_pending {
            warnings.push(
                "Операция завершена, очистка журнала требует повторного открытия библиотеки".into(),
            );
        }
        if let Some(error) = outcome.index_error {
            warnings.push(format!("Индекс: {error}"));
        }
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
    let trash = match library.trash_cards() {
        Ok(cards) => cards,
        Err(error) => {
            warnings.push(error.to_string());
            vec![]
        }
    };
    let search_index = super::search_index::SearchIndex::new(&cards);
    Ok(Snapshot {
        catalog: library.catalog().clone(),
        cards,
        trash,
        search_index,
        warning: (!warnings.is_empty()).then(|| warnings.join("\n")),
    })
}

#[derive(Debug, Clone)]
pub struct ClearedTrash {
    pub snapshot: Snapshot,
    pub cinema: Option<Box<crate::storage::cinema::Cinema>>,
}

pub fn clear_trash(
    library: &mut Library,
    notes: &[CardId],
    titles: &[uuid::Uuid],
) -> Result<ClearedTrash, String> {
    let mut warning = if notes.is_empty() {
        None
    } else {
        library.purge_cards(notes)
    };
    let mut cinema = None;
    if warning.is_none() {
        for &id in titles {
            match library.purge_cinema_title(id) {
                Ok(updated) => cinema = Some(Box::new(updated)),
                Err(error) => {
                    warning = Some(error.to_string());
                    cinema = library.cinema().ok().map(Box::new).or(cinema);
                    break;
                }
            }
        }
    }
    let mut snapshot = run(library, None)?;
    if let Some(error) = warning {
        use crate::ui::labels;
        let warning = labels::format_label!(FORMAT_OCHISTKA_PRERVANA[error]);
        snapshot.warning = Some(match snapshot.warning {
            Some(other) => format!("{warning}\n{other}"),
            None => warning,
        });
    }
    Ok(ClearedTrash { snapshot, cinema })
}
