//! The cinema catalog owns ordering and categories. Each title owns its metadata.
use super::{
    library::Library,
    transaction::{self, Result, WriteFile, checked_path},
};
use crate::ui::labels;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
};
use uuid::Uuid;
mod journal;
mod links;
pub(crate) mod universes;
pub(super) const UNIVERSES: &str = ".dreamlist/universes.json";
pub(crate) use journal::{AuditFix, AuditIssue};
pub use journal::{IssueKind, Profile, Runtime, Visit};
pub(super) const JOURNAL: &str = ".dreamlist/viewing.json";
pub mod review;
pub use links::{Chronology, EpisodeLink, Links, Work, neighbor};

// Indices are stored in title manifests. Append new statuses at the end.
pub const STATUSES: [&str; 6] = [
    labels::STATUS_PLANNED,
    labels::STATUS_WATCHING,
    labels::PROSMOTRENO,
    labels::STATUS_POSTPONED,
    labels::STATUS_DROPPED,
    labels::STATUS_REWATCHING,
];
pub const PLANNED: usize = 0;
pub const WATCHING: usize = 1;
pub const WATCHED: usize = 2;
pub const REWATCHING: usize = 5;
pub const DEFAULT_CATEGORIES: [&str; 3] = ["Фильмы", "Сериалы", "Аниме"];
pub const CRITERIA: [&str; 4] = [
    labels::RATING_STORY,
    labels::RATING_ANIMATION,
    labels::RATING_PROTAGONIST,
    labels::RATING_NARRATIVE,
];
pub(super) const PRIORITIES: &str = ".dreamlist/planned-priorities.json";
#[derive(Debug, Copy, Clone, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Priority {
    Low,
    Medium,
    High,
}
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanEntry {
    pub priority: Option<Priority>,
    pub added: chrono::DateTime<chrono::Utc>,
}
pub(super) const SEASONS: &str = ".dreamlist/season-numbers.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SeasonNumber {
    pub season: std::num::NonZeroU16,
    pub part: Option<std::num::NonZeroU16>,
}

const CATALOG: &str = ".dreamlist/titles-catalog.json";
pub const LINKS_BACKUP: &str = ".dreamlist/titles-catalog-v1.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectStyle {
    LiveAction,
    Animation,
    Anime,
}
impl ProjectStyle {
    pub const ALL: [Self; 3] = [Self::LiveAction, Self::Animation, Self::Anime];
}
impl std::fmt::Display for ProjectStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::LiveAction => labels::LIVE_ACTION,
            Self::Animation => labels::ANIMATION,
            Self::Anime => labels::ANIME,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Title {
    pub id: Uuid,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub link_name: String,
    pub description: String,
    pub category: String,
    pub film: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<ProjectStyle>,
    pub premiere: String,
    pub end: String,
    pub status: usize,
    pub seen: u32,
    // Deviations from the legacy "first seen episodes" prefix, balanced around seen.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    episode_exceptions: std::collections::BTreeSet<u32>,
    pub episodes: Option<u32>,
    pub ratings: [u8; 5],
    #[serde(default)]
    pub series: String,
    #[serde(default)]
    pub latest_season_end: String,
    pub release: String,
    pub announced: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub upcoming: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<review::Evidence>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub downloaded: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favorite: bool,
    pub cover: bool,
    #[serde(default)]
    pub cover_digest: Option<String>,
    pub updated: chrono::DateTime<chrono::Utc>,
}
impl Title {
    pub fn name_in_links(&self) -> &str {
        let name = self.link_name.trim();
        if name.is_empty() { &self.name } else { name }
    }

    pub(crate) fn premiere_date(&self) -> Option<NaiveDate> {
        date_bound(&self.premiere, false)
    }

    pub(crate) fn release_years(&self) -> Option<std::ops::RangeInclusive<i32>> {
        let start = self.premiere_date();
        let end = (!self.film).then(|| date_bound(&self.end, true)).flatten();
        Some(start.or(end)?.year()..=end.or(start)?.year())
    }

