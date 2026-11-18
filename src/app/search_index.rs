//! Content search is an in-memory projection only; never persisted in SQLite.
use crate::domain::{
    ids::CardId,
    model::{SavedCard, name_key},
};
use std::collections::HashMap;
#[derive(Clone, Default)]
pub struct SearchIndex(HashMap<CardId, std::sync::Arc<Entry>>);
struct Entry {
    number: u64,
    title: String,
    description: String,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Query {
    Empty,
    Number(Option<u64>),
    Text(String),
}
impl Query {
    pub fn parse(value: &str) -> Self {
        let value = value.trim();
        if value.is_empty() {
            Self::Empty
        } else if let Some(number) = value.strip_prefix('№') {
            Self::Number(number.trim().parse().ok())
        } else {
            Self::Text(name_key(value))
        }
    }
}
impl SearchIndex {
    pub fn new(cards: &[SavedCard]) -> Self {
        let mut result = Self::default();
        for card in cards {
            result.update(card);
        }
        result
    }
    pub fn update(&mut self, card: &SavedCard) {
        self.0.insert(
            card.manifest.id,
            std::sync::Arc::new(Entry {
                number: card.manifest.number.get(),
                title: name_key(card.manifest.title.as_deref().unwrap_or("")),
                description: name_key(&card.description.plain()),
            }),
        );
    }
    pub fn matches(&self, id: CardId, query: &Query) -> bool {
        if matches!(query, Query::Empty) {
            return true;
        }
        self.0.get(&id).is_some_and(|entry| match query {
            Query::Empty => true,
            Query::Number(number) => *number == Some(entry.number),
            Query::Text(text) => entry.title.contains(text) || entry.description.contains(text),
        })
    }
}
impl std::fmt::Debug for SearchIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchIndex")
            .field("entries", &self.0.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_number_unicode_and_saved_projection_replace_previous_text() {
        let manifest =
            serde_json::from_str(include_str!("../../tests/fixtures/no_title/card.json")).unwrap();
        let mut card = SavedCard {
            manifest,
            description: crate::domain::rich_text::Document::from_plain("ЁЖИК 🌙 Café"),
            note: "private note excluded".into(),
        };
        let id = card.manifest.id;
        let mut index = SearchIndex::new(&[card.clone()]);
        assert!(index.matches(id, &Query::parse("ёжик")));
        assert!(index.matches(id, &Query::parse("cafe\u{301}")));
        assert!(!index.matches(id, &Query::parse("private note")));
        assert!(index.matches(
            id,
            &Query::parse(&format!("№{}", card.manifest.number.get()))
        ));
        assert!(!index.matches(
            id,
            &Query::parse(&format!("№{}0", card.manifest.number.get()))
        ));
        assert!(!index.matches(id, &Query::parse("№invalid")));
        card.description = crate::domain::rich_text::Document::from_plain("Новый текст");
        index.update(&card);
        assert!(!index.matches(id, &Query::parse("ёжик")));
        assert!(index.matches(id, &Query::parse("НОВЫЙ")));
    }
}
