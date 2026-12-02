//! Card lifecycle shared by the UI and file-backed save worker.
use crate::{
    domain::{
        ids::{CardId, MediaId, TabId, TagId},
        model::{DraftCard, EditSession, SavedCard, Tag, name_key, normalized_name},
    },
    storage::{card::LoadedCard, library::Library},
};
use chrono::{DateTime, FixedOffset};
use std::collections::HashMap;

#[derive(Debug)]
enum Mode {
    View(LoadedCard),
    Edit {
        base: Option<LoadedCard>,
        session: Box<EditSession>,
    },
    Closed,
}
#[derive(Debug)]
pub struct CardSession {
    mode: Mode,
}
#[derive(Debug, Default, Clone)]
pub struct SaveNotice {
    pub cleanup_pending: bool,
    pub index_error: Option<String>,
}
impl CardSession {
    pub fn open(library: &Library, id: CardId) -> Result<Self, String> {
        Ok(Self {
            mode: Mode::View(
                library
                    .read_card(id)
                    .map_err(|e| crate::storage::errors::describe(&*e))?,
            ),
        })
    }
    pub fn new(dream_at: DateTime<FixedOffset>, tab: Option<TabId>) -> Self {
        let mut draft = DraftCard::new(dream_at);
        draft.tabs.extend(tab);
        Self {
            mode: Mode::Edit {
                base: None,
                session: Box::new(EditSession {
                    base: None,
                    draft,
                    pending_tags: vec![],
                }),
            },
        }
    }
    pub fn editing(&self) -> bool {
        matches!(self.mode, Mode::Edit { .. })
    }
    pub fn dirty(&self) -> bool {
        matches!(&self.mode, Mode::Edit { session, .. } if session.dirty())
    }
    pub fn saved(&self) -> Option<&SavedCard> {
        match &self.mode {
            Mode::View(base)
            | Mode::Edit {
                base: Some(base), ..
            } => Some(base.card()),
            _ => None,
        }
    }
    pub fn draft(&self) -> Option<&DraftCard> {
        match &self.mode {
            Mode::Edit { session, .. } => Some(&session.draft),
            _ => None,
        }
    }
    pub fn draft_mut(&mut self) -> Result<&mut DraftCard, String> {
        match &mut self.mode {
            Mode::Edit { session, .. } => Ok(&mut session.draft),
            _ => Err("Карточка открыта для просмотра".into()),
        }
    }
    pub fn pending_tags_mut(&mut self) -> Result<&mut Vec<Tag>, String> {
        match &mut self.mode {
            Mode::Edit { session, .. } => Ok(&mut session.pending_tags),
            _ => Err("Карточка открыта для просмотра".into()),
        }
    }
    pub fn begin_edit(&mut self) -> bool {
        if !matches!(self.mode, Mode::View(_)) {
            return false;
        }
        let Mode::View(base) = std::mem::replace(&mut self.mode, Mode::Closed) else {
            unreachable!()
        };
        let session = EditSession {
            base: Some(base.card().clone()),
            draft: DraftCard::from(base.card()),
            pending_tags: vec![],
        };
        self.mode = Mode::Edit {
            base: Some(base),
            session: Box::new(session),
        };
        true
    }
    /// Returns true when cancelling a new card closes it entirely.
    pub fn cancel(&mut self) -> bool {
        if !self.editing() {
            return false;
        }
        let Mode::Edit { base, .. } = std::mem::replace(&mut self.mode, Mode::Closed) else {
            unreachable!()
        };
        match base {
            Some(base) => {
                self.mode = Mode::View(base);
                false
            }
            None => true,
        }
    }
    pub fn add_tag(
        &mut self,
        name: &str,
        catalog: &crate::domain::model::Catalog,
    ) -> Result<TagId, String> {
        let Mode::Edit { session, .. } = &mut self.mode else {
            return Err("Карточка открыта для просмотра".into());
        };
        let name = normalized_name(name);
        if name.is_empty() {
            return Err("Название тега не может быть пустым".into());
        }
        let key = name_key(&name);
        let id = if let Some(tag) = catalog
            .tags
            .iter()
            .chain(&session.pending_tags)
            .find(|tag| tag.key == key)
        {
            tag.id
        } else {
            let id = TagId::new();
            session.pending_tags.push(Tag {
                id,
                name,
                key,
                color: None,
            });
            id
        };
        if !session.draft.tags.contains(&id) {
            session.draft.tags.push(id);
        }
        Ok(id)
    }
    /// Offset is explicit, so changing the system time zone cannot reinterpret input.
    pub fn set_date(&mut self, value: &str) -> Result<(), String> {
        let date = DateTime::parse_from_rfc3339(value)
            .map_err(|_| "Укажите дату, время и смещение: 2026-11-17T23:30:00+03:00")?;
        self.draft_mut()?.dream_at = date;
        Ok(())
    }
    /// Caller runs this on the storage worker with exclusive access to Library.
    /// Failure leaves the complete edit session available for correction/retry.
    pub fn save(
        &mut self,
        library: &mut Library,
        media: &HashMap<MediaId, Vec<u8>>,
    ) -> Result<SaveNotice, String> {
        let payloads = media
            .iter()
            .map(|(id, bytes)| {
                (
                    *id,
                    crate::storage::card::MediaPayload::Bytes(bytes.clone()),
                )
            })
            .collect();
        self.save_payloads(library, &payloads)
    }
    pub fn save_payloads(
        &mut self,
        library: &mut Library,
        media: &HashMap<MediaId, crate::storage::card::MediaPayload>,
    ) -> Result<SaveNotice, String> {
        self.save_payloads_with_incoming(library, media, &Default::default())
            .map(|(notice, _)| notice)
    }
    pub(crate) fn save_payloads_with_incoming(
        &mut self,
        library: &mut Library,
        media: &HashMap<MediaId, crate::storage::card::MediaPayload>,
        incoming: &std::collections::BTreeMap<crate::domain::ids::CardId, bool>,
    ) -> Result<(SaveNotice, Vec<crate::domain::model::CardManifest>), String> {
        self.save_payloads_with_quality(library, media, (incoming, &Default::default()))
    }
    pub(crate) fn save_payloads_with_quality(
        &mut self,
        library: &mut Library,
        media: &HashMap<MediaId, crate::storage::card::MediaPayload>,
        changes: crate::storage::card::SaveChanges<'_>,
    ) -> Result<(SaveNotice, Vec<crate::domain::model::CardManifest>), String> {
        let Mode::Edit { base, session } = &self.mode else {
            return Err("Нет изменений для сохранения".into());
        };
        let mut draft = session.draft.clone();
        let mut new_tags: Vec<Tag> = vec![];
        for pending in &session.pending_tags {
            if !draft.tags.contains(&pending.id) {
                continue;
            }
            if let Some(existing) = library
                .catalog()
                .tags
                .iter()
                .chain(&new_tags)
                .find(|tag| tag.key == pending.key)
            {
                for id in &mut draft.tags {
                    if *id == pending.id {
                        *id = existing.id;
                    }
                }
            } else {
                new_tags.push(pending.clone());
            }
        }
        let mut seen = std::collections::HashSet::new();
        draft.tags.retain(|id| seen.insert(*id));
        let outcome = match base {
            Some(base) => {
                library.save_edit_payloads_with_quality(base, &draft, &new_tags, media, changes)
            }
            None => library.save_new_payloads_with_quality(&draft, &new_tags, media, changes),
        }
        .map_err(|e| crate::storage::errors::describe(&*e))?;
        let notice = SaveNotice {
            cleanup_pending: outcome.cleanup_pending,
            index_error: outcome.index_error,
        };
        self.mode = Mode::View(outcome.snapshot);
        Ok((notice, outcome.updated_links))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ids::CardId;
    use std::collections::BTreeMap;

    #[test]
    fn incoming_links_commit_with_new_and_existing_cards() {
        let root = tempfile::tempdir().unwrap();
        let mut library = Library::create(root.path()).unwrap();
        let date = chrono::DateTime::parse_from_rfc3339("2026-11-17T23:30:00+03:00").unwrap();
        let mut source = CardSession::new(date, None);
        source.draft_mut().unwrap().title = Some("Источник".into());
        source.save_payloads(&mut library, &HashMap::new()).unwrap();
        let source_id = source.saved().unwrap().manifest.id;

        let mut target = CardSession::new(date, None);
        target.draft_mut().unwrap().title = Some("Цель".into());
        let target_id = target.draft().unwrap().id;
        let incoming = BTreeMap::from([(source_id, true)]);
        let (_, changed) = target
            .save_payloads_with_incoming(&mut library, &HashMap::new(), &incoming)
            .unwrap();
        assert_eq!(changed[0].outgoing, [target_id]);
        assert_eq!(
            library
                .read_card(source_id)
                .unwrap()
                .card()
                .manifest
                .outgoing,
            [target_id]
        );

        target.begin_edit();
        target.draft_mut().unwrap().title = Some("Отредактированная цель".into());
        let invalid = BTreeMap::from([(source_id, false), (CardId::new(), true)]);
        assert!(
            target
                .save_payloads_with_incoming(&mut library, &HashMap::new(), &invalid)
                .is_err()
        );
        assert_eq!(
            library
                .read_card(source_id)
                .unwrap()
                .card()
                .manifest
                .outgoing,
            [target_id]
        );
        assert_eq!(
            library
                .read_card(target_id)
                .unwrap()
                .card()
                .manifest
                .title
                .as_deref(),
            Some("Цель")
        );

        target
            .save_payloads_with_incoming(
                &mut library,
                &HashMap::new(),
                &BTreeMap::from([(source_id, false)]),
            )
            .unwrap();
        drop(library);
        let library = Library::open(root.path()).unwrap();
        assert!(
            library
                .read_card(source_id)
                .unwrap()
                .card()
                .manifest
                .outgoing
                .is_empty()
        );
        assert_eq!(
            library
                .read_card(target_id)
                .unwrap()
                .card()
                .manifest
                .title
                .as_deref(),
            Some("Отредактированная цель")
        );
    }
}