    pub fn new(category: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: String::new(),
            link_name: String::new(),
            description: String::new(),
            category,
            film: true,
            style: None,
            premiere: String::new(),
            end: String::new(),
            status: 0,
            seen: 0,
            episode_exceptions: Default::default(),
            episodes: Some(1),
            ratings: [0; 5],
            series: String::new(),
            latest_season_end: String::new(),
            release: "Автоматически".into(),
            announced: false,
            upcoming: false,
            review: None,
            downloaded: false,
            favorite: false,
            cover: false,
            cover_digest: None,
            updated: chrono::Utc::now(),
        }
    }
    pub fn project_style(&self) -> ProjectStyle {
        self.style.unwrap_or(if self.category == "Аниме" {
            ProjectStyle::Anime
        } else {
            ProjectStyle::LiveAction
        })
    }
    pub fn default_category(&self) -> &'static str {
        if self.project_style() == ProjectStyle::Anime {
            "Аниме"
        } else if self.film {
            "Фильмы"
        } else {
            "Сериалы"
        }
    }
    pub fn format_label(&self) -> &'static str {
        match (self.project_style(), self.film) {
            (ProjectStyle::LiveAction, true) => labels::LIVE_ACTION_FILM,
            (ProjectStyle::LiveAction, false) => labels::LIVE_ACTION_SERIES,
            (ProjectStyle::Animation, true) => labels::ANIMATED_FILM,
            (ProjectStyle::Animation, false) => labels::ANIMATED_SERIES,
            (ProjectStyle::Anime, true) => labels::ANIME_FILM,
            (ProjectStyle::Anime, false) => labels::ANIME_SERIES,
        }
    }
    pub fn can_start_watching(&self) -> bool {
        self.status == PLANNED && !self.upcoming
    }

    pub fn watched_films(&self) -> u32 {
        u32::from(self.status == WATCHED)
    }
    /// Unknown totals keep one clickable slot after the last mark, without storing a total.
    pub(crate) fn strip_total(&self, seen: u32, total: Option<u32>) -> Option<u32> {
        if self.film {
            return None;
        }
        total
            .or_else(|| {
                // Removing a known total can leave individually marked episodes above seen.
                let last = self
                    .episode_exceptions
                    .last()
                    .copied()
                    .filter(|_| seen == self.seen)
                    .unwrap_or(seen)
                    .max(seen);
                (last > 0).then(|| last.saturating_add(1))
            })
            .filter(|&n| n > 0)
    }
    pub fn next_episode(&self) -> Option<u32> {
        self.episode_exceptions
            .range(..=self.seen)
            .next()
            .copied()
            .or_else(|| {
                self.seen
                    .checked_add(1)
                    .filter(|&n| self.episodes.is_none_or(|total| n <= total))
            })
    }
    pub fn watched_episode(&self, n: u32) -> bool {
        n > 0 && ((n <= self.seen) ^ self.episode_exceptions.contains(&n))
    }
    pub fn toggle_episode(&mut self, n: u32) -> bool {
        if n == 0
            || self
                .strip_total(self.seen, self.episodes)
                .is_none_or(|total| n > total)
        {
            return false;
        }
        let removing = self.watched_episode(n);
        if !removing {
            self.upcoming = false;
        }
        let boundary = if removing { self.seen } else { self.seen + 1 };
        // Both the clicked episode and the moving prefix boundary flip parity.
        for index in [n, boundary] {
            if !self.episode_exceptions.remove(&index) {
                self.episode_exceptions.insert(index);
            }
        }
        self.seen = if removing {
            self.seen - 1
        } else {
            self.seen + 1
        };
        if self.episodes == Some(self.seen) {
            self.status = WATCHED;
        } else if matches!(self.status, WATCHED | REWATCHING | PLANNED) {
            self.status = WATCHING;
        }
        true
    }
    pub fn set_viewing_status(&mut self, status: usize) {
        if status >= STATUSES.len() || (status == REWATCHING && !self.replay_ready()) {
            return;
        }
        if matches!(status, WATCHING | WATCHED | REWATCHING) {
            self.upcoming = false;
        }
        self.status = status;
        // Without a known total we cannot replace individual marks by a complete prefix.
        if self.film || (status == WATCHED && self.episodes.is_some()) {
            self.episode_exceptions.clear();
        }
        if self.film {
            self.seen = self.watched_films();
            self.episodes = Some(1);
        } else if status == WATCHED
            && let Some(total) = self.episodes
        {
            self.seen = total;
        }
    }

    pub fn set_series_progress(&mut self, seen: u32, total: Option<u32>) {
        if seen > self.seen && self.upcoming {
            self.upcoming = false;
            if self.status == PLANNED {
                self.status = WATCHING;
            }
        }
        if seen != self.seen {
            self.episode_exceptions.clear();
        }
        self.seen = seen;
        self.episodes = total;
        if self.status == REWATCHING {
            if !self.replay_ready() {
                self.status = WATCHING;
            }
            return;
        }
        if let Some(total) = total {
            if total > 0 && self.seen == total {
                self.upcoming = false;
                self.status = WATCHED;
            } else if self.status == WATCHED && self.seen < total {
                self.status = WATCHING;
            }
        }
    }
    pub fn score(&self) -> Option<u16> {
        let [base, extra @ ..] = self.ratings;
        if base == 0 {
            return None;
        }
        let n = extra.iter().filter(|x| **x != 0).count() as i32;
        let sum: i32 = extra.iter().map(|x| i32::from(*x)).sum();
        let base = i32::from(base) * 10;
        Some(
            if n == 0 {
                base
            } else {
                (2 * n * base + 9 * (sum - 3 * n) + n) / (2 * n)
            }
            .clamp(10, 100) as u16,
        )
    }
    pub(crate) fn validate(&self) -> Result<()> {
        if self
            .episode_exceptions
            .last()
            .is_some_and(|&n| self.episodes.is_some_and(|total| n > total))
        {
            return Err("Сначала снимите отметки с серий за пределами нового количества".into());
        }
        if self.name.trim().is_empty()
            || self.id.is_nil()
            || self
                .cover_digest
                .as_ref()
                .is_some_and(|d| d.len() != 64 || !d.bytes().all(|c| c.is_ascii_hexdigit()))
            || self.status >= STATUSES.len()
            || (self.status == REWATCHING && !self.replay_ready())
            || self.ratings[0] > 10
            || self.ratings[1..].iter().any(|v| *v > 5)
            || self.episodes.is_some_and(|n| n == 0 || n < self.seen)
            || self.episode_exceptions.contains(&0)
            || (self.film && !self.episode_exceptions.is_empty())
            || self.episode_exceptions.range(..=self.seen).count() * 2
                != self.episode_exceptions.len()
            || (self.film && self.episodes != Some(1))
        {
            return Err("Проверьте название, оценки и количество серий".into());
        }
        for date in [&self.premiere, &self.end, &self.latest_season_end] {
            if !date.is_empty() && date_bound(date, true).is_none() {
                return Err("Введите дату в формате ГГГГ-ММ-ДД или год".into());
            }
        }
        if !self.film
            && let (Some(start), Some(end)) = (
                date_bound(&self.premiere, false),
                date_bound(&self.end, true),
            )
            && end < start
        {
            return Err("Окончание раньше премьеры".into());
        }
        Ok(())
    }
}
fn date_bound(value: &str, last: bool) -> Option<NaiveDate> {
    if value.len() == 4 && value.bytes().all(|b| b.is_ascii_digit()) {
        return NaiveDate::from_ymd_opt(
            value.parse().ok()?,
            if last { 12 } else { 1 },
            if last { 31 } else { 1 },
        );
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    version: u32,
    pub categories: Vec<String>,
    pub ids: Vec<Uuid>,
    #[serde(default, rename = "groups", skip_serializing_if = "Vec::is_empty")]
    legacy_groups: Vec<Vec<Uuid>>,
    #[serde(default, skip_serializing_if = "Links::is_empty")]
    pub links: Links,
    #[serde(default)]
    pub trash: Vec<Uuid>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub project_reviews: BTreeMap<Uuid, review::ProjectReview>,
}
impl Default for Catalog {
    fn default() -> Self {
        Self {
            version: 2,
            categories: DEFAULT_CATEGORIES.map(String::from).to_vec(),
            ids: vec![],
            legacy_groups: vec![],
            links: Links::default(),
            trash: vec![],
            project_reviews: BTreeMap::new(),
        }
    }
}
#[derive(Default, Debug, Clone)]
pub struct Cinema {
    pub(crate) universes: universes::Universes,
    pub catalog: Catalog,
    pub journal: BTreeMap<Uuid, Profile>,
    pub plans: BTreeMap<Uuid, PlanEntry>,
    pub season_numbers: BTreeMap<Uuid, SeasonNumber>,
    pub titles: BTreeMap<Uuid, Title>,
    hashes: HashMap<String, Option<String>>,
    cover_paths: HashMap<Uuid, std::path::PathBuf>,
    legacy_preview: Links,
}
impl Cinema {
    fn retain_planned(&mut self) {
        self.plans
            .retain(|id, _| self.titles.get(id).is_some_and(|t| t.status == PLANNED));
    }

    pub(crate) fn sync_replays(&mut self) {
        for (&id, title) in &self.titles {
            if title.status == REWATCHING {
                let profile = self.journal.entry(id).or_default();
                if !profile.replay_active {
                    profile.switch_replay(title);
                }
            } else if let Some(profile) = self.journal.get_mut(&id) {
                profile.replay_active = false;
            }
        }
    }

    pub(crate) fn sync_plans(&mut self, old: &Self) {
        self.retain_planned();
        let now = chrono::Utc::now();
        for t in self.titles.values() {
            if t.status == PLANNED
                && old
                    .titles
                    .get(&t.id)
                    .is_none_or(|prev| prev.status != PLANNED)
            {
                // Leaving plans removes the entry. Undo can explicitly restore it.
                self.plans.entry(t.id).or_insert(PlanEntry {
                    priority: None,
                    added: now,
                });
            }
        }
    }

    pub fn priority(&self, id: Uuid) -> Option<Priority> {
        self.plans.get(&id).and_then(|p| p.priority)
    }

    pub fn needs_link_upgrade(&self) -> bool {
        self.catalog.version == 1
    }

    pub fn links(&self) -> &Links {
        if self.needs_link_upgrade() {
            &self.legacy_preview
        } else {
            &self.catalog.links
        }
    }

    pub(crate) fn cover_path(&self, id: Uuid) -> Option<&std::path::Path> {
        self.cover_paths.get(&id).map(|path| path.as_path())
    }

    pub(crate) fn relocate_covers(
        &mut self,
        from: &std::path::Path,
        to: &std::path::Path,
    ) -> Result<()> {
        for path in self.cover_paths.values_mut() {
            *path = to.join(path.strip_prefix(from)?);
        }
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn preview_covers(&mut self, root: &std::path::Path) {
        for id in self.catalog.ids.clone() {
            self.refresh_cover_path(root, id);
        }
    }
    fn refresh_cover_path(&mut self, root: &std::path::Path, id: Uuid) {
        let path = self
            .titles
            .get(&id)
            .filter(|title| title.cover && !self.catalog.trash.contains(&id))
            .and_then(|title| {
                cover_paths(root, id, false, title.cover_digest.as_deref())
                    .find(|path| path.is_file())
            });
        if let Some(path) = path {
            self.cover_paths.insert(id, path);
        } else {
            self.cover_paths.remove(&id);
        }
    }

    pub fn active_titles(&self) -> impl Iterator<Item = &Title> {
        self.titles
            .values()
            .filter(|t| !self.catalog.trash.contains(&t.id))
    }
    pub fn visible_parts(&self, id: Uuid) -> Vec<Uuid> {
        self.parts(id)
            .into_iter()
            .filter(|id| !self.catalog.trash.contains(id))
            .collect()
    }
    pub fn parts(&self, id: Uuid) -> Vec<Uuid> {
        self.links()
            .find(id)
            .map(|(c, w)| c.ordered_parts(w).collect())
            .unwrap_or_default()
    }
    pub fn announcement(&self, t: &Title) -> Option<bool> {
        if t.upcoming {
            return Some(true);
        }
        self.links()
            .find(t.id)
            .is_some_and(|(c, _)| {
                c.order.iter().any(|id| {
                    !self.catalog.trash.contains(id)
                        && self.titles.get(id).is_some_and(|part| part.upcoming)
                })
            })
            .then_some(false)
    }

    pub fn titles_in_announced_projects(&self) -> HashSet<Uuid> {
        let trash: HashSet<_> = self.catalog.trash.iter().copied().collect();
        let upcoming: HashSet<_> = self
            .titles
            .values()
            .filter(|t| t.upcoming && !trash.contains(&t.id))
            .map(|t| t.id)
            .collect();
        let mut titles = upcoming.clone();
        for c in &self.links().chronologies {
            if c.order.iter().any(|id| upcoming.contains(id)) {
                titles.extend(c.order.iter().filter(|id| !trash.contains(id)).copied());
            }
        }
        titles
    }
    pub fn release_label(&self, t: &Title, today: NaiveDate) -> String {
        if t.film {
            return String::new();
        }
        let project = self.links().find(t.id).map_or(t.id, |(c, _)| c.id);
        if let Some(state) = self
            .catalog
            .project_reviews
            .get(&project)
            .and_then(|r| r.state.as_deref())
        {
            return state.to_owned();
        }
        let mut members = vec![t];
        let key = crate::domain::model::name_key(&t.series);
        let linked = self.links().find(t.id);
        if let Some((chronology, work)) =
            linked.filter(|(_, work)| !self.needs_link_upgrade() && !work.unresolved)
        {
            members.extend(
                chronology
                    .ordered_parts(work)
                    .filter(|id| *id != t.id && !self.catalog.trash.contains(id))
                    .filter_map(|id| self.titles.get(&id))
                    .filter(|other| !other.film),
            );
        } else if key.is_empty() {
            members.extend(
                linked
                    .into_iter()
                    .flat_map(|(chronology, _)| chronology.order.iter())
                    .filter_map(|id| self.titles.get(id))
                    .filter(|other| {
                        other.id != t.id
                            && !other.film
                            && other.series.trim().is_empty()
                            && !self.catalog.trash.contains(&other.id)
                    }),
            );
        } else {
            members.extend(self.active_titles().filter(|other| {
                other.id != t.id
                    && !other.film
                    && crate::domain::model::name_key(&other.series) == key
            }));
        }
        if let Some(manual) = members
            .iter()
            .filter(|other| other.release != "Автоматически")
            .max_by_key(|other| other.updated)
        {
            return manual.release.clone();
        }
        if self.announcement(t).is_some() {
            return labels::ANONSIROVAN_SEZON.into();
        }
        let explicit = members
            .iter()
            .filter_map(|other| date_bound(&other.latest_season_end, true))
            .max();
        let mut last = explicit;
        for member in members {
            if let Some(end) = date_bound(&member.end, true) {
                last = last.max(Some(end))
            } else if explicit.is_none() || date_bound(&member.premiere, false) > explicit {
                return labels::RELEASE_STATE_UNKNOWN.into();
            }
        }
        if let Some(last) = last
            && let Some(limit) = NaiveDate::from_ymd_opt(last.year() + 6, last.month(), last.day())
                .or_else(|| NaiveDate::from_ymd_opt(last.year() + 6, 2, 28))
            && today > limit
        {
            return labels::ZAVERSHYON_PO_DAVNOSTI.into();
        }
        labels::RELEASE_STATE_UNKNOWN.into()
    }
    pub fn join(&mut self, anchor: Uuid, other: Uuid) {
        let name = self
            .titles
            .get(&anchor)
            .map_or(labels::WORK, |title| title.name.as_str());
        self.catalog.links.add_part(anchor, name, other);
    }
    pub(super) fn validate(&self) -> Result<()> {
        for entry in self.journal.values() {
            entry.validate()?;
        }
        let c = &self.catalog;
        let ids: HashSet<_> = c.ids.iter().copied().collect();
        let mut members = HashSet::new();
        if c.trash.iter().any(|id| !ids.contains(id))
            || c.trash.iter().collect::<HashSet<_>>().len() != c.trash.len()
            || ids.len() != c.ids.len()
            || ids.len() != self.titles.len()
            || match c.version {
                1 => {
                    !c.links.is_empty()
                        || c.legacy_groups.iter().any(|g| {
                            g.len() < 2
                                || g.iter().any(|id| !ids.contains(id) || !members.insert(id))
                        })
                }
                2 => !c.legacy_groups.is_empty() || !c.links.valid(&ids),
                _ => true,
            }
        {
            return Err("Некорректный каталог кинотеки".into());
        }
        if !c.links.valid_episodes(&self.titles) {
            return Err("Проверьте привязки серий в «Порядке показа»".into());
        }
        for id in ids {
            let t = self.titles.get(&id).ok_or("Тайтл отсутствует")?;
            if t.id != id {
                return Err("UUID тайтла не совпадает".into());
            }
            t.validate()?;
        }
        Ok(())
    }
}
pub(super) fn cover_paths(
    root: &std::path::Path,
    id: Uuid,
    trash: bool,
    digest: Option<&str>,
) -> impl Iterator<Item = std::path::PathBuf> {
    let dir = title_dir(id, trash);
    let paths = match digest {
        Some(digest) => [
            Some(format!("{dir}/cover-{digest}.webp")),
            Some(format!("{dir}/cover-{digest}.png")),
        ],
        None => [Some(format!("{dir}/cover.png")), None],
    };
    paths
        .into_iter()
        .flatten()
        .filter_map(move |path| checked_path(root, &path).ok())
}

fn title_dir(id: Uuid, trash: bool) -> String {
    format!(
        "{}/{id}",
        if trash {
            ".dreamlist/trash/titles"
        } else {
            "titles"
        }
    )
}
fn manifest_path(id: Uuid, trash: bool) -> String {
    format!("{}/title.json", title_dir(id, trash))
}
const MOVE_FILE: &str = ".dreamlist/title-move.json";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TitleMove {
    library: crate::domain::ids::LibraryId,
    id: Uuid,
    trash: bool,
    hash: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    purge: bool,
}
impl Library {
    fn finish_title_move(&self) -> Result<()> {
        let journal = checked_path(self.root(), MOVE_FILE)?;
        if !journal.try_exists()? {
            return Ok(());
        }
        let m: TitleMove = serde_json::from_slice(&fs::read(&journal)?)?;
        if m.library != self.manifest().id {
            return Err("Операция принадлежит другой библиотеке".into());
        }
        if m.purge {
            let catalog: Catalog =
                serde_json::from_slice(&fs::read(checked_path(self.root(), CATALOG)?)?)?;
            if !m.trash || catalog.ids.contains(&m.id) {
                return Err("Каталог изменился во время удаления тайтла".into());
            }
            let source = checked_path(self.root(), &title_dir(m.id, true))?;
            let pending = checked_path(self.root(), &format!(".dreamlist/title-purge-{}", m.id))?;
            if source.try_exists()? {
                let manifest = checked_path(self.root(), &manifest_path(m.id, true))?;
                if pending.try_exists()? || transaction::hash_file(&manifest)? != m.hash {
                    return Err("Тайтл изменился во время удаления".into());
                }
                super::trash::rename_exclusive(&source, &pending)?;
                fs::File::open(source.parent().unwrap())?.sync_all()?;
                fs::File::open(pending.parent().unwrap())?.sync_all()?;
            }
            if pending.try_exists()? {
                fs::remove_dir_all(&pending)?;
                fs::File::open(pending.parent().unwrap())?.sync_all()?;
            }
            fs::remove_file(&journal)?;
            fs::File::open(journal.parent().unwrap())?.sync_all()?;
            return Ok(());
        }
        let from = checked_path(self.root(), &title_dir(m.id, !m.trash))?;
        let to = checked_path(self.root(), &title_dir(m.id, m.trash))?;
        let source = from.try_exists()?;
        if source == to.try_exists()? {
            return Err("Конфликт папок при перемещении тайтла".into());
        }
        let file = checked_path(
            self.root(),
            &manifest_path(m.id, if source { !m.trash } else { m.trash }),
        )?;
        if transaction::hash_file(&file)? != m.hash {
            return Err("Тайтл изменился во время перемещения".into());
        }
        if source {
            let parent = to.parent().unwrap();
            fs::create_dir_all(parent)?;
            fs::File::open(parent.parent().unwrap())?.sync_all()?;
            super::trash::rename_exclusive(&from, &to)?;
        }
        for dir in [from.parent().unwrap(), to.parent().unwrap()] {
            fs::File::open(dir)?.sync_all()?
        }
        fs::remove_file(&journal)?;
        fs::File::open(journal.parent().unwrap())?.sync_all()?;
        Ok(())
    }
    pub fn cinema(&self) -> Result<Cinema> {
        self.finish_title_move()?;
        let mut data = Cinema::default();
        let path = checked_path(self.root(), CATALOG)?;
        if !path.try_exists()? {
            self.refresh_cinema_review(&mut data)?;
            return Ok(data);
        }
        let bytes = fs::read(path)?;
        data.catalog = serde_json::from_slice(&bytes)?;
        if !matches!(data.catalog.version, 1 | 2) {
            return Err("Неизвестная версия кинотеки".into());
        }
        data.hashes
            .insert(CATALOG.into(), Some(transaction::hash(&bytes)));
        for id in &data.catalog.ids {
            let rel = manifest_path(*id, data.catalog.trash.contains(id));
            let bytes = fs::read(checked_path(self.root(), &rel)?)?;
            data.titles.insert(*id, serde_json::from_slice(&bytes)?);
            data.hashes.insert(rel, Some(transaction::hash(&bytes)));
        }
        let journal = checked_path(self.root(), JOURNAL)?;
        if journal.try_exists()? {
            let bytes = fs::read(journal)?;
            data.journal = serde_json::from_slice(&bytes)?;
            data.hashes
                .insert(JOURNAL.into(), Some(transaction::hash(&bytes)));
        }
        let universe_path = checked_path(self.root(), UNIVERSES)?;
        if universe_path.try_exists()? {
            let bytes = fs::read(universe_path)?;
            data.universes = serde_json::from_slice(&bytes)?;
            data.hashes
                .insert(UNIVERSES.into(), Some(transaction::hash(&bytes)));
        }
        let plans = checked_path(self.root(), PRIORITIES)?;
        if plans.try_exists()? {
            let bytes = fs::read(plans)?;
            data.plans = serde_json::from_slice(&bytes)?;
            data.hashes
                .insert(PRIORITIES.into(), Some(transaction::hash(&bytes)));
        }
        let numbers = checked_path(self.root(), SEASONS)?;
        if numbers.try_exists()? {
            let bytes = fs::read(numbers)?;
            data.season_numbers = serde_json::from_slice(&bytes)?;
            data.season_numbers
                .retain(|id, _| data.titles.get(id).is_some_and(|t| !t.film));
            data.hashes
                .insert(SEASONS.into(), Some(transaction::hash(&bytes)));
        }
        // Validate the files before reconciliation so an active replay cannot
        // hide an invalid manifest status or a malformed journal entry.
        data.validate()?;
        // Earlier versions stored the active round only in the viewing journal.
        for (id, profile) in &data.journal {
            if profile.replay_active
                && let Some(title) = data.titles.get_mut(id)
                && title.replay_ready()
            {
                title.status = REWATCHING;
            }
        }
        data.sync_replays();
        data.retain_planned();
        if data.catalog.version == 1 {
            if data.catalog.legacy_groups.is_empty() {
                data.catalog.version = 2;
            } else {
                data.legacy_preview = Links::legacy(&data.catalog.legacy_groups, &data.titles);
            }
        }
        for id in data.catalog.ids.clone() {
            data.refresh_cover_path(self.root(), id);
        }
        if !data.needs_link_upgrade() {
            self.refresh_cinema_review(&mut data)?;
        }
        Ok(data)
    }
    pub fn migrate_cinema_links(&self, old: &Cinema) -> Result<Cinema> {
        transaction::recover(self.root(), |_| {})?;
        self.ensure_readable()?;
        self.finish_title_move()?;
        let fresh = self.cinema()?;
        if !old.needs_link_upgrade() || fresh.hashes != old.hashes {
            return Err("Каталог Кинотеки изменился. Откройте библиотеку заново.".into());
        }
        let catalog_path = checked_path(self.root(), CATALOG)?;
        let original = fs::read(catalog_path)?;
        let expected = old
            .hashes
            .get(CATALOG)
            .cloned()
            .flatten()
            .ok_or("Каталог отсутствует")?;
        if transaction::hash(&original) != expected {
            return Err("Каталог Кинотеки изменился во время обновления.".into());
        }
        let mut next = fresh;
        next.catalog.version = 2;
        next.catalog.links = std::mem::take(&mut next.legacy_preview);
        if !next
            .catalog
            .legacy_groups
            .iter()
            .zip(&next.catalog.links.chronologies)
            .all(|(old, new)| *old == new.order)
            || next.catalog.legacy_groups.len() != next.catalog.links.chronologies.len()
        {
            return Err("Порядок старых связей не удалось сохранить.".into());
        }
        next.catalog.legacy_groups.clear();
        next.validate()?;
        let updated = serde_json::to_vec_pretty(&next.catalog)?;
        next.hashes
            .insert(CATALOG.into(), Some(transaction::hash(&updated)));
        super::compatibility::archive_before_upgrade(self.root())?;
        transaction::commit_checked(
            self.root(),
            vec![
                WriteFile {
                    path: LINKS_BACKUP.into(),
                    bytes: original,
                },
                WriteFile {
                    path: CATALOG.into(),
                    bytes: updated,
                },
            ],
            &HashMap::from([
                (LINKS_BACKUP.into(), None),
                (CATALOG.into(), Some(expected)),
            ]),
            |_| {},
        )?;
        self.refresh_cinema_review(&mut next)?;
        Ok(next)
    }

    pub fn copy_and_upgrade_cinema(
        &self,
        old: &Cinema,
        parent: &std::path::Path,
    ) -> Result<std::path::PathBuf> {
        transaction::recover(self.root(), |_| {})?;
        self.ensure_readable()?;
        if !old.needs_link_upgrade() || self.cinema()?.hashes != old.hashes {
            return Err("Каталог Кинотеки изменился. Откройте библиотеку заново.".into());
        }
        let parent = fs::canonicalize(parent)?;
        if !parent.is_dir() || parent.starts_with(self.root()) {
            return Err("Выберите папку вне текущей библиотеки.".into());
        }
        let name = self
            .root()
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("DreamList");
        super::compatibility::publish_copy(
            self.root(),
            &parent,
            &format!("{name} — копия"),
            true,
            |stage| {
                let library = Library::open_for_ui(stage)?;
                library.migrate_cinema_links(old)?;
                Ok(())
            },
        )
    }

    pub fn purge_cinema_title(&self, id: Uuid) -> Result<Cinema> {
        let current = self.cinema()?;
        if !current.catalog.trash.contains(&id) {
            return Err("Удалить навсегда можно только тайтл из корзины.".into());
        }
        let mut next = current.clone();
        next.catalog.ids.retain(|value| *value != id);
        next.catalog.trash.retain(|value| *value != id);
        next.titles.remove(&id);
        for chronology in &mut next.catalog.links.chronologies {
            chronology.order.retain(|value| *value != id);
            for work in &mut chronology.works {
                work.titles.retain(|value| *value != id);
            }
            chronology.works.retain(|work| !work.titles.is_empty());
        }
        next.catalog
            .links
            .chronologies
            .retain(|chronology| !chronology.works.is_empty());
        next.catalog.links.prune_crossovers();
        next.catalog.links.prune_episodes();
        self.save_cinema(&current, next, None)
    }

    pub fn save_cinema(
        &self,
        old: &Cinema,
        mut next: Cinema,
        cover: Option<(Uuid, Vec<u8>)>,
    ) -> Result<Cinema> {
        if old.needs_link_upgrade() || next.needs_link_upgrade() {
            return Err("Подтвердите обновление связей в Кинотеке.".into());
        }
        let current: crate::domain::model::LibraryManifest =
            serde_json::from_slice(&fs::read(checked_path(self.root(), "library.json")?)?)?;
        if current.id != self.manifest().id || current.version != self.manifest().version {
            return Err("Библиотека изменилась после открытия".into());
        }
        transaction::recover(self.root(), |_| {})?;
        self.ensure_readable()?;
        self.finish_title_move()?;
        let cover_id = cover.as_ref().map(|(id, _)| *id);
        let attachment = if let Some((id, bytes)) = cover {
            let digest = transaction::hash(&bytes);
            let title = next.titles.get_mut(&id).ok_or("Не найден тайтл обложки")?;
            title.cover = true;
            title.cover_digest = Some(digest.clone());
            let dir = title_dir(id, next.catalog.trash.contains(&id));
            let extension = if matches!(image::guess_format(&bytes), Ok(image::ImageFormat::WebP)) {
                "webp"
            } else {
                "png"
            };
            let path = format!("{dir}/cover-{digest}.{extension}");
            let target = checked_path(self.root(), &path)?;
            if target.try_exists()? {
                if transaction::hash_file(&target)? != digest {
                    return Err("Файл обложки изменён извне; перезапись запрещена".into());
                }
                None
            } else {
                Some(WriteFile { path, bytes })
            }
        } else {
            None
        };
        next.sync_replays();
        next.sync_plans(old);
        next.universes
            .prune(&old.catalog.links, &next.catalog.links, &next.titles);
        next.journal.retain(|id, _| next.titles.contains_key(id));
        next.season_numbers
            .retain(|id, _| next.titles.get(id).is_some_and(|t| !t.film));
        next.catalog.project_reviews.retain(|id, _| {
            next.titles.contains_key(id)
                || next.catalog.links.chronologies.iter().any(|c| c.id == *id)
        });
        next.validate()?;
        let registry = next.review_bytes(self.manifest().id)?;
        let mut files = vec![];
        let mut expected = HashMap::new();
        let mut add = |path: String, bytes: Vec<u8>| {
            expected.insert(path.clone(), old.hashes.get(&path).cloned().flatten());
            next.hashes
                .insert(path.clone(), Some(transaction::hash(&bytes)));
            files.push(WriteFile { path, bytes });
        };
        if Some(transaction::hash(&registry)) != old.hashes.get(review::PATH).cloned().flatten() {
            add(review::PATH.into(), registry);
        }
        if old.universes != next.universes {
            add(
                UNIVERSES.into(),
                serde_json::to_vec_pretty(&next.universes)?,
            );
        }
        if old.plans != next.plans {
            add(PRIORITIES.into(), serde_json::to_vec(&next.plans)?);
        }
        if old.journal != next.journal {
            add(JOURNAL.into(), serde_json::to_vec_pretty(&next.journal)?);
        }
        if old.season_numbers != next.season_numbers {
            add(
                SEASONS.into(),
                serde_json::to_vec_pretty(&next.season_numbers)?,
            );
        }
        if old.catalog != next.catalog {
            add(CATALOG.into(), serde_json::to_vec_pretty(&next.catalog)?);
        }
        for (id, t) in &next.titles {
            if old.titles.get(id) != Some(t) {
                add(
                    manifest_path(*id, next.catalog.trash.contains(id)),
                    serde_json::to_vec_pretty(t)?,
                );
            }
        }
        if let Some(file) = attachment {
            expected.insert(file.path.clone(), None);
            files.push(file)
        }
        let moves: Vec<_> = next
            .catalog
            .ids
            .iter()
            .filter(|id| old.catalog.trash.contains(id) != next.catalog.trash.contains(id))
            .copied()
            .collect();
        if moves.len() > 1 {
            return Err("Перемещайте тайтлы по одному".into());
        }
        let removed: Vec<_> = old
            .catalog
            .ids
            .iter()
            .filter(|id| !next.titles.contains_key(id))
            .copied()
            .collect();
        if !removed.is_empty() {
            if removed.len() != 1 || !moves.is_empty() || !old.catalog.trash.contains(&removed[0]) {
                return Err("Удаляйте тайтлы из корзины по одному.".into());
            }
            let id = removed[0];
            let path = manifest_path(id, true);
            let hash = old
                .hashes
                .get(&path)
                .cloned()
                .flatten()
                .ok_or("Неизвестное содержимое тайтла")?;
            if transaction::hash_file(&checked_path(self.root(), &path)?)? != hash {
                return Err("Тайтл изменился перед удалением.".into());
            }
            let movement = TitleMove {
                library: self.manifest().id,
                id,
                trash: true,
                hash,
                purge: true,
            };
            files.push(WriteFile {
                path: MOVE_FILE.into(),
                bytes: serde_json::to_vec(&movement)?,
            });
            expected.insert(MOVE_FILE.into(), None);
            next.hashes.remove(&path);
        }
        if let Some(id) = moves.first().copied() {
            let trash = next.catalog.trash.contains(&id);
            let old_path = manifest_path(id, !trash);
            let hash = old
                .hashes
                .get(&old_path)
                .cloned()
                .flatten()
                .ok_or("Неизвестное содержимое тайтла")?;
            if old.titles.get(&id) != next.titles.get(&id)
                || checked_path(self.root(), &title_dir(id, trash))?.try_exists()?
                || transaction::hash_file(&checked_path(self.root(), &old_path)?)? != hash
            {
                return Err("Исходный тайтл или назначение изменились".into());
            }
            let m = TitleMove {
                library: self.manifest().id,
                id,
                trash,
                hash: hash.clone(),
                purge: false,
            };
            files.push(WriteFile {
                path: MOVE_FILE.into(),
                bytes: serde_json::to_vec(&m)?,
            });
            expected.insert(MOVE_FILE.into(), None);
            next.hashes.remove(&old_path);
            next.hashes.insert(manifest_path(id, trash), Some(hash));
        }
        if !files.is_empty() {
            transaction::commit_checked(self.root(), files, &expected, |_| {})?;
            self.finish_title_move()?;
            for (id, previous) in &old.titles {
                if let Some(digest) = &previous.cover_digest
                    && next
                        .titles
                        .get(id)
                        .is_some_and(|t| t.cover_digest.as_ref() != Some(digest))
                {
                    for path in cover_paths(
                        self.root(),
                        *id,
                        next.catalog.trash.contains(id),
                        Some(digest),
                    ) {
                        if transaction::hash_file(&path).ok().as_ref() == Some(digest) {
                            let _ = fs::remove_file(path);
                        }
                    }
                }
            }
        }
        next.cover_paths.clone_from(&old.cover_paths);
        next.cover_paths
            .retain(|id, _| next.titles.get(id).is_some_and(|title| title.cover));
        let changed_covers: Vec<_> = next
            .titles
            .iter()
            .filter(|(id, title)| {
                title.cover
                    && (cover_id == Some(**id)
                        || moves.contains(id)
                        || old.titles.get(id).is_none_or(|previous| {
                            !previous.cover || previous.cover_digest != title.cover_digest
                        }))
            })
            .map(|(id, _)| *id)
            .collect();
        for id in changed_covers {
            next.refresh_cover_path(self.root(), id);
        }
        Ok(next)
    }
}
