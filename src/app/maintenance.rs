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
