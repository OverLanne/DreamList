use super::{ids::*, model::*};
use chrono::NaiveDate;
use std::cmp::Ordering;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    DreamDate,
    Number,
    Created,
    Updated,
    Title,
}

impl SortBy {
    pub const ALL: [Self; 5] = [
        Self::DreamDate,
        Self::Number,
        Self::Created,
        Self::Updated,
        Self::Title,
    ];

    pub fn next(self) -> Self {
        match self {
            Self::DreamDate => Self::Number,
            Self::Number => Self::Created,
            Self::Created => Self::Updated,
            Self::Updated => Self::Title,
            Self::Title => Self::DreamDate,
        }
    }
}

impl std::fmt::Display for SortBy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::DreamDate => "Дата записи",
            Self::Number => "Номер",
            Self::Created => "Создано",
            Self::Updated => "Изменено",
            Self::Title => "Название",
        })
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub enum Direction {
    Ascending,
    #[default]
    Descending,
}
pub fn compare(a: &CardManifest, b: &CardManifest, sort: SortBy, direction: Direction) -> Ordering {
    if matches!(sort, SortBy::Title) {
        match (&a.title, &b.title) {
            (None, Some(_)) => return Ordering::Greater,
            (Some(_), None) => return Ordering::Less,
            _ => {}
        }
    }
    let order = match sort {
        SortBy::DreamDate => a.dream_at.cmp(&b.dream_at),
        SortBy::Number => a.number.cmp(&b.number),
        SortBy::Created => a.created_at.cmp(&b.created_at),
        SortBy::Updated => a.updated_at.cmp(&b.updated_at),
        SortBy::Title => a
            .title
            .as_deref()
            .map(name_key)
            .cmp(&b.title.as_deref().map(name_key)),
    }
    .then_with(|| a.number.cmp(&b.number))
    .then_with(|| a.id.cmp(&b.id));
    match direction {
        Direction::Ascending => order,
        Direction::Descending => order.reverse(),
    }
}
#[derive(Debug, Clone, Copy, Default)]
pub enum TagMatch {
    #[default]
    Any,
    All,
}
#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub tags: Vec<TagId>,
    pub tag_match: TagMatch,
    pub from: Option<NaiveDate>,
    pub through: Option<NaiveDate>,
    pub photos: bool,
    pub videos: bool,
    pub no_media: bool,
    pub without_tabs: bool,
    pub tab: Option<TabId>,
}
impl Filter {
    pub fn validate(&self) -> Result<(), String> {
        if self.from.zip(self.through).is_some_and(|(a, b)| a > b) {
            Err("Начало диапазона позже конца".into())
        } else {
            Ok(())
        }
    }
    pub fn matches(&self, card: &CardManifest) -> bool {
        let date = card.dream_at.date_naive();
        self.validate().is_ok()
            && self.from.is_none_or(|v| date >= v)
            && self.through.is_none_or(|v| date <= v)
            && (!self.without_tabs || card.tabs.is_empty())
            && self.tab.is_none_or(|id| card.tabs.contains(&id))
            && (self.tags.is_empty()
                || match self.tag_match {
                    TagMatch::Any => self.tags.iter().any(|id| card.tags.contains(id)),
                    TagMatch::All => self.tags.iter().all(|id| card.tags.contains(id)),
                })
            && ((!self.photos && !self.videos && !self.no_media)
                || (self.no_media && card.media.is_empty())
                || card.media.iter().any(|m| {
                    (self.photos && m.kind == MediaKind::Photo)
                        || (self.videos && m.kind == MediaKind::Video)
                }))
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GroupCellId {
    pub tag: Option<TagId>,
    pub card: CardId,
}
pub struct Group<'a> {
    pub tag: Option<&'a Tag>,
    pub cards: Vec<&'a SavedCard>,
}
pub fn group_by_tags<'a>(cards: &'a [SavedCard], catalog: &'a Catalog) -> Vec<Group<'a>> {
    let mut tags: Vec<_> = catalog.tags.iter().collect();
    tags.sort_by(|a, b| a.key.cmp(&b.key).then(a.id.cmp(&b.id)));
    let mut groups: Vec<_> = tags
        .into_iter()
        .filter_map(|tag| {
            let members: Vec<_> = cards
                .iter()
                .filter(|c| c.manifest.tags.contains(&tag.id))
                .collect();
            (!members.is_empty()).then_some(Group {
                tag: Some(tag),
                cards: members,
            })
        })
        .collect();
    let untagged: Vec<_> = cards
        .iter()
        .filter(|c| c.manifest.tags.is_empty())
        .collect();
    if !untagged.is_empty() {
        groups.push(Group {
            tag: None,
            cards: untagged,
        });
    }
    for group in &mut groups {
        group.cards.sort_by(|a, b| {
            compare(
                &a.manifest,
                &b.manifest,
                SortBy::DreamDate,
                Direction::Descending,
            )
        });
    }
    groups
}
