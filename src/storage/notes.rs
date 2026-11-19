use super::{
    library::Library,
    transaction::{self, Result, WriteFile, checked_path, hash},
};
use crate::domain::{ids::CardId, rich_text::Document};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, io::ErrorKind};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub id: uuid::Uuid,
    pub document: Document,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notes {
    version: u32,
    pub items: Vec<Note>,
    #[serde(skip)]
    pub fingerprint: Option<String>,
}

impl Library {
    pub fn read_notes(&self, card: CardId) -> Result<Notes> {
        self.ensure_readable()?;
        let path = checked_path(self.root(), &format!("{card}/notes.json"))?;
        match fs::read(path) {
            Ok(bytes) => {
                let mut notes: Notes = serde_json::from_slice(&bytes)?;
                if notes.version != 1 {
                    return Err("Unsupported notes version".into());
                }
                let mut ids = std::collections::HashSet::new();
                for note in &notes.items {
                    note.document.validate()?;
                    if !ids.insert(note.id) {
                        return Err("Duplicate note ID".into());
                    }
                }
                notes.fingerprint = Some(hash(&bytes));
                Ok(notes)
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let card = self.read_card(card)?;
                let items = if card.card().note.trim().is_empty() {
                    vec![]
                } else {
                    vec![Note {
                        id: uuid::Uuid::new_v4(),
                        document: Document::from_plain(&card.card().note),
                    }]
                };
                Ok(Notes {
                    version: 1,
                    items,
                    fingerprint: None,
                })
            }
            Err(error) => Err(error.into()),
        }
    }

    pub fn save_notes(&self, card: CardId, mut notes: Notes) -> Result<Notes> {
        transaction::recover(self.root(), |_| {})?;
        self.read_card(card)?;
        for note in &notes.items {
            note.document.validate()?;
        }
        let path = format!("{card}/notes.json");
        let bytes = serde_json::to_vec_pretty(&notes)?;
        let fingerprint = hash(&bytes);
        transaction::commit_checked(
            self.root(),
            vec![WriteFile {
                path: path.clone(),
                bytes,
            }],
            &HashMap::from([(path, notes.fingerprint.take())]),
            |_| {},
        )?;
        notes.fingerprint = Some(fingerprint);
        Ok(notes)
    }
}
