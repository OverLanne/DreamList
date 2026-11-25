use super::{ids::*, rich_text::Document};
use chrono::{DateTime, FixedOffset, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use unicode_casefold::UnicodeCaseFold;
use unicode_normalization::UnicodeNormalization;
pub const SCHEMA: u32 = 1;
pub const MEDIA_LIMIT: usize = 20;
pub fn normalized_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .nfc()
        .collect()
}
pub fn name_key(name: &str) -> String {
    normalized_name(name).case_fold().nfc().collect()
}
pub fn normalized_title(title: Option<&str>) -> Option<String> {
    title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryManifest {
    pub version: u32,
    pub id: LibraryId,
    pub next_number: CardNumber,
}
impl LibraryManifest {
    pub fn validate(&self) -> Result<(), String> {
        if self.version == 2 {
            Ok(())
        } else {
            schema(self.version)
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tag {
    pub id: TagId,
    pub name: String,
    pub key: String,
    pub color: Option<[u8; 3]>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tab {
    pub id: TabId,
    pub name: String,
    pub key: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub version: u32,
    pub revision: Revision,
    pub tags: Vec<Tag>,
    pub tabs: Vec<Tab>,
    pub deleted_tags: Vec<TagId>,
    pub deleted_tabs: Vec<TabId>,
}
impl Default for Catalog {
    fn default() -> Self {
        Self {
            version: SCHEMA,
            revision: Revision::first(),
            tags: vec![],
            tabs: ["Обитель", "Азатти"]
                .into_iter()
                .map(|name| Tab {
                    id: TabId::new(),
                    name: name.into(),
                    key: name_key(name),
                })
                .collect(),
            deleted_tags: vec![],
            deleted_tabs: vec![],
        }
    }
}
impl Catalog {
    pub fn validate(&self) -> Result<(), String> {
        schema(self.version)?;
        unique(self.tags.iter().map(|t| t.id), "ID тегов")?;
        unique(self.tabs.iter().map(|t| t.id), "ID вкладок")?;
        unique(self.tags.iter().map(|t| t.key.as_str()), "имена тегов")?;
        unique(self.tabs.iter().map(|t| t.key.as_str()), "имена вкладок")?;
        unique(self.deleted_tags.iter(), "удалённые теги")?;
        unique(self.deleted_tabs.iter(), "удалённые вкладки")?;
        for (name, key) in self
            .tags
            .iter()
            .map(|t| (&t.name, &t.key))
            .chain(self.tabs.iter().map(|t| (&t.name, &t.key)))
        {
            if name.is_empty() || *name != normalized_name(name) || *key != name_key(name) {
                return Err("Некорректное имя справочника".into());
            }
        }
        if self.tags.iter().any(|t| self.deleted_tags.contains(&t.id))
            || self.tabs.iter().any(|t| self.deleted_tabs.contains(&t.id))
        {
            return Err("Удалённый справочник не может быть активным".into());
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Photo,
    Video,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Media {
    pub id: MediaId,
    pub path: String,
    pub original_name: String,
    pub kind: MediaKind,
    pub width: u32,
    pub height: u32,
    pub duration_ms: Option<u64>,
}
impl Media {
    pub fn validate(&self) -> Result<(), String> {
        let prefix = format!("media/{}.", self.id);
        let ext = self
            .path
            .strip_prefix(&prefix)
            .ok_or("Путь медиа должен использовать его UUID")?;
        let valid = match self.kind {
            MediaKind::Photo => ["jpg", "jpeg", "png", "webp"].contains(&ext),
            MediaKind::Video => ext == "mp4",
        };
        if !valid || self.width == 0 || self.height == 0 {
            return Err("Неподдерживаемое медиа или размеры".into());
        }
        match (self.kind, self.duration_ms) {
            (MediaKind::Photo, None) | (MediaKind::Video, Some(1..)) => Ok(()),
            _ => Err("Некорректная длительность медиа".into()),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardManifest {
    pub version: u32,
    pub id: CardId,
    pub number: CardNumber,
    pub revision: Revision,
    pub title: Option<String>,
    pub dream_at: DateTime<FixedOffset>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub tags: Vec<TagId>,
    pub tabs: Vec<TabId>,
    pub outgoing: Vec<CardId>,
    pub media: Vec<Media>,
    pub cover: Option<MediaId>,
}
impl CardManifest {
    pub fn validate(&self) -> Result<(), String> {
        schema(self.version)?;
        if self.title != normalized_title(self.title.as_deref()) {
            return Err("Название не нормализовано".into());
        }
        if self.updated_at < self.created_at {
            return Err("Изменение предшествует созданию".into());
        }
        unique(self.tags.iter(), "теги карточки")?;
        unique(self.tabs.iter(), "вкладки карточки")?;
        unique(self.outgoing.iter(), "связи карточки")?;
        if self.outgoing.contains(&self.id) {
            return Err("Карточка не может ссылаться на себя".into());
        }
        if self.media.len() > MEDIA_LIMIT {
            return Err("Не более 20 вложений".into());
        }
        unique(self.media.iter().map(|m| m.id), "медиа")?;
        for media in &self.media {
            media.validate()?;
        }
        if self
            .cover
            .is_some_and(|id| !self.media.iter().any(|m| m.id == id))
        {
            return Err("Обложка отсутствует среди вложений".into());
        }
        Ok(())
    }
    pub fn validate_assignments(&self, catalog: &Catalog) -> Result<(), String> {
        if self
            .tags
            .iter()
            .any(|id| !catalog.tags.iter().any(|t| t.id == *id))
            || self
                .tabs
                .iter()
                .any(|id| !catalog.tabs.iter().any(|t| t.id == *id))
        {
            return Err("Неизвестный тег или вкладка".into());
        }
        Ok(())
    }
}
/// Content is persisted as separate files, never serialized into SQLite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedCard {
    pub manifest: CardManifest,
    pub description: Document,
    pub note: String,
}
impl SavedCard {
    pub fn validate(&self) -> Result<(), String> {
        self.manifest.validate()?;
        self.description.validate()?;
        if !has_content(
            self.manifest.title.as_deref(),
            &self.description,
            &self.note,
            self.manifest.media.len(),
        ) {
            return Err("Карточка полностью пуста".into());
        }
        Ok(())
    }
}
pub fn has_content(
    title: Option<&str>,
    description: &Document,
    note: &str,
    media_count: usize,
) -> bool {
    title.is_some_and(|v| !v.trim().is_empty())
        || !description.plain().trim().is_empty()
        || !note.trim().is_empty()
        || media_count > 0
}
/// A new draft has no public number until its first successful commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftCard {
    pub id: CardId,
    pub title: Option<String>,
    pub dream_at: DateTime<FixedOffset>,
    pub description: Document,
    pub note: String,
    pub tags: Vec<TagId>,
    pub tabs: Vec<TabId>,
    pub outgoing: Vec<CardId>,
    pub media: Vec<Media>,
    pub cover: Option<MediaId>,
}
impl DraftCard {
    pub fn new(dream_at: DateTime<FixedOffset>) -> Self {
        Self {
            id: CardId::new(),
            title: None,
            dream_at,
            description: Document::default(),
            note: String::new(),
            tags: vec![],
            tabs: vec![],
            outgoing: vec![],
            media: vec![],
            cover: None,
        }
    }
}
impl From<&SavedCard> for DraftCard {
    fn from(card: &SavedCard) -> Self {
        let m = &card.manifest;
        Self {
            id: m.id,
            title: m.title.clone(),
            dream_at: m.dream_at,
            description: card.description.clone(),
            note: card.note.clone(),
            tags: m.tags.clone(),
            tabs: m.tabs.clone(),
            outgoing: m.outgoing.clone(),
            media: m.media.clone(),
            cover: m.cover,
        }
    }
}
/// Session and display state intentionally have no serde implementation.
#[derive(Debug, Clone)]
pub struct EditSession {
    pub base: Option<SavedCard>,
    pub draft: DraftCard,
    pub pending_tags: Vec<Tag>,
}
impl EditSession {
    pub fn dirty(&self) -> bool {
        self.base
            .as_ref()
            .map(|base| self.draft != DraftCard::from(base))
            .unwrap_or_else(|| {
                has_content(
                    self.draft.title.as_deref(),
                    &self.draft.description,
                    &self.draft.note,
                    self.draft.media.len(),
                )
            })
            || !self.pending_tags.is_empty()
    }
}
#[derive(Debug, Clone)]
pub struct CardDisplay {
    pub card: SavedCard,
    pub excerpt: String,
    pub incoming: Vec<CardId>,
}
pub fn schema(version: u32) -> Result<(), String> {
    if version == SCHEMA {
        Ok(())
    } else {
        Err(format!("Неподдерживаемая версия: {version}"))
    }
}
fn unique<T: Eq + std::hash::Hash>(
    items: impl IntoIterator<Item = T>,
    label: &str,
) -> Result<(), String> {
    let mut seen = HashSet::new();
    for item in items {
        if !seen.insert(item) {
            return Err(format!("Повторяющиеся {label}"));
        }
    }
    Ok(())
}
