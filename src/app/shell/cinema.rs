pub mod atlas;
mod bridge;
mod title_head;
mod title_text;

// Linear shared clock. Each group eases only inside its own interval.
fn part(p: f32, start: f32, end: f32) -> f32 {
    let x = ((p - start) / (end - start)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn shift<'a>(
    inner: impl Into<Element<'a, Message>>,
    x: f32,
    y: f32,
    opacity: f32,
) -> Element<'a, Message> {
    if opacity == 1. && x == 0. && y == 0. {
        inner.into()
    } else {
        motion(
            MotionFx::TitleShift(iced::Vector::new(x, y), opacity),
            inner,
        )
    }
}
fn cascade<'a>(
    inner: impl Into<Element<'a, Message>>,
    p: f32,
    editing: bool,
    delay: f32,
) -> Element<'a, Message> {
    let alpha = if editing {
        part(p, 0.30 + delay, 0.70 + delay)
    } else {
        1. - part(p, delay, 0.33 + delay)
    };
    shift(
        inner,
        0.,
        if editing { 16. } else { -16. } * (1. - alpha),
        alpha,
    )
}
mod displays;
pub(super) use displays::{CatalogCaptions, calendar_day};
mod episodes;
use crate::ui::card_layout::ViewMode;
mod priorities;
use crate::storage::cinema::{PlanEntry, Priority};
mod extras;
pub(super) fn replay_pulses() -> impl iced::futures::Stream<Item = Message> {
    iced::futures::stream::unfold((), |()| async {
        async_io::Timer::after(std::time::Duration::from_secs(1)).await;
        Some((msg(Action::ReplayPulse), ()))
    })
}
pub mod journal;
mod seasons;
use super::*;
use crate::domain::query::Direction;
use crate::storage::cinema::{
    CRITERIA, Cinema, DEFAULT_CATEGORIES, Links, PLANNED, ProjectStyle, REWATCHING, STATUSES,
    Title, WATCHED, WATCHING, neighbor,
};
use crate::ui::icons::Icon;
use crate::ui::labels;
use chrono::{Datelike, Local, NaiveDate};
use iced::{
    advanced::graphics::core::Bytes,
    widget::{Space, column, image::Handle, pick_list, text_editor, tooltip},
};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Copy)]
pub enum Field {
    Alias(usize),
    EpisodeLength(u32),
    Minutes,
    Name,
    LinkName,
    Season,
    Part,
    Date(ReleaseDate),
    Seen,
    Episodes,
    Release,
    Category,
}
#[derive(Debug, Clone, Copy)]
pub enum ReleaseDate {
    Premiere,
    End,
}
impl ReleaseDate {
    fn label(self) -> &'static str {
        match self {
            Self::Premiere => labels::PREM_ERA,
            Self::End => labels::POSLEDNYAYA_SERIYA,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TileTicket {
    Announcement,
    Priority,
}

#[derive(Debug, Clone)]
pub enum Action {
    Atlas(atlas::Command),
    Journal(journal::Command),
    Premiere(journal::Premiere),
    New,
    Open(Uuid),
    StartWatching(Uuid),
    MarkWatched(Uuid),
    Hover(Uuid, bool),
    HoverQuickWatch(Uuid, bool),
    RevealSeason(Uuid, f32),
    ListScrolled(f32, f32),
    Close,
    Back,
    Edit,
    Save,
    Discard,
    Stay,
    Links,
    FinishLinks(bool),
    ShowLinkOrder(bool),
    CrossoverTab,
    CrossoverView(bool),
    CrossoverSearch(String),
    CrossoverPicker(bool),
    CrossoverQuery(String),
    AddCrossover(Uuid),
    RemoveCrossover(Uuid),
    ExpandWork(Uuid),
    ToggleRail,
    HoverRail(bool),
    ToggleLinked(Uuid),
    ShortName(String),
    ChronologyName(String),
    LinkFinder(Option<LinkTarget>),
    AddLink(Uuid),
    Episodes(episodes::Edit),
    ToggleEpisode(Uuid, u32),
    EpisodePanel(bool),
    ScrollEpisodes(f32),
    RevealEpisodes(f32),
    EpisodeOffset(f32),
    MoveInOrder(Uuid, bool),
    UnlinkWork(Uuid),
    UnlinkPart(Uuid),
    ShowLinkUpgrade(bool),
    UpgradeLinks,
    PickUpgradeCopy,
    UpgradeCopy(Option<PathBuf>),
    UpgradeCopyReady(Result<Box<super::super::session::Session>, String>),
    OpenOtherLibrary,
    Cover,
    Attach,
    Picked(Uuid, Option<PathBuf>),
    CoverPrepared(Uuid, Result<DraftCover, String>),
    RemoveCover,
    SelectText(ViewText, text_editor::Action),
    DetailRatings(bool),
    ExtraSettings,
    ToggleReplay,
    HoverReplay(bool),
    ReplayPulse,
    AddAlias,
    SelectLength(u32),
    ScrollLengths(f32),
    LengthOffset(u32),
    JumpLength(String),
    EditLength(u32),
    RemoveLength(u32),
    EditAlias(Option<usize>),
    RemoveAlias(usize),
    EditDescription(text_editor::Action),
    Field(Field, String),
    Calendar(ReleaseDate),
    CalendarMonth(bool),
    CalendarDay(NaiveDate),
    Status(usize),
    Film(bool),
    Style(ProjectStyle),
    Upcoming(bool),
    Downloaded(bool),
    Favorite(Uuid, bool),
    SetPriority(Uuid, Option<Priority>),
    HideUnranked(bool),
    HoverAnnouncement(Uuid, bool),
    HoverUniverse(Uuid, bool),
    HoverTicket(Uuid, bool),
    HoverTileTicket(Uuid, TileTicket, bool),
    FilmWatched(bool),
    Rate(usize, u8),
    Query(String),
    RatingOperator(RatingOperator),
    RatingQuery(String),
    Category(Option<String>),
    Filter(Option<usize>),
    StatusExclusion(bool),
    MultiStatus(bool),
    WholeSeries(bool),
    FilterCover(Option<bool>),
    Section(FilterSection),
    Announcement(usize, Option<bool>),
    Year(Option<i32>),
    FilterDownloaded(bool),
    FilterFavorite(bool),
    Sort(CinemaSort),
    ReverseSort,
    ToggleFilters,
    OpenSort,
    ResetFilters,
    LinkQuery(String),
    Trash(Uuid, bool),
    RequestTrash(Uuid),
    CancelTrash,
    Saved(Result<Box<Cinema>, String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkTarget {
    Chronology,
    Parts(Uuid),
}

#[derive(Default)]
struct CrossoverPicker {
    query: String,
    matches: Vec<(String, Uuid)>,
}

struct LinkSettings {
    form: Option<episodes::Form>,
    pages: std::collections::HashMap<Uuid, usize>,
    original: Links,
    show_order: bool,
    crossovers: bool,
    active_filter: String,
    picker: Option<CrossoverPicker>,
    changed: bool,
    expanded: std::collections::HashSet<Uuid>,
    target: Option<LinkTarget>,
    query: String,
    name: String,
    error: String,
}

#[derive(Debug, Clone, Copy)]
pub enum ViewText {
    Title,
    Description,
}

#[derive(Debug, Clone)]
pub struct DraftCover {
    bytes: Bytes,
    preview: Handle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoverRequest {
    Picking(Uuid),
    Loading(Uuid),
}

impl DraftCover {
    fn read(path: &std::path::Path) -> Result<Self, String> {
        let bytes = Bytes::from(crate::storage::media_assets::compact_cover(path)?);
        let preview = Handle::from_bytes(bytes.clone());
        Ok(Self { bytes, preview })
    }
}
pub(super) enum CatalogCommand {
    Name { index: Option<usize>, name: String },
    Shift { index: usize, earlier: bool },
    Delete(usize),
}

#[derive(Debug, Clone)]
pub struct CatalogUpdate {
    data: Box<Cinema>,
    selection: Option<usize>,
    category: Option<String>,
}

fn msg(a: Action) -> Message {
    Message::Cinema(a)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CinemaSort {
    #[default]
    Updated,
    Premiere,
    Rating,
    Title,
    Priority,
}

impl CinemaSort {
    fn default_direction(self) -> Direction {
        match self {
            Self::Title => Direction::Ascending,
            _ => Direction::Descending,
        }
    }

    fn sort(self, titles: &mut [&Title], direction: Direction, data: &Cinema) {
        match self {
            Self::Priority => {
                titles.sort_by_cached_key(|t| {
                    (
                        std::cmp::Reverse(data.plans.get(&t.id).map_or(t.updated, |p| p.added)),
                        crate::domain::model::name_key(&t.name),
                    )
                });
                sort_titles_by(titles, direction, |t| data.priority(t.id))
            }
            Self::Updated => sort_titles_by(titles, direction, |t| Some(t.updated)),
            Self::Premiere => sort_titles_by(titles, direction, Title::premiere_date),
            Self::Rating => sort_titles_by(titles, direction, Title::score),
            Self::Title => sort_titles_by(titles, direction, |t| {
                Some(crate::domain::model::name_key(&t.name))
            }),
        }
    }
}

impl std::fmt::Display for CinemaSort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Updated => labels::DATA_IZMENENIYA,
            Self::Priority => "Приоритет",
            Self::Premiere => labels::PREM_ERA,
            Self::Rating => labels::REYTING,
            Self::Title => labels::NAZVANIE,
        })
    }
}

fn sort_titles_by<K: Ord>(
    titles: &mut [&Title],
    direction: Direction,
    key: impl Fn(&Title) -> Option<K>,
) {
    use std::cmp::Reverse;
    match direction {
        Direction::Ascending => titles.sort_by_cached_key(|t| {
            let value = key(t);
            (value.is_none(), value)
        }),
        Direction::Descending => titles.sort_by_cached_key(|t| {
            let value = key(t);
            (value.is_none(), Reverse(value))
        }),
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum RatingOperator {
    Less,
    LessOrEqual,
    #[default]
    Equal,
    GreaterOrEqual,
    Greater,
}

impl RatingOperator {
    const ALL: [Self; 5] = [
        Self::Less,
        Self::LessOrEqual,
        Self::Equal,
        Self::GreaterOrEqual,
        Self::Greater,
    ];

    fn matches(self, score: u16, threshold: u16) -> bool {
        match self {
            Self::Less => score < threshold,
            Self::LessOrEqual => score <= threshold,
            Self::Equal => score == threshold,
            Self::GreaterOrEqual => score >= threshold,
            Self::Greater => score > threshold,
        }
    }
}

impl std::fmt::Display for RatingOperator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Less => "<",
            Self::LessOrEqual => "≤",
            Self::Equal => "=",
            Self::GreaterOrEqual => "≥",
            Self::Greater => ">",
        })
    }
}

fn rating_threshold(value: &str) -> Option<u16> {
    let value = value.trim();
    let (whole, tenth) = value.split_once(['.', ',']).unwrap_or((value, ""));
    let whole = whole.parse::<u16>().ok()?;
    let tenth = match tenth.as_bytes() {
        [] => 0,
        [digit @ b'0'..=b'9'] => u16::from(*digit - b'0'),
        _ => return None,
    };
    (whole <= 10)
        .then(|| whole * 10 + tenth)
        .filter(|score| *score <= 100)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum FilterSection {
    #[default]
    Sort,
    Status,
    Announcements,
    Rating,
}

const ANNOUNCEMENT_LABELS: [&str; 2] = ["Анонс тайтла", "Есть анонс в проекте"];

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
struct Year(Option<i32>);
impl std::fmt::Display for Year {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            None => f.write_str("Любой год"),
            Some(y) => write!(f, "{y}"),
        }
    }
}

const COVER_OPTIONS: [Option<bool>; 3] = [None, Some(true), Some(false)];

fn cover_label(value: Option<bool>) -> &'static str {
    match value {
        None => "Авто",
        Some(true) => "С обложкой",
        Some(false) => "Без обложки",
    }
}

#[derive(Default, Debug)]
struct StatusSelection {
    // In click order, so switching back to single selection keeps the latest choice.
    items: Vec<usize>,
    multi: bool,
}

#[derive(Debug)]
struct StatusFilter {
    premiere: journal::Premiere,
    shown: StatusSelection,
    hidden: StatusSelection,
    announcements: [Option<bool>; 2],
    year: Option<i32>,
    excluding: bool,
    whole_series: bool,
    cover: Option<bool>,
}

impl Default for StatusFilter {
    fn default() -> Self {
        Self {
            premiere: Default::default(),
            shown: Default::default(),
            hidden: StatusSelection {
                multi: true,
                ..Default::default()
            },
            announcements: [None; 2],
            year: None,
            excluding: false,
            whole_series: false,
            cover: None,
        }
    }
}
impl StatusFilter {
    fn excludes_series(&self) -> bool {
        self.excluding && self.whole_series && !self.hidden.items.is_empty()
    }

    fn selection(&self) -> &StatusSelection {
        if self.excluding {
            &self.hidden
        } else {
            &self.shown
        }
    }
    fn selection_mut(&mut self) -> &mut StatusSelection {
        if self.excluding {
            &mut self.hidden
        } else {
            &mut self.shown
        }
    }
    fn selected(&self, status: usize) -> bool {
        self.selection().items.contains(&status)
    }
    fn set_multi(&mut self, enabled: bool) {
        let selection = self.selection_mut();
        selection.multi = enabled;
        if !enabled && selection.items.len() > 1 {
            let last = selection.items.len() - 1;
            selection.items.drain(..last);
        }
    }
    fn matches(&self, title: &Title, project: bool) -> bool {
        let status_ok =
            self.selection().items.is_empty() || (self.selected(title.status) != self.excluding);
        status_ok
            && self.premiere.matches(title)
            && self.announcements[0].is_none_or(|v| title.upcoming == v)
            && self.announcements[1].is_none_or(|v| project == v)
            && self.year.is_none_or(|year| {
                title
                    .release_years()
                    .is_some_and(|span| span.contains(&year))
            })
    }

    fn announcements(&self) -> impl Iterator<Item = (usize, String)> + '_ {
        self.announcements
            .iter()
            .zip(ANNOUNCEMENT_LABELS)
            .enumerate()
            .filter_map(|(i, (enabled, label))| {
                enabled.map(|v| {
                    (
                        i,
                        if v {
                            label.into()
                        } else {
                            format!("Кроме: {label}")
                        },
                    )
                })
            })
    }

    fn select(&mut self, status: Option<usize>) {
        let selection = self.selection_mut();
        let Some(i) = status else {
            selection.items.clear();
            return;
        };
        if i >= STATUSES.len() {
            return;
        }
        if let Some(pos) = selection.items.iter().position(|v| *v == i) {
            selection.items.remove(pos);
        } else {
            if !selection.multi {
                selection.items.clear();
            }
            selection.items.push(i);
        }
    }

    fn has_selection(&self) -> bool {
        self.premiere != journal::Premiere::All
            || self.cover.is_some()
            || self.year.is_some()
            || self.announcements.iter().any(Option::is_some)
            || !self.selection().items.is_empty()
    }
}

#[derive(Default)]
pub(super) struct State {
    atlas: atlas::Atlas,
    panel: Option<journal::Panel>,
    return_panel: Option<journal::Panel>,
    undo: Option<journal::Undo>,
    pending_undo: Option<journal::Undo>,
    undoing: bool,
    announced: std::cell::OnceCell<std::collections::HashSet<Uuid>>,
    blocked: std::cell::OnceCell<std::collections::HashSet<Uuid>>,
    data: Cinema,
    ordered_ids: std::cell::OnceCell<Vec<Uuid>>,
    tile_captions: std::cell::RefCell<HashMap<Uuid, TileCaption>>,
    ticket_text_width: std::cell::OnceCell<f32>,
    announcement_widths: [std::cell::OnceCell<f32>; 2],
    priority_widths: [std::cell::OnceCell<f32>; 3],
    counts: std::cell::OnceCell<HashMap<String, usize>>,
    pub(super) load_error: String,
    query: String,
    rating_operator: RatingOperator,
    rating_query: String,
    pub(super) category: Option<String>,
    filter: StatusFilter,
    downloaded_only: bool,
    favorites_only: bool,
    announcement_reveal: Transition,
    universe_hover: Transition,
    ticket_reveal: Transition,
    ticket_star: Transition,
    tile_tickets: HashMap<(Uuid, TileTicket), Transition>,
    sort: CinemaSort,
    sort_direction: Direction,
    hide_unranked: bool,
    filters_open: bool,
    section: FilterSection,
    filter_reveal: Option<Instant>,
    years: std::cell::OnceCell<Vec<Year>>,
    episode_offset: f32,
    editor_strip: bridge::StripPosition,
    episode_panel: bool,
    replay_marks: std::cell::OnceCell<std::collections::BTreeSet<u32>>,
    replay_next: std::cell::OnceCell<Option<u32>>,
    replay_counts: std::cell::RefCell<HashMap<Uuid, usize>>,
    episode_extras: std::cell::OnceCell<episodes::Extras>,
    neighbors: std::cell::OnceCell<Option<seasons::Neighbors>>,
    episode_motion: Transition,
    replay_hint: Transition,
    replay_hover: bool,
    list_offset: f32,
    list_header_height: f32,
    suggestion_seed: u128,
    home_counts: std::cell::OnceCell<[usize; 5]>,
    home_captions: [std::cell::RefCell<NoteCaption>; 2],
    home_choices: std::cell::OnceCell<[Option<Uuid>; 2]>,
    #[cfg(test)]
    pub(super) header_save_preview: bool,
    format_motion: Transition,
    mode_progress: Option<f32>,
    tile_motion: std::collections::HashMap<Uuid, Transition>,
    quick_hover: Option<Uuid>,
    current: Option<Uuid>,
    trail: Vec<Uuid>,
    draft: Option<Title>,
    viewed_title: text_editor::Content,
    description_editor: text_editor::Content,
    detail_ratings: bool,
    extra_settings: bool,
    aliases: Vec<String>,
    minutes: String,
    lengths: BTreeMap<u32, String>,
    length_selection: u32,
    length_offset: u32,
    length_jump: String,
    editing_alias: Option<usize>,
    draft_links: Links,
    pub(super) rail_hidden: bool,
    rail_motion: Transition,
    rail_label: Transition,
    expanded_episodes: std::collections::HashSet<Uuid>,
    season: String,
    part: String,
    related_open: bool,
    related_motion: Transition,
    short_name: String,
    seen: String,
    seen_edited: bool,
    total_edited: bool,
    total: String,
    dates: [String; 2],
    calendar: Option<(ReleaseDate, NaiveDate)>,
    draft_cover: Option<DraftCover>,
    cover_request: Option<CoverRequest>,
    link_settings: Option<LinkSettings>,
    upgrade_prompt: bool,
    upgrade_error: String,
    pending_exit: Option<Intent>,
    dirty: bool,
    trash_confirmation: Option<Uuid>,
    save_notice: Option<&'static str>,
    film_watched: bool,
    error: String,
    pub(super) saving: bool,
}
impl State {
    pub(super) fn switching(&self, a: &Action) -> Option<(bool, usize, usize)> {
        let index = |name: &Option<String>| {
            self.data
                .catalog
                .categories
                .iter()
                .position(|n| Some(n) == name.as_ref())
                .map_or(0, |i| i + 1)
        };
        match a {
            Action::Category(name) => Some((false, index(&self.category), index(name))),
            Action::Section(v) => Some((true, self.section as usize, *v as usize)),
            _ => None,
        }
    }

    pub(super) fn optimization_snapshot(&self) -> Cinema {
        self.data.clone()
    }

    pub(super) fn exchange_conditions(&self) -> Vec<String> {
        let mut out: Vec<_> = STATUSES
            .into_iter()
            .enumerate()
            .filter(|(i, _)| self.filter.selected(*i))
            .map(|(_, name)| {
                if self.filter.excluding {
                    format!("Кроме: {name}")
                } else {
                    name.to_owned()
                }
            })
            .collect();
        if self.filter.premiere != journal::Premiere::All {
            out.push(self.filter.premiere.to_string());
        }
        out.extend(self.filter.announcements().map(|(_, label)| label));
        if let Some(y) = self.filter.year {
            out.push(format!("Год выпуска {y}"))
        }
        if self.hide_unranked {
            out.push("Только с приоритетом".into());
        }
        if self.favorites_only {
            out.push("Избранное".into())
        }
        if self.filter.cover.is_some() {
            out.push(cover_label(self.filter.cover).into());
        }
        if self.filter.excludes_series() {
            out.push("Исключать сериал целиком".into());
        }
        if self.downloaded_only {
            out.push("Скачано".into())
        }
        if !self.rating_query.trim().is_empty() {
            out.push(format!(
                "Оценка {} {}",
                self.rating_operator,
                self.rating_query.trim()
            ))
        }
        if !self.query.trim().is_empty() {
            out.push(format!("Поиск: {}", self.query.trim()))
        }
        out
    }

    // Only conditions that affect the result should animate the grid.
    fn grid_transition_key(&self) -> String {
        let f = &self.filter;
        let statuses = f.selection().items.as_slice();
        format!(
            "{:?}",
            (
                (!self.rating_query.trim().is_empty()).then_some(self.rating_operator),
                &self.category,
                (
                    statuses,
                    f.excluding && !statuses.is_empty(),
                    f.excludes_series(),
                    f.cover,
                    f.premiere,
                    f.announcements,
                    f.year
                ),
                self.downloaded_only,
                self.favorites_only,
                self.sort,
                self.hide_unranked,
                self.sort_direction
            )
        )
    }

    fn announced_projects(&self) -> &std::collections::HashSet<Uuid> {
        self.announced
            .get_or_init(|| self.data.titles_in_announced_projects())
    }

    fn filtered_titles(&self) -> impl Iterator<Item = &Title> {
        let needle = crate::domain::model::name_key(&self.query);
        let rating = rating_threshold(&self.rating_query);
        let chronology_matches: std::collections::HashSet<_> = self
            .data
            .links()
            .chronologies
            .iter()
            .filter(|chronology| {
                !needle.is_empty()
                    && crate::domain::model::name_key(&chronology.name).contains(&needle)
            })
            .flat_map(|chronology| chronology.order.iter().copied())
            .collect();
        let projects = self.filter.announcements[1]
            .is_some()
            .then(|| self.announced_projects());
        // Inspect all active parts before applying search, year or other card filters.
        let mut excluded = std::collections::HashSet::new();
        if self.filter.excludes_series() {
            for work in self.data.links().chronologies.iter().flat_map(|c| &c.works) {
                if work.titles.len() > 1
                    && work.titles.iter().any(|id| {
                        self.data
                            .titles
                            .get(id)
                            .is_some_and(|t| self.filter.selected(t.status))
                            && !self.data.catalog.trash.contains(id)
                    })
                {
                    excluded.extend(work.titles.iter().copied());
                }
            }
        }
        self.data.active_titles().filter(move |t| {
            !excluded.contains(&t.id)
                && self
                    .filter
                    .matches(t, projects.is_some_and(|ids| ids.contains(&t.id)))
                // Use the same cached file lookup as the poster. A missing file
                // can leave the manifest flag set while the tile shows a placeholder.
                && self.filter.cover.is_none_or(|v| self.data.cover_path(t.id).is_some() == v)
                && (!self.hide_unranked || self.data.priority(t.id).is_some())
                && (!self.downloaded_only || t.downloaded)
                && (!self.favorites_only || t.favorite)
                && self.category.as_ref().is_none_or(|cat| cat == &t.category)
                && (self.rating_query.trim().is_empty()
                    || rating.zip(t.score()).is_some_and(|(threshold, score)| {
                        self.rating_operator.matches(score, threshold)
                    }))
                && (needle.is_empty()
                    || chronology_matches.contains(&t.id)
                    || self.data.matches_alias(t.id, &needle)
                    || crate::domain::model::name_key(&t.name).contains(&needle))
        })
    }

    pub(super) fn collapse_filters(&mut self) {
        self.filters_open = false;
        self.filter_reveal = None;
        self.clear_tile_hover();
    }

    pub(super) fn list_order(&self) -> (CinemaSort, Direction) {
        (self.sort, self.sort_direction)
    }

    pub(super) fn sorted_ids(&self) -> &[Uuid] {
        self.ordered_ids.get_or_init(|| {
            let mut titles = self.filtered_titles().collect::<Vec<_>>();
            self.sort.sort(&mut titles, self.sort_direction, &self.data);
            titles.into_iter().map(|title| title.id).collect()
        })
    }

    fn category_counts(&self) -> &HashMap<String, usize> {
        self.counts.get_or_init(|| {
            let mut counts = HashMap::new();
            for title in self.data.active_titles() {
                *counts.entry(title.category.clone()).or_default() += 1;
            }
            counts
        })
    }

    fn viewing_progress(&self, t: &Title) -> String {
        let (seen, total) = self.viewing_counts(t);
        format_progress(seen, total)
    }

    fn viewing_counts(&self, t: &Title) -> (u32, Option<u32>) {
        if t.status == REWATCHING
            && let Some(profile) = self.data.journal.get(&t.id)
        {
            // Tile and home previews may render on every frame of an animation.
            let count = *self
                .replay_counts
                .borrow_mut()
                .entry(t.id)
                .or_insert_with(|| profile.replay_marks_through(t.seen).len());
            return (count as u32, Some(t.seen));
        }
        let (seen, total) = progress_counts(t);
        // The next episode is a display horizon only. Leave the stored total unknown.
        (
            seen,
            total.or_else(|| (seen > 0).then(|| seen.saturating_add(1))),
        )
    }

    pub(super) fn replace_data(&mut self, data: Cinema) {
        self.atlas.changed(&self.data, &data);
        self.announced.take();
        self.home_counts.take();
        self.home_choices.take();
        self.blocked.take();
        self.undo = None;
        self.replay_counts.get_mut().clear();
        // Apply on successful save, including Undo. Failed writes leave the strip intact.
        if let Some(id) = self.current
            && self
                .data
                .titles
                .get(&id)
                .is_some_and(|t| t.status == REWATCHING)
                != data.titles.get(&id).is_some_and(|t| t.status == REWATCHING)
        {
            self.episode_offset = 0.;
            self.replay_hint = Transition::default();
        }
        self.data = data;
        for panel in self.panel.iter_mut().chain(&mut self.return_panel) {
            panel.invalidate_views();
        }
        self.replay_marks.take();
        self.replay_next.take();
        self.episode_extras.take();
        self.neighbors.take();
        self.ordered_ids.take();
        self.counts.take();
        self.years.take();
        self.tile_captions.get_mut().clear();
        self.tile_tickets.retain(|(id, kind), _| {
            self.data.titles.get(id).is_some_and(|t| match kind {
                TileTicket::Announcement => t.upcoming,
                TileTicket::Priority => t.status == PLANNED && self.data.priority(*id).is_some(),
            })
        });
    }
    pub(super) fn filter_targets(&self, targets: &mut Vec<Focus>) {
        if !self.filters_open {
            return;
        }
        use FilterSection::*;
        targets.extend([Sort, Status, Announcements, Rating].map(Focus::CinemaSection));
        match self.section {
            Status => {
                targets.extend([Focus::StatusMode, Focus::StatusMulti]);
                if self.filter.excluding {
                    targets.push(Focus::WholeSeries);
                }
                targets.extend((0..STATUSES.len()).map(Focus::StatusChoice));
            }
            Rating => {
                targets.extend(COVER_OPTIONS.map(Focus::CinemaCover));
                targets.extend(RatingOperator::ALL.map(Focus::CinemaRating));
                targets.push(Focus::RatingInput);
            }
            _ => {}
        }
    }
    pub(super) fn filter_action(&self, focus: &Focus) -> Option<Message> {
        if !self.filters_open {
            return None;
        }
        Some(msg(match *focus {
            Focus::CinemaSection(v) => Action::Section(v),
            Focus::CinemaCover(v) if self.section == FilterSection::Rating => {
                Action::FilterCover(v)
            }
            Focus::CinemaRating(v) if self.section == FilterSection::Rating => {
                Action::RatingOperator(v)
            }
            Focus::StatusMode if self.section == FilterSection::Status => {
                Action::StatusExclusion(!self.filter.excluding)
            }
            Focus::StatusMulti if self.section == FilterSection::Status => {
                Action::MultiStatus(!self.filter.selection().multi)
            }
            Focus::WholeSeries
                if self.section == FilterSection::Status && self.filter.excluding =>
            {
                Action::WholeSeries(!self.filter.whole_series)
            }
            Focus::StatusChoice(i) if self.section == FilterSection::Status => {
                Action::Filter(Some(i))
            }
            _ => return None,
        }))
    }
    fn status_mode(&self, shell: &Shell) -> Element<'static, Message> {
        let choice = |label: &'static str, exclude: bool| {
            let active = self.filter.excluding == exclude;
            let focused = !active && shell.keyboard_focus && shell.focus == Some(Focus::StatusMode);
            shell.accessible_control(
                format!("cinema-mode-{exclude}"),
                &format!("{label}{}", if active { ", выбрано" } else { "" }),
                true,
                msg(Action::StatusExclusion(exclude)),
                button(container(text(label).size(13)).center_x(Fill))
                    .width(Fill)
                    .padding([7, 4])
                    .style(move |t, s| filters::segment_style(t, s, active, focused))
                    .on_press(if active {
                        Message::Noop
                    } else {
                        msg(Action::StatusExclusion(exclude))
                    }),
            )
        };
        container(
            row![
                choice(labels::POKAZAT, false),
                choice(labels::ISKLYUCHIT, true)
            ]
            .spacing(3),
        )
        .padding(3)
        .width(Fill)
        .style(tokens::card_frame)
        .into()
    }

    fn status_choices(&self, shell: &Shell) -> Element<'static, Message> {
        let excluding = self.filter.excluding;
        let selection = self.filter.selection();
        let count = selection.items.len();
        let summary = match count {
            0 => "Все статусы".to_owned(),
            _ if excluding => format!("Исключено · {count}"),
            _ => format!("Выбрано · {count}"),
        };
        let mode = column![
            row![
                filters::heading(Icon::Eye, "Режим"),
                Space::new().width(Fill),
                text(summary).size(12).style(|t: &iced::Theme| text::Style {
                    color: Some(tokens::muted(t.palette().background.r >= 0.5))
                })
            ]
            .align_y(iced::Alignment::Center),
            self.status_mode(shell),
            shell.accessible_control(
                "cinema-status-multi".into(),
                if selection.multi {
                    "Мультивыбор включён. Перейти к одному статусу"
                } else {
                    "Один статус. Включить мультивыбор"
                },
                true,
                msg(Action::MultiStatus(!selection.multi)),
                filters::paired_choice(
                    "status-selection-mode",
                    selection.multi,
                    (shell.keyboard_focus && shell.focus == Some(Focus::StatusMulti))
                        .then_some(!selection.multi),
                    Some(msg(Action::MultiStatus(!selection.multi))),
                    [
                        (
                            Icon::Check,
                            if count > 1 {
                                "Оставить последний выбранный статус"
                            } else {
                                "Выбирать один статус"
                            }
                        ),
                        (Icon::MatchAll, "Выбирать несколько статусов"),
                    ],
                    ["Один статус", "Мультивыбор"],
                )
            )
        ]
        .extend(excluding.then(|| {
            let checked = self.filter.whole_series;
            let focused = shell.keyboard_focus && shell.focus == Some(Focus::WholeSeries);
            Element::from(crate::ui::tooltip::hint(
                shell.accessible_control(
                    "cinema-whole-series".into(),
                    if checked {
                        "Весь сериал выбран. Исключать только отдельные части"
                    } else {
                        "Исключать сериал целиком"
                    },
                    true,
                    msg(Action::WholeSeries(!checked)),
                    button(
                        row![
                            if checked {
                                Icon::CircleCheck
                            } else {
                                Icon::StackLayers
                            }
                            .view()
                            .width(16)
                            .height(16),
                            text("Весь сериал").size(13)
                        ]
                        .align_y(iced::Alignment::Center)
                        .spacing(8),
                    )
                    .padding([6, 10])
                    .width(Fill)
                    .style(move |t, s| filters::style(t, s, checked, focused))
                    .on_press(msg(Action::WholeSeries(!checked))),
                ),
                "Скрыть весь сериал, если хотя бы один сезон имеет выбранный статус",
                tooltip::Position::Bottom,
            ))
        }))
        .spacing(if excluding { 7 } else { 14 })
        .width(iced::Length::FillPortion(5));
        let mut choices = column![].spacing(2).width(iced::Length::FillPortion(6));
        for (i, (label, glyph)) in STATUSES
            .into_iter()
            .zip([
                Icon::CalendarDays,
                Icon::CirclePlay,
                Icon::CircleCheck,
                Icon::CirclePause,
                Icon::CircleStop,
                Icon::Repeat,
            ])
            .enumerate()
        {
            let active = self.filter.selected(i);
            let excluded = active && excluding;
            let mark = if excluding {
                Icon::CircleMinus
            } else {
                Icon::Check
            };
            let tint = move |t: &iced::Theme| {
                if excluded {
                    confirm::accent(t.palette().background.r >= 0.5, Tone::Danger)
                } else if active {
                    t.palette().primary
                } else {
                    t.palette().text
                }
            };
            let icon = move |g: Icon| {
                g.view()
                    .width(16)
                    .height(16)
                    .opacity(if active { 1. } else { 0.72 })
                    .style(move |t, _| iced::widget::svg::Style {
                        color: Some(tint(t)),
                    })
            };
            let mut line = row![icon(glyph), text(label).size(13).width(Fill)]
                .spacing(9)
                .align_y(iced::Alignment::Center);
            if active {
                line = line.push(icon(mark));
            }
            let focused = shell.keyboard_focus && shell.focus == Some(Focus::StatusChoice(i));
            let choice = button(line)
                .width(Fill)
                .height(28)
                .padding([6, 10])
                .style(move |t, s| {
                    let mut style = filters::style(t, s, active, focused);
                    if !active && !focused {
                        style.border.width = 0.;
                    }
                    if excluded {
                        let color = tint(t);
                        style.text_color = color;
                        if !focused {
                            style.border.color = color.scale_alpha(0.32);
                        }
                        style.background = Some(
                            color
                                .scale_alpha(if s == button::Status::Hovered {
                                    0.18
                                } else {
                                    0.11
                                })
                                .into(),
                        );
                    }
                    style
                })
                .on_press(msg(Action::Filter(Some(i))));
            choices = choices.push(shell.accessible_control(
                format!("cinema-status-{i}"),
                &format!(
                    "{label}{}",
                    if excluded {
                        ", исключено"
                    } else if active {
                        ", выбрано"
                    } else {
                        ""
                    }
                ),
                true,
                msg(Action::Filter(Some(i))),
                choice,
            ));
        }
        row![
            filters::reveal(self.filter_reveal, 0, mode),
            iced::widget::rule::vertical(1),
            filters::reveal(self.filter_reveal, 90, choices)
        ]
        .align_y(iced::Alignment::Center)
        .spacing(16)
        .into()
    }
    fn cover_controls(&self, shell: &Shell) -> Element<'static, Message> {
        let mut options = row![].spacing(3);
        for value in COVER_OPTIONS {
            let label = cover_label(value);
            let active = self.filter.cover == value;
            let focused = shell.keyboard_focus && shell.focus == Some(Focus::CinemaCover(value));
            let action = msg(Action::FilterCover(value));
            options = options.push(
                shell.accessible_control(
                    match value {
                        None => "cinema-cover-auto",
                        Some(true) => "cinema-cover-present",
                        Some(false) => "cinema-cover-missing",
                    }
                    .into(),
                    &format!("Обложка, {label}{}", if active { ", выбрано" } else { "" }),
                    true,
                    action.clone(),
                    button(text(label).size(13))
                        .height(28)
                        .padding([6, 9])
                        .style(move |t, s| filters::segment_style(t, s, active, focused))
                        .on_press(if active { Message::Noop } else { action }),
                ),
            );
        }
        filter_line(Icon::Cover, "Обложка", options.into())
    }

    fn flag_controls(&self) -> Element<'static, Message> {
        row![
            filters::tile(
                labels::SKACHANO,
                Icon::Download,
                self.downloaded_only,
                false,
                Some(msg(Action::FilterDownloaded(!self.downloaded_only)))
            ),
            filters::tile(
                "Избранное",
                Icon::Star,
                self.favorites_only,
                false,
                Some(msg(Action::FilterFavorite(!self.favorites_only)))
            ),
        ]
        .spacing(8)
        .into()
    }

    fn filter_panel(&self, shell: &Shell) -> Element<'_, Message> {
        use FilterSection::*;
        // Each status needs a 28px row and a 2px gap, plus panel padding.
        let height = FILTER_HEIGHT.max(30. * STATUSES.len() as f32 + 24.);
        let menu = filter_sections(
            shell,
            "cinema-filter-options",
            height,
            self.section,
            [
                (Sort, Icon::Sort, "Сортировка", 0),
                (
                    Status,
                    Icon::CirclePlay,
                    "Статусы",
                    self.filter.selection().items.len(),
                ),
                (
                    Announcements,
                    Icon::CalendarDays,
                    "Анонсы",
                    self.filter.announcements.iter().flatten().count()
                        + usize::from(self.filter.premiere != journal::Premiere::All),
                ),
                (
                    Rating,
                    Icon::Star,
                    "Оценка и отметки",
                    usize::from(self.filter.cover.is_some())
                        + self.downloaded_only as usize
                        + self.favorites_only as usize
                        + usize::from(!self.rating_query.trim().is_empty()),
                ),
            ],
            |section| msg(Action::Section(section)),
            |section| shell.keyboard_focus && shell.focus == Some(Focus::CinemaSection(section)),
        );
        let invalid_rating =
            !self.rating_query.trim().is_empty() && rating_threshold(&self.rating_query).is_none();
        let reveal = self.filter_reveal;
        let options = match self.section {
            Status => column![self.status_choices(shell)],
            Announcements => {
                let mut lines = row![].spacing(12);
                for (i, name) in ANNOUNCEMENT_LABELS.into_iter().enumerate() {
                    let mut choices = row![].spacing(8);
                    for (label, glyph, value) in [
                        ("Все", Icon::StackLayers, None),
                        ("Только", Icon::CircleCheck, Some(true)),
                        ("Искл.", Icon::CircleMinus, Some(false)),
                    ] {
                        choices = choices.push(filters::tile(
                            label,
                            glyph,
                            self.filter.announcements[i] == value,
                            false,
                            Some(msg(Action::Announcement(i, value))),
                        ));
                    }
                    lines = lines.push(filters::reveal(
                        reveal,
                        i as u64 * 45,
                        column![
                            filters::heading(
                                if i == 0 {
                                    Icon::CalendarDays
                                } else {
                                    Icon::StackLayers
                                },
                                name
                            ),
                            choices
                        ]
                        .spacing(9)
                        .width(Fill),
                    ));
                }
                column![
                    lines,
                    filters::reveal(
                        reveal,
                        90,
                        filter_line(
                            Icon::Clock,
                            "Премьера анонса",
                            motion(
                                MotionFx::Menu,
                                pick_list(
                                    journal::Premiere::ALL,
                                    Some(self.filter.premiere),
                                    |v| msg(Action::Premiere(v))
                                )
                                .style(tokens::dropdown)
                                .menu_style(tokens::dropdown_menu)
                                .text_size(13)
                                .padding([8, 12])
                            )
                        )
                    )
                ]
            }
            Rating => {
                let mut operators = row![].spacing(3);
                for op in RatingOperator::ALL {
                    let active = self.rating_operator == op;
                    let focused =
                        shell.keyboard_focus && shell.focus == Some(Focus::CinemaRating(op));
                    let label = match op {
                        RatingOperator::Less => "Рейтинг меньше",
                        RatingOperator::LessOrEqual => "Рейтинг меньше или равен",
                        RatingOperator::Equal => "Рейтинг равен",
                        RatingOperator::GreaterOrEqual => "Рейтинг больше или равен",
                        RatingOperator::Greater => "Рейтинг больше",
                    };
                    operators = operators.push(
                        shell.accessible_control(
                            format!("cinema-rating-{op:?}"),
                            label,
                            true,
                            msg(Action::RatingOperator(op)),
                            button(container(text(op.to_string()).size(15)).center(32))
                                .padding(0)
                                .on_press(msg(Action::RatingOperator(op)))
                                .style(move |t, s| filters::style(t, s, active, focused)),
                        ),
                    );
                }
                column![
                    filters::reveal(reveal, 0, self.flag_controls()),
                    filters::reveal(reveal, 45, self.cover_controls(shell)),
                    filters::reveal(
                        reveal,
                        90,
                        filter_line(
                            Icon::ScoreBars,
                            labels::CINEMA_RATING_FILTER,
                            row![
                                operators,
                                motion(
                                    MotionFx::Invalid(invalid_rating),
                                    text_input(
                                        labels::CINEMA_RATING_PLACEHOLDER,
                                        &self.rating_query
                                    )
                                    .id("cinema-rating-input")
                                    .on_input(|value| msg(Action::RatingQuery(value)))
                                    .style(tokens::input)
                                    .width(100)
                                    .size(14)
                                    .padding(7)
                                ),
                                crate::ui::tooltip::hint(
                                    button(Icon::Close.view().width(15).height(15))
                                        .padding(8)
                                        .style(|t, s| filters::style(t, s, false, false))
                                        .on_press_maybe(
                                            (!self.rating_query.is_empty())
                                                .then(|| msg(Action::RatingQuery(String::new())))
                                        ),
                                    "Очистить оценку",
                                    tooltip::Position::Bottom
                                )
                            ]
                            .align_y(iced::Alignment::Center)
                            .spacing(10)
                            .into()
                        )
                    ),
                ]
                .extend(
                    invalid_rating.then(|| shell.validation_slot(labels::CINEMA_RATING_INVALID)),
                )
            }
            Sort => {
                let years = self.years.get_or_init(|| {
                    let mut unique = std::collections::BTreeSet::new();
                    for t in self.data.active_titles() {
                        if let Some(range) = t.release_years() {
                            unique.extend(range)
                        }
                    }
                    std::iter::once(Year(None))
                        .chain(unique.into_iter().rev().map(|y| Year(Some(y))))
                        .collect()
                });
                let year = motion(
                    MotionFx::Menu,
                    pick_list(years.as_slice(), Some(Year(self.filter.year)), |v| {
                        msg(Action::Year(v.0))
                    })
                    .style(tokens::dropdown)
                    .menu_style(tokens::dropdown_menu)
                    .width(146)
                    .text_size(14),
                );

                self.quick_sort(year, shell.size.width, shell.light_theme)
            }
        };
        let content = options.spacing(10);
        row![
            menu,
            container(crate::ui::effects::switch(
                true,
                self.section as usize,
                format!("{:?}", self.section),
                content
            ))
            .id("cinema-filter-statuses")
            .width(Fill)
            .center_y(height)
            .padding(12)
            .style(tokens::panel),
        ]
        .spacing(10)
        .into()
    }

    fn change_catalog(&self, command: CatalogCommand) -> Result<CatalogUpdate, String> {
        use crate::domain::model::{name_key, normalized_name};

        let mut data = Box::new(self.data.clone());
        let categories = &mut data.catalog.categories;
        let mut category = self.category.clone();
        let selection = match command {
            CatalogCommand::Name { index, name } => {
                let name = normalized_name(&name);
                if name.is_empty() {
                    return Err(labels::NAZVANIE_NE_MOZHET_BYT_PUSTYM.into());
                }
                let key = name_key(&name);
                if categories
                    .iter()
                    .enumerate()
                    .any(|(other, existing)| Some(other) != index && name_key(existing) == key)
                {
                    return Err(labels::KATEGORIYA_S_TAKIM_NAZVANIEM_UZHE.into());
                }
                if let Some(index) = index {
                    let current = categories
                        .get_mut(index)
                        .ok_or(labels::KATEGORIYA_OTSUTSTVUET)?;
                    for title in data
                        .titles
                        .values_mut()
                        .filter(|title| title.category == *current)
                    {
                        title.style = Some(title.project_style());
                        title.category.clone_from(&name);
                    }
                    if category.as_ref() == Some(current) {
                        category = Some(name.clone());
                    }
                    *current = name;
                } else {
                    categories.push(name);
                }
                index
            }
            CatalogCommand::Shift { index, earlier } => {
                if index >= categories.len() {
                    return Err(labels::KATEGORIYA_OTSUTSTVUET.into());
                }
                let adjacent = if earlier {
                    index.saturating_sub(1)
                } else {
                    (index + 1).min(categories.len() - 1)
                };
                categories.swap(index, adjacent);
                Some(adjacent)
            }
            CatalogCommand::Delete(index) => {
                let current = categories
                    .get(index)
                    .ok_or(labels::KATEGORIYA_OTSUTSTVUET)?;
                for title in data
                    .titles
                    .values_mut()
                    .filter(|title| title.category == *current)
                {
                    title.style = Some(title.project_style());
                    title.category.clear();
                }
                if category.as_ref() == Some(current) {
                    category = None;
                }
                categories.remove(index);
                None
            }
        };
        Ok(CatalogUpdate {
            data,
            selection,
            category,
        })
    }

    fn loading_cover(&self) -> bool {
        matches!(self.cover_request, Some(CoverRequest::Loading(_)))
    }

    pub(super) fn pulse_replay(&self) -> bool {
        self.episode_panel
            && !self.replay_hover
            && self.panel.is_none()
            && self.current.is_some_and(|id| {
                self.data.titles.get(&id).is_some_and(Title::replay_ready)
                    && self.replay(id).is_none()
            })
            && !self.data.needs_link_upgrade()
    }
    pub(super) fn animating(&self) -> bool {
        self.mode_progress.is_some()
            || self.episode_motion.active()
            || self.replay_hint.active()
            || self.rail_motion.active()
            || self.rail_label.active()
            || self.related_motion.active()
            || self.format_motion.active()
            || self.announcement_reveal.active()
            || self.universe_hover.active()
            || self.ticket_reveal.active()
            || self.ticket_star.active()
            || self.tile_tickets.values().any(Transition::active)
            || self
                .tile_motion
                .iter()
                .any(|(id, t)| self.quick_hover != Some(*id) && t.active())
    }

    pub(super) fn tick(&mut self, seconds: f32) {
        if let Some(p) = self.mode_progress {
            let step = seconds.max(0.) / 0.84;
            self.mode_progress = if self.draft.is_some() {
                (p + step < 1.).then_some(p + step)
            } else {
                if p <= step {
                    self.release_editor_rows();
                }
                (p > step).then_some(p - step)
            };
        }
        self.episode_motion.tick(seconds);
        self.replay_hint.tick(seconds);
        self.rail_motion.tick(seconds);
        self.rail_label.tick(seconds);
        self.related_motion.tick(seconds);
        self.format_motion.tick(seconds);
        self.announcement_reveal.tick(seconds);
        self.universe_hover.tick(seconds);
        self.ticket_reveal.tick(seconds);
        self.ticket_star.tick(seconds);
        self.tile_tickets.retain(|_, motion| {
            motion.tick(seconds);
            motion.active() || motion.value() > 0.
        });
        self.tile_motion.retain(|id, motion| {
            if self.quick_hover != Some(*id) {
                motion.tick(seconds);
            }
            motion.active() || motion.value() > 0.
        });
    }

    pub(super) fn clear_tile_hover(&mut self) {
        self.quick_hover = None;
        self.tile_motion.clear();
        self.tile_tickets.clear();
    }

    fn hover_tile(&mut self, id: Uuid, hovered: bool, reduce: bool) {
        if self.quick_hover.is_some_and(|key| (key == id) != hovered) {
            self.quick_hover = None;
        }
        if hovered {
            self.tile_motion.entry(id).or_default();
        }
        self.tile_motion.retain(|title, motion| {
            if *title == id || hovered {
                let target = if hovered && *title == id { 1. } else { 0. };
                motion.target(target, tokens::CARD_SECONDS, reduce);
            }
            motion.active() || motion.value() > 0.
        });
    }

    pub(super) fn demo() -> Self {
        let mut data = Cinema::default();
        let now = chrono::Utc::now();
        for (i, (name, cat, status, ratings, seen, total, year)) in [
            (
                "Орбита тишины",
                "Аниме",
                1,
                [9, 4, 4, 3, 3],
                7,
                12,
                "2024-04-04",
            ),
            (
                "Город после дождя",
                "Фильмы",
                2,
                [8, 4, 4, 4, 4],
                1,
                1,
                "2023-09-12",
            ),
            (
                "Северный маяк и последний рейс",
                "Сериалы",
                4,
                [6, 4, 3, 3, 3],
                3,
                8,
                "2022-02-18",
            ),
            ("За гранью эфира", "Аниме", 0, [0; 5], 0, 24, "2025-10-01"),
            (
                "Последний прилив",
                "Фильмы",
                3,
                [7, 0, 0, 0, 0],
                0,
                1,
                "2021-06-20",
            ),
            (
                "Орбита тишины · Первый сигнал",
                "Аниме",
                2,
                [8, 4, 4, 3, 3],
                12,
                12,
                "2023",
            ),
            (
                "Орбита тишины · Дальний берег",
                "Аниме",
                0,
                [0; 5],
                0,
                12,
                "2025",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let mut t = Title::new(cat.into());
            t.id = Uuid::from_u128(100 + i as u128);
            t.name = name.into();
            t.status = status;
            t.ratings = ratings;
            t.seen = seen;
            t.episodes = Some(total);
            t.film = cat == "Фильмы";
            t.premiere = year.into();
            t.updated = now - chrono::Duration::days(i as i64);
            if i == 0 {
                t.description="Экипаж орбитальной станции принимает сигнал из сектора, который считался пустым.".into();
                t.end = "2024-06-20".into();
                t.upcoming = true;
            }
            data.catalog.ids.push(t.id);
            data.titles.insert(t.id, t);
        }
        let [previous, current, next] = [105, 100, 106].map(Uuid::from_u128);
        data.join(previous, current);
        data.join(current, next);
        Self {
            data,
            suggestion_seed: Uuid::new_v4().as_u128(),
            ..Default::default()
        }
    }

    pub(super) fn load(data: &Result<Cinema, String>) -> Self {
        match data {
            Ok(data) => Self {
                data: data.clone(),
                upgrade_prompt: data.needs_link_upgrade(),
                suggestion_seed: Uuid::new_v4().as_u128(),
                ..Default::default()
            },
            Err(e) => Self {
                load_error: e.clone(),
                ..Default::default()
            },
        }
    }
    fn reset_episode_panel(&mut self) {
        self.replay_marks.take();
        self.replay_next.take();
        self.episode_extras.take();
        self.neighbors.take();
        self.episode_panel = false;
        self.rail_label = Transition::default();
        self.episode_motion = Transition::default();
        self.replay_hover = false;
        self.replay_hint = Transition::default();
        self.episode_offset = 0.;
    }

    fn reset_cover_motion(&mut self) {
        self.announcement_reveal = Transition::default();
        self.universe_hover = Transition::default();
        self.ticket_reveal = Transition::default();
        self.ticket_star = Transition::default();
    }

    fn show(&mut self, id: Uuid) {
        // Saving refreshes the same card. The mouse area stays hovered and
        // will not send a second enter event until the pointer leaves.
        if self.current != Some(id) {
            if self.mode_progress.take().is_some() && self.draft.is_none() {
                self.release_editor_rows();
            }
            self.reset_cover_motion();
        }
        if self.current != Some(id)
            || self.data.titles[&id].seen == 0 && self.data.titles[&id].episodes.is_none()
        {
            self.reset_episode_panel();
        }
        self.related_open = false;
        self.rail_motion
            .target(u8::from(self.rail_hidden) as f32, 0., true);
        self.related_motion = Transition::default();
        self.current = Some(id);
        let title = &self.data.titles[&id];
        self.ticket_star
            .target(u8::from(title.favorite) as f32, 0., true);
        self.viewed_title = text_editor::Content::with_text(&title.name);
        self.description_editor = text_editor::Content::with_text(&title.description);
    }

    fn edit(&mut self, t: Title) {
        self.editor_strip = Default::default();
        self.mode_progress = (self.current == Some(t.id) && self.draft.is_none())
            .then_some(self.mode_progress.unwrap_or(0.));
        self.reset_cover_motion();
        self.ticket_star.target(f32::from(t.favorite), 0., true);
        self.reset_episode_panel();
        self.rail_motion
            .target(u8::from(self.rail_hidden) as f32, 0., true);
        let custom = self.data.season_numbers.get(&t.id);
        self.season = custom.map(|v| v.season.to_string()).unwrap_or_default();
        self.part = custom
            .and_then(|v| v.part)
            .map(|v| v.to_string())
            .unwrap_or_default();
        self.detail_ratings = false;
        self.extra_settings = false;
        self.select_length(1);
        let profile = self.data.journal.get(&t.id);
        self.aliases = journal::alias_rows(profile.map_or("", |p| &p.aliases));
        self.editing_alias = None;
        self.lengths = profile
            .into_iter()
            .flat_map(|p| p.episode_minutes.iter())
            .map(|(ep, min)| (*ep, min.to_string()))
            .collect();
        self.minutes = profile
            .and_then(|p| p.minutes)
            .map(|n| n.to_string())
            .unwrap_or_default();
        self.seen_edited = false;
        self.total_edited = false;
        self.current = Some(t.id);
        self.format_motion
            .target(if t.film { 0. } else { 1. }, 0., true);
        self.film_watched = matches!(t.status, WATCHED | REWATCHING);
        self.seen = if t.film { 0 } else { t.seen }.to_string();
        self.total = t
            .episodes
            .filter(|_| !t.film)
            .map(|n| n.to_string())
            .unwrap_or_default();
        self.dates = [&t.premiere, &t.end].map(|value| {
            parse_release_day(value).map_or_else(|| value.clone(), format_release_day)
        });
        self.draft_links = self.data.catalog.links.clone();
        self.short_name = self
            .draft_links
            .find(t.id)
            .map_or(String::new(), |(_, w)| w.short.clone());
        self.link_settings = None;
        self.description_editor = text_editor::Content::with_text(&t.description);
        self.draft = Some(t);
        self.draft_cover = None;
        self.cover_request = None;
        self.dirty = false;
        self.error.clear();
    }
    fn close(&mut self) {
        self.reset_cover_motion();
        self.return_panel = None;
        self.panel = None;
        self.reset_episode_panel();
        self.rail_motion
            .target(u8::from(self.rail_hidden) as f32, 0., true);
        self.related_motion = Transition::default();
        self.trash_confirmation = None;
        self.current = None;
        self.trail.clear();
        self.clear_editor();
    }

    // Retain the outgoing tab and row labels until its last visible frame.
    fn release_editor_rows(&mut self) {
        self.extra_settings = false;
        self.detail_ratings = false;
        self.lengths.clear();
        self.aliases.clear();
    }

    fn clear_editor(&mut self) {
        self.mode_progress = (self.current.is_some() && self.draft.is_some())
            .then_some(self.mode_progress.unwrap_or(1.));
        self.draft = None;
        self.draft_links = Links::default();
        self.editing_alias = None;
        if self.mode_progress.is_none() {
            self.release_editor_rows();
        }
        self.format_motion = Transition::default();
        self.calendar = None;
        self.link_settings = None;
        self.draft_cover = None;
        self.cover_request = None;
        self.dirty = false;
        self.error.clear();
        self.pending_exit = None;
    }

    fn leave_editor(&mut self) {
        if let Some(id) = self.current.filter(|id| self.data.titles.contains_key(id)) {
            self.clear_editor();
            self.show(id);
        } else {
            self.close();
        }
    }

    fn title_for_links(&self, id: Uuid) -> Option<&Title> {
        self.draft
            .as_ref()
            .filter(|title| title.id == id)
            .or_else(|| self.data.titles.get(&id))
    }

    fn link_candidates(&self, anchor: Uuid, target: LinkTarget, query: &str) -> Vec<&Title> {
        use crate::domain::model::name_key;
        let needle = name_key(query);
        let current = self.draft_links.find(anchor).map(|(c, _)| c);
        let part_anchor = match target {
            LinkTarget::Chronology => None,
            LinkTarget::Parts(id) => current.and_then(|c| {
                c.works
                    .iter()
                    .find(|work| work.id == id)
                    .and_then(|work| c.ordered_parts(work).next())
            }),
        };
        let mut candidates: Vec<_> = self
            .data
            .active_titles()
            .filter(|title| {
                if title.id == anchor
                    || (!name_key(&title.name).contains(&needle)
                        && !name_key(title.name_in_links()).contains(&needle)
                        && !self.data.matches_alias(title.id, &needle))
                {
                    return false;
                }
                let existing = self.draft_links.find(title.id);
                match target {
                    LinkTarget::Chronology => existing.is_none_or(|(c, work)| {
                        current.is_none_or(|own| c.id != own.id)
                            && c.ordered_parts(work)
                                .find(|id| !self.data.catalog.trash.contains(id))
                                == Some(title.id)
                    }),
                    LinkTarget::Parts(_) => part_anchor.is_some_and(|first| {
                        self.title_for_links(first)
                            .is_some_and(|part| part.film == title.film)
                            && self.draft_links.can_add_part(first, title.id)
                    }),
                }
            })
            .collect();
        candidates.sort_by_cached_key(|title| name_key(title.name_in_links()));
        candidates
    }

    fn change_links(&mut self, action: Action) {
        let (Some(id), Some(settings)) = (self.current, self.link_settings.as_ref()) else {
            return;
        };
        if !settings.error.is_empty() {
            return;
        }
        let target = settings.target;
        let changed = match action {
            Action::MoveInOrder(title, up) if settings.show_order => {
                self.draft_links.move_in_order(id, title, up)
            }
            Action::UnlinkWork(work) => {
                let name = self
                    .draft_links
                    .find(id)
                    .and_then(|(c, _)| {
                        c.works.iter().find(|w| w.id == work).and_then(|w| {
                            c.ordered_parts(w).find_map(|part| {
                                self.title_for_links(part)
                                    .map(|t| w.display_name(t).to_owned())
                            })
                        })
                    })
                    .unwrap_or_default();
                self.draft_links.unlink_work(id, work, &name)
            }
            Action::UnlinkPart(part) => {
                let name = self
                    .title_for_links(part)
                    .map(|title| title.name.clone())
                    .unwrap_or_default();
                let changed = self.draft_links.unlink_part(id, part);
                if changed {
                    self.draft_links.prepare(part, &name);
                }
                changed
            }
            Action::AddLink(other) => {
                let Some(target) = target else { return };
                if !self
                    .link_candidates(id, target, &settings.query)
                    .iter()
                    .any(|title| title.id == other)
                {
                    return;
                }
                let anchor = match target {
                    LinkTarget::Chronology => id,
                    LinkTarget::Parts(work) => self
                        .draft_links
                        .find(id)
                        .and_then(|(c, _)| {
                            c.works
                                .iter()
                                .find(|w| w.id == work)
                                .and_then(|w| c.ordered_parts(w).next())
                        })
                        .unwrap_or(id),
                };
                let name = self
                    .title_for_links(anchor)
                    .map(|title| title.name.clone())
                    .unwrap_or_default();
                match target {
                    LinkTarget::Chronology => self.draft_links.add_work(anchor, &name, other),
                    LinkTarget::Parts(work) => {
                        self.link_settings.as_mut().unwrap().expanded.insert(work);
                        self.draft_links.add_part(anchor, &name, other)
                    }
                }
            }
            _ => false,
        };
        if changed {
            let settings = self.link_settings.as_mut().unwrap();
            settings.changed = true;
            settings.form = None;
            settings.name = self.draft_links.find(id).unwrap().0.name.clone();
            if matches!(
                action,
                Action::UnlinkWork(_) | Action::UnlinkPart(_) | Action::AddLink(_)
            ) {
                settings.target = None;
            }
        }
    }
}
fn rail_action(label: &'static str, glyph: Icon, action: Action) -> Element<'static, Message> {
    button(
        container(
            row![
                text(label).size(13),
                glyph
                    .view()
                    .width(14)
                    .height(14)
                    .style(|t, _| iced::widget::svg::Style {
                        color: Some(
                            tokens::control(t, button::Status::Active, true, false).text_color
                        ),
                    })
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        )
        .center_x(Fill),
    )
    .padding([6, 7])
    .width(Fill)
    .on_press(msg(action))
    .style(|theme, status| {
        let mut style = tokens::control(theme, status, true, false);
        if status == button::Status::Active {
            style.background = None;
        }
        style
    })
    .into()
}

fn tab_button(label: &'static str, a: Action, active: bool) -> Element<'static, Message> {
    button(text(label).size(14))
        .padding([6, 10])
        .on_press(msg(a))
        .style(move |t, s| rail_style(t, s, active, false))
        .into()
}
fn btn(label: impl Into<String>, a: Action, active: bool) -> Element<'static, Message> {
    action_button(text(label.into()).size(14), a, active)
}

fn filter_chip(label: impl Into<String>, a: Action) -> Element<'static, Message> {
    action_button(
        row![text(label.into()).size(14), Icon::Close.inline(14.)]
            .align_y(iced::Alignment::Center)
            .spacing(6),
        a,
        true,
    )
}

fn action_button(
    content: impl Into<Element<'static, Message>>,
    a: Action,
    active: bool,
) -> Element<'static, Message> {
    motion(
        MotionFx::Hover,
        button(content)
            .padding([6, 10])
            .on_press(msg(a))
            .style(move |t, s| tokens::control(t, s, active, false)),
    )
}

fn framed_input(
    theme: &iced::Theme,
    status: iced::widget::text_input::Status,
) -> iced::widget::text_input::Style {
    let mut style = tokens::input(theme, status);
    style.background = iced::Color::TRANSPARENT.into();
    style.border.radius = tokens::card_frame(theme).border.radius;
    style
}

fn filter_line(
    glyph: Icon,
    label: &'static str,
    controls: Element<'static, Message>,
) -> Element<'static, Message> {
    row![
        filters::heading(glyph, label),
        Space::new().width(Fill),
        controls
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .into()
}

fn icon(label: &'static str, glyph: Icon, a: Action) -> Element<'static, Message> {
    framed_icon(label, glyph, Some(msg(a)), false)
}
fn toolbar_icon(
    label: impl Into<String>,
    glyph: Icon,
    action: Action,
    focused: bool,
    size: u16,
) -> Element<'static, Message> {
    motion(
        MotionFx::Hover,
        crate::ui::tooltip::hint(
            button(
                glyph
                    .view()
                    .width(size as f32 / 2.)
                    .height(size as f32 / 2.),
            )
            .padding(size / 4)
            .style(move |theme, status| tokens::control(theme, status, false, focused))
            .on_press(msg(action)),
            label,
            tooltip::Position::Bottom,
        ),
    )
}

const PART_BUTTON_SIZE: f32 = 26.;
const PART_BUTTON_GAP: f32 = 3.;

fn part_button(position: seasons::Label, id: Uuid, current: Uuid) -> Element<'static, Message> {
    let selected = id == current;
    button(
        container(text(position.chip()).size(13))
            .center_x(position.width())
            .center_y(PART_BUTTON_SIZE),
    )
    .padding(0)
    .on_press(msg(Action::Open(id)))
    .style(move |theme, status| {
        let mut style = tokens::note_card(theme, status);
        style.border.radius = 6.into();
        style.border.width = 1.;
        style.border.color = if selected {
            theme.palette().primary
        } else {
            tokens::MUTED
        };
        if selected {
            style.background = Some(tokens::action_fill(theme, status).into());
            style.text_color = tokens::on_action(theme);
        }
        style
    })
    .into()
}

fn link_hint<'a>(content: impl Into<Element<'a, Message>>, label: String) -> Element<'a, Message> {
    crate::ui::tooltip::hint(content, label, tooltip::Position::Top).into()
}

fn season_strip_id(id: Uuid) -> iced::widget::Id {
    iced::widget::Id::from(format!("cinema-seasons-{id}"))
}

fn season_strip(data: &Cinema, current: Uuid, parts: &[Uuid]) -> Element<'static, Message> {
    let numbers = seasons::labels_for(data, parts);
    let chips = parts
        .iter()
        .enumerate()
        .fold(row![].spacing(PART_BUTTON_GAP), |chips, (i, id)| {
            let label = if *id == current {
                labels::TEKUSHCHAYA_KARTOCHKA.into()
            } else {
                data.titles[id].name_in_links().to_owned()
            };
            let label = if numbers[i].part.is_some() {
                format!("{} · {label}", numbers[i].long())
            } else {
                label
            };
            chips.push(link_hint(part_button(numbers[i], *id, current), label))
        });
    let strip = iced::widget::scrollable(chips)
        .id(season_strip_id(current))
        .direction(iced::widget::scrollable::Direction::Horizontal(
            iced::widget::scrollable::Scrollbar::hidden(),
        ))
        .width(Fill)
        .height(PART_BUTTON_SIZE);
    let extent = |items: &[seasons::Label]| {
        items
            .iter()
            .map(|n| n.width() + PART_BUTTON_GAP)
            .sum::<f32>()
    };
    let total = extent(&numbers) - PART_BUTTON_GAP;
    let index = parts.iter().position(|id| *id == current).unwrap_or(0);
    let center = extent(&numbers[..index]) + numbers[index].width() / 2.;
    iced::widget::sensor(strip)
        .key((current, index, parts.len()))
        .on_show(move |size| {
            msg(Action::RevealSeason(
                current,
                (center - size.width / 2.).clamp(0., (total - size.width).max(0.)),
            ))
        })
        .into()
}

type ChronologyRuns<'a> = (
    &'a crate::storage::cinema::Chronology,
    Vec<(&'a crate::storage::cinema::Work, Uuid)>,
    usize,
);

fn chronology_runs(data: &Cinema, current: Uuid) -> Option<ChronologyRuns<'_>> {
    let (chronology, _) = data.links().find(current)?;
    let runs = chronology.runs(|id| !data.catalog.trash.contains(&id));
    let active = chronology.order.iter().position(|id| *id == current)?;
    let index = runs.iter().rposition(|(_, first)| {
        chronology
            .order
            .iter()
            .position(|id| id == first)
            .is_some_and(|i| i <= active)
    })?;
    Some((chronology, runs, index))
}

fn crossover_matches(
    data: &Cinema,
    links: &Links,
    owner: Uuid,
    query: &str,
) -> Vec<(String, Uuid)> {
    use crate::domain::model::name_key;
    let key = name_key(query);
    if key.is_empty() {
        return Vec::new();
    }
    let mut excluded: std::collections::HashSet<_> = links.related(owner).map(|p| p.id).collect();
    excluded.insert(owner);
    let members: std::collections::HashSet<_> = links
        .chronologies
        .iter()
        .flat_map(|p| p.order.iter().copied())
        .collect();
    let groups = links
        .chronologies
        .iter()
        .filter(|p| !excluded.contains(&p.id))
        .filter_map(|p| {
            let (name, id, _) = visible_project(data, p)?;
            (name_key(name).contains(&key)
                || p.order.iter().any(|id| {
                    !data.catalog.trash.contains(id)
                        && data.titles.get(id).is_some_and(|t| {
                            name_key(&t.name).contains(&key) || data.matches_alias(t.id, &key)
                        })
                }))
            .then_some((name, id))
        });
    let standalone = data
        .titles
        .values()
        .filter(|t| {
            !members.contains(&t.id)
                && !data.catalog.trash.contains(&t.id)
                && (name_key(&t.name).contains(&key) || data.matches_alias(t.id, &key))
        })
        .map(|t| (t.name.as_str(), t.id));
    groups
        .chain(standalone)
        .take(31)
        .map(|(name, id)| (name.to_owned(), id))
        .collect()
}

fn visible_project<'a>(
    data: &'a Cinema,
    project: &'a crate::storage::cinema::Chronology,
) -> Option<(&'a str, Uuid, usize)> {
    let mut visible = project
        .order
        .iter()
        .filter(|id| !data.catalog.trash.contains(id));
    let first = *visible.next()?;
    let name = if project.name.is_empty() {
        data.titles.get(&first)?.name_in_links()
    } else {
        &project.name
    };
    Some((name, first, 1 + visible.count()))
}

fn chronology_row<'a>(
    index: usize,
    name: &'a str,
    subtitle: String,
    target: Uuid,
    active: bool,
    muted: iced::Color,
) -> Element<'a, Message> {
    button(
        row![
            container(text(index.to_string()).size(11))
                .center(18)
                .style(tokens::card_frame),
            column![
                text(name)
                    .size(12)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                text(subtitle)
                    .size(11)
                    .color(muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            ]
            .spacing(2)
            .width(Fill)
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
    )
    .width(Fill)
    .padding([5, 6])
    .on_press_maybe((!active).then(|| msg(Action::Open(target))))
    .style(move |theme, status| {
        let mut style = tokens::control(theme, status, active, false);
        style.border = tokens::panel(theme).border.rounded(8);
        if active {
            style.border.color = theme.palette().primary.scale_alpha(0.5);
            style.background = Some(tokens::selected_fill(theme, false, 0.16).into());
            style.text_color = theme.palette().primary;
        }
        style
    })
    .into()
}
fn link_chip(label: String, current: Uuid, hint: String) -> Element<'static, Message> {
    link_hint(
        button(text(label).size(11))
            .padding([4, 7])
            .on_press(msg(Action::Open(current)))
            .style(|theme, status| {
                let mut style = tokens::note_card(theme, status);
                style.border = tokens::panel(theme).border.rounded(20);
                style.border.color = tokens::MUTED;
                style.text_color = iced::Color::from_rgb8(239, 239, 241);
                style.background = Some(iced::Color::from_rgba(0.06, 0.06, 0.07, 0.78).into());
                style
            }),
        hint,
    )
}

struct TileCaption {
    shortened: Option<String>,
    links: Vec<(String, String)>,
}

fn tile_links(data: &Cinema, title: &Title) -> Vec<(String, String)> {
    let mut links = Vec::new();
    if let Some((chronology, runs, position)) = chronology_runs(data, title.id) {
        let (_, work) = data.links().find(title.id).unwrap();
        let parts = data.visible_parts(title.id);
        if parts.len() > 1
            && let Some(index) = parts.iter().position(|id| *id == title.id)
        {
            let label = if title.film {
                labels::CHAST
            } else {
                labels::SEZON
            };
            links.push((
                if title.film {
                    format!("{label} {}/{}", index + 1, parts.len())
                } else {
                    let numbers = seasons::labels_for(data, &parts);
                    format!(
                        "{label} {}/{}",
                        numbers[index].chip(),
                        numbers.iter().map(|label| label.number).max().unwrap()
                    )
                },
                work.display_name(title).to_owned(),
            ));
        }
        links.push((
            labels::format_label!(FORMAT_KHRONOLOGIYA [], position + 1, runs.len()),
            if chronology.name.is_empty() {
                labels::KHRONOLOGIYA.into()
            } else {
                chronology.name.clone()
            },
        ));
    }
    links
}

fn number_label(n: usize) -> String {
    let end = n % 10;
    if (11..=14).contains(&(n % 100)) {
        labels::SEZONOV.into()
    } else if end == 1 {
        labels::SEZON_2.into()
    } else if (2..=4).contains(&end) {
        labels::SEZONA.into()
    } else {
        labels::SEZONOV.into()
    }
}

fn work_subtitle(film: bool, parts: usize, current: bool, unresolved: bool) -> String {
    match (film, parts, current, unresolved) {
        (_, 0..=1, true, _) => labels::TEKUSHCHAYA_KARTOCHKA.into(),
        (_, 0..=1, _, true) => labels::UTOCHNIT_PRINADLEZHNOST.into(),
        (true, 0..=1, _, _) => labels::FIL_M.into(),
        (false, 0..=1, _, _) => labels::OTDEL_NYY_TAYTL.into(),
        (true, n, _, _) => {
            let ending = match number_label(n).as_str() {
                labels::SEZON_2 => labels::CHAST_2,
                labels::SEZONA => labels::CHASTI,
                _ => labels::CHASTEY,
            };
            format!("{n} {ending}")
        }
        (false, n, _, _) => format!("{n} {}", number_label(n)),
    }
}

fn link_heading<'a>(
    index: usize,
    selected: bool,
    name: &'a str,
    subtitle: impl Into<String>,
    light: bool,
    disclosure: Option<(bool, Action, &'static str)>,
    badge: Option<String>,
) -> Element<'a, Message> {
    let number = container(text((index + 1).to_string()).size(12))
        .center(24)
        .style(move |theme| {
            if selected {
                tokens::cinema_category_chip(theme)
            } else {
                container::Style::default()
            }
        });
    let caption = column![
        text(name)
            .size(14)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        text(subtitle.into()).size(12).color(tokens::muted(light))
    ]
    .spacing(2)
    .width(Fill);
    let content: Element<'a, Message> = if let Some((expanded, action, hint)) = disclosure {
        let arrow = if expanded {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        };
        let mut line = row![
            container(arrow.view().width(15).height(15)).center(24),
            caption
        ]
        .spacing(5)
        .align_y(iced::Alignment::Center);
        if let Some(label) = badge {
            line = line.push(
                container(text(label).size(12))
                    .padding([3, 7])
                    .style(tokens::cinema_category_chip),
            );
        }
        link_hint(
            button(line)
                .width(Fill)
                .padding(0)
                .style(|theme, status| tokens::control(theme, status, false, false))
                .on_press(msg(action)),
            hint.into(),
        )
    } else {
        caption.into()
    };
    row![number, content]
        .width(Fill)
        .spacing(6)
        .align_y(iced::Alignment::Center)
        .into()
}

fn chronology_icon(light: bool) -> iced::widget::Svg<'static> {
    let link_color = if light {
        tokens::accent(true)
    } else {
        iced::Color::from_rgb8(144, 219, 196)
    };
    Icon::Links
        .view()
        .width(15)
        .height(15)
        .style(move |_, _| iced::widget::svg::Style {
            color: Some(link_color),
        })
}

fn link_icon(
    label: &'static str,
    glyph: Icon,
    action: Option<Action>,
    size: f32,
) -> Element<'static, Message> {
    let enabled = action.is_some();

    let glyph = glyph
        .view()
        .width(15)
        .height(15)
        .opacity(if enabled { 1. } else { 0.32 });
    link_hint(
        button(container(glyph).center(size))
            .padding(0)
            .on_press_maybe(action.map(msg))
            .style(move |theme, status| {
                let mut style = tokens::control(theme, status, enabled, false);
                let border = tokens::panel(theme).border.color;
                style.border.color = if enabled {
                    border
                } else {
                    border.scale_alpha(0.45)
                };
                style
            }),
        label.into(),
    )
}

fn score_label(value: u16) -> String {
    if value.is_multiple_of(10) {
        (value / 10).to_string()
    } else {
        format!("{},{}", value / 10, value % 10)
    }
}

fn score(t: &Title, opacity: f32) -> Element<'static, Message> {
    let numeral = |label: String| {
        text(label)
            .color(iced::Color::WHITE.scale_alpha(opacity))
            .size(33)
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..crate::ui::fonts::FAMILY
            })
    };
    let Some(value) = t.score() else {
        return numeral("—".into()).into();
    };
    let n = score_label(value);
    row![
        Icon::StarFilled.tinted(
            13.,
            if value >= 90 {
                iced::Color::from_rgb8(244, 203, 108)
            } else {
                iced::Color::WHITE
            }
            .scale_alpha(opacity)
        ),
        numeral(n),
        text("/10")
            .size(12)
            .color(iced::Color::WHITE.scale_alpha(opacity))
    ]
    .spacing(3)
    .align_y(iced::Alignment::Center)
    .into()
}
fn stars(t: &Title, index: usize) -> Element<'static, Message> {
    let mut r = row![];
    for n in 1..=if index == 0 { 10 } else { 5 } {
        let on = n <= t.ratings[index];
        r = r.push(
            button((if on { Icon::StarFilled } else { Icon::Star }).tinted(
                if index == 0 { 22. } else { 16. },
                if on { tokens::PRIMARY } else { tokens::MUTED },
            ))
            .padding([0, 1])
            .on_press(msg(Action::Rate(index, n)))
            .style(button::text),
        );
    }
    r.into()
}
fn rating_panel(t: &Title, wave: &bridge::Wave) -> Element<'static, Message> {
    let criterion = |i: usize| {
        wave.grade(
            i,
            row![text(CRITERIA[i]).size(12).width(Fill), stars(t, i + 1)]
                .align_y(iced::Alignment::Center)
                .width(Fill),
        )
    };
    column![
        row![criterion(0), criterion(1)].spacing(12),
        row![criterion(2), criterion(3)].spacing(12)
    ]
    .spacing(7)
    .into()
}
fn category_badge(category: &str) -> Element<'_, Message> {
    container(
        text(if category.is_empty() {
            labels::BEZ_KATEGORII
        } else {
            category
        })
        .size(13),
    )
    .padding([4, 8])
    .style(tokens::cinema_category_chip)
    .into()
}

fn status_colors(i: usize) -> (iced::Color, iced::Color) {
    use iced::Color;
    match i {
        REWATCHING => (
            Color::from_rgb8(216, 192, 255),
            Color::from_rgb8(57, 39, 83),
        ),
        1 => (
            Color::from_rgb8(143, 229, 198),
            Color::from_rgb8(21, 56, 46),
        ),
        4 => (
            Color::from_rgb8(255, 184, 167),
            Color::from_rgb8(71, 42, 40),
        ),
        _ => (
            Color::from_rgb8(222, 222, 227),
            Color::from_rgb8(38, 38, 44),
        ),
    }
}

fn measured_width(value: &str, size: f32) -> f32 {
    font_width(value, size, crate::ui::fonts::FAMILY)
}

fn font_width(value: &str, size: f32, font: iced::Font) -> f32 {
    use iced::advanced::text::{Paragraph, Renderer, Text};

    <iced::Renderer as Renderer>::Paragraph::with_text(Text {
        content: value,
        bounds: Size::INFINITE,
        size: size.into(),
        line_height: Default::default(),
        font,
        align_x: Default::default(),
        align_y: iced::alignment::Vertical::Top,
        shaping: Default::default(),
        wrapping: iced::widget::text::Wrapping::None,
    })
    .min_width()
}

fn tile_ticket(
    label: &'static str,
    glyph: Icon,
    paper: iced::Color,
    ink: iced::Color,
    reveal: f32,
    text_width: &std::cell::OnceCell<f32>,
) -> Element<'static, Message> {
    use iced::widget::svg;
    let width = if reveal == 0. {
        43.
    } else {
        let expanded = 37. + text_width.get_or_init(|| measured_width(label, 13.).ceil()) + 12.;
        43. + (expanded - 43.) * reveal
    };
    static STUB: std::sync::LazyLock<svg::Handle> = std::sync::LazyLock::new(|| {
        svg::Handle::from_memory(
            include_bytes!("../../../assets/icons/announcement-stub.svg").as_slice(),
        )
    });
    static EDGE: std::sync::LazyLock<svg::Handle> = std::sync::LazyLock::new(|| {
        svg::Handle::from_memory(
            include_bytes!("../../../assets/icons/announcement-edge.svg").as_slice(),
        )
    });
    let edge = |handle: &svg::Handle, w| {
        svg(handle.clone())
            .width(w)
            .height(26)
            .style(move |_, _| svg::Style { color: Some(paper) })
    };
    let paper_row = row![
        edge(&STUB, 8),
        container(Space::new())
            .width(Fill)
            .height(26)
            .style(move |_| container::Style {
                background: Some(paper.into()),
                ..Default::default()
            }),
        edge(&EDGE, 5)
    ]
    .width(width);
    let icon = glyph
        .view()
        .width(16)
        .height(16)
        .style(move |_, _| svg::Style { color: Some(ink) });
    let mut content = row![icon].spacing(7).align_y(iced::Alignment::Center);
    if reveal > 0.16 {
        content = content.push(
            text(label)
                .size(13)
                .wrapping(iced::widget::text::Wrapping::None)
                .color(ink.scale_alpha(((reveal - 0.16) / 0.84).clamp(0., 1.))),
        );
    }
    stack![
        paper_row,
        container(content)
            .width(width - 5.)
            .padding(iced::Padding::ZERO.left(14))
            .center_y(26)
            .clip(true)
    ]
    .into()
}

const COVER_ZOOM_SIZE: f32 = 32.;
const COVER_EDGE_INSET: f32 = 5.;
const COVER_ZOOM_INSET: f32 = 8.;
const COVER_BADGE_GAP: f32 = 6.;
const COVER_SCORE_HEIGHT: f32 = 51.;
const COVER_ACTION_HEIGHT: f32 = 34.;

fn cover_control(theme: &iced::Theme, status: button::Status) -> button::Style {
    let mut style = tokens::control(theme, status, true, false);
    style.text_color = iced::Color::WHITE;
    style.background = Some(iced::Color::from_rgba(0.10, 0.11, 0.13, 0.94).into());
    style
}

fn cover_universe(id: Uuid, hover: f32, opacity: f32) -> Element<'static, Message> {
    let orbit = Icon::orbit(hover, opacity);
    let label = row![orbit, text("Вселенная").size(13)]
        .spacing(6)
        .align_y(iced::Alignment::Center);
    let entry = button(
        container(label)
            .id("cover-universe")
            .padding([0, 14])
            .center_y(COVER_ACTION_HEIGHT),
    )
    .padding(0)
    .on_press(msg(Action::Atlas(atlas::Command::Enter(id))))
    .style(move |theme, status| {
        let surface = tokens::surface(theme);
        let accent = tokens::accent(tokens::light(theme));
        let pressed = status == button::Status::Pressed;
        let tint = if tokens::light(theme) {
            tokens::selected_fill(theme, pressed, 0.)
        } else {
            iced::Color::from_rgb8(16, 46, 38)
        };
        let fade = |a: iced::Color, b: iced::Color| {
            iced::Color::from_rgb(
                a.r + (b.r - a.r) * hover,
                a.g + (b.g - a.g) * hover,
                a.b + (b.b - a.b) * hover,
            )
        };
        let fill = fade(surface, tint);
        button::Style {
            background: Some(fill.scale_alpha(opacity).into()),
            text_color: fade(theme.palette().text, accent).scale_alpha(opacity),
            border: tokens::panel(theme)
                .border
                .rounded(COVER_ACTION_HEIGHT / 2.)
                .color(
                    (if pressed {
                        accent
                    } else {
                        fade(tokens::panel(theme).border.color, tint)
                    })
                    .scale_alpha(opacity),
                ),
            ..Default::default()
        }
    });
    let capsule = mouse_area(entry)
        .on_enter(msg(Action::HoverUniverse(id, true)))
        .on_exit(msg(Action::HoverUniverse(id, false)));
    let line = || {
        iced::widget::rule::horizontal(1).style(move |theme| iced::widget::rule::Style {
            color: tokens::panel(theme).border.color.scale_alpha(opacity),
            ..iced::widget::rule::default(theme)
        })
    };
    row![line(), capsule, line()]
        .spacing(9)
        .align_y(iced::Alignment::Center)
        .width(Fill)
        .into()
}

fn announcement_mark(c: &State, id: Uuid, own: bool) -> Element<'static, Message> {
    let ink = if own {
        iced::Color::from_rgb8(255, 216, 150)
    } else {
        iced::Color::from_rgb8(192, 210, 234)
    };
    let icon = if own { Icon::Calendar } else { Icon::Links };
    let label = if own {
        "Анонс тайтла"
    } else {
        "Анонс в проекте"
    };
    let glyph = icon
        .view()
        .width(16)
        .height(16)
        .style(move |_, _| iced::widget::svg::Style { color: Some(ink) });
    let mut mark = row![glyph].align_y(iced::Alignment::Center).spacing(6);
    let mut width = 34.;
    let reveal = c.announcement_reveal.value();
    if reveal > 0. {
        let expanded = c.announcement_widths[usize::from(own)]
            .get_or_init(|| 8. + measured_width(label, 13.).ceil());
        width += expanded * reveal;
        mark = mark.push(
            text(label)
                .size(13)
                .wrapping(iced::widget::text::Wrapping::None)
                .color(ink.scale_alpha(reveal)),
        );
    }
    mouse_area(
        container(mark)
            .id("cover-announcement")
            .padding(iced::Padding::ZERO.left(9))
            .width(width)
            .center_y(34)
            .clip(true)
            .style(move |_| container::Style {
                background: Some(iced::Color::from_rgba(0.03, 0.05, 0.07, 0.91).into()),
                border: iced::border::rounded(17),
                ..Default::default()
            }),
    )
    .on_enter(msg(Action::HoverAnnouncement(id, true)))
    .on_exit(msg(Action::HoverAnnouncement(id, false)))
    .into()
}

fn release_badge(label: String, light: bool) -> Element<'static, Message> {
    use iced::Color;
    let color = match (label.as_str(), light) {
        (labels::PRODOLZHAETSYA, true) => Color::from_rgb8(68, 69, 80),
        (labels::PRODOLZHAETSYA, false) => Color::from_rgb8(196, 197, 204),
        (labels::ZAVERSHYON | labels::ZAVERSHYON_PO_DAVNOSTI, true) => {
            Color::from_rgb8(148, 42, 64)
        }
        (labels::ZAVERSHYON | labels::ZAVERSHYON_PO_DAVNOSTI, false) => {
            Color::from_rgb8(248, 158, 172)
        }
        (labels::PREKRASHCHYON, true) => Color::from_rgb8(120, 68, 9),
        (labels::PREKRASHCHYON, false) => Color::from_rgb8(245, 195, 122),
        (labels::ANONSIROVAN_SEZON, _) => tokens::accent(light),
        _ => tokens::muted(light),
    };
    container(
        text(label)
            .size(13)
            .font(iced::Font {
                weight: iced::font::Weight::Semibold,
                ..crate::ui::fonts::FAMILY
            })
            .color(color),
    )
    .padding([2, 8])
    .style(move |_| container::Style {
        background: Some(color.scale_alpha(if light { 0.10 } else { 0.15 }).into()),
        border: iced::Border::default().rounded(12),
        ..Default::default()
    })
    .into()
}

const STATUS_ICON_SIZE: f32 = 12.;
const STATUS_ICON_GAP: f32 = 5.;

const STATUS_ICONS: [Icon; STATUSES.len()] = [
    Icon::Clock,
    Icon::Play,
    Icon::Check,
    Icon::Pause,
    Icon::Close,
    Icon::Repeat,
];

fn status_icon(i: usize, color: iced::Color) -> iced::widget::Svg<'static> {
    STATUS_ICONS[i]
        .view()
        .width(STATUS_ICON_SIZE)
        .height(STATUS_ICON_SIZE)
        .style(move |_, _| iced::widget::svg::Style { color: Some(color) })
}

fn can_mark_watched(t: &Title) -> bool {
    matches!(t.status, PLANNED | WATCHING)
}

fn status_badge(i: usize) -> Element<'static, Message> {
    let (fg, bg) = status_colors(i);
    container(
        row![status_icon(i, fg), text(STATUSES[i]).size(13).color(fg),]
            .spacing(STATUS_ICON_GAP)
            .align_y(iced::Alignment::Center),
    )
    .padding([3, 9])
    .style(move |_| container::Style {
        background: Some(bg.into()),
        border: iced::Border::default().rounded(16),
        ..Default::default()
    })
    .into()
}
// Two equal tabs with a 6 px gap on the 264 px detail cover.
const COVER_TAB_WIDTH: f32 = 129.;
const COVER_TAB_HEIGHT: f32 = 30.;

fn ticket_width(reveal: f32, star: f32, paired: bool) -> f32 {
    let stub = 13. + 30. * star;
    let expanded = if paired { COVER_TAB_WIDTH } else { 111. };
    stub + (expanded - stub) * reveal
}

fn favorite_ticket(reveal: f32, star: f32, paired: bool) -> Element<'static, Message> {
    use iced::widget::svg;
    let width = ticket_width(reveal, star, paired);
    let height = if paired { COVER_TAB_HEIGHT } else { 26. };
    let ink = iced::Color::from_rgb8(27, 73, 55);
    let paper = iced::Color::from_rgb8(167, 224, 201);
    let edge = |bytes: &'static [u8], width| {
        svg(svg::Handle::from_memory(bytes))
            .width(width)
            .height(height)
            .content_fit(iced::ContentFit::Fill)
    };
    let background = row![
        edge(include_bytes!("../../../assets/icons/ticket-edge.svg"), 5),
        container(Space::new())
            .width(Fill)
            .height(height)
            .style(move |_| container::Style {
                background: Some(paper.into()),
                ..Default::default()
            }),
        edge(include_bytes!("../../../assets/icons/ticket-stub.svg"), 8),
    ]
    .width(width);
    let label = text("В избранное")
        .size(if paired { 12 } else { 13 })
        .wrapping(iced::widget::text::Wrapping::None)
        .color(ink.scale_alpha(reveal * (1. - star)));
    let mut ticket = stack![
        background,
        container(label)
            .padding(iced::Padding::ZERO.left(if paired { 17. } else { 8. }))
            .center_y(height)
            .width(width)
            .clip(true)
    ];
    if star > 0. {
        ticket = ticket.push(
            container(Icon::StarFilled.tinted(8. + 11. * star, ink.scale_alpha(star)))
                .center_x((width - 7.).max(1.))
                .center_y(height),
        );
    }
    container(ticket).id("favorite-tab").into()
}

fn downloaded_badge() -> Element<'static, Message> {
    let (foreground, background) = status_colors(0);
    crate::ui::tooltip::hint(
        container(
            Icon::Archive
                .view()
                .width(14)
                .height(14)
                .style(move |_, _| iced::widget::svg::Style {
                    color: Some(foreground),
                }),
        )
        .id("cinema-downloaded")
        .center(23)
        .style(move |_| container::Style {
            background: Some(background.into()),
            border: iced::Border::default().rounded(12),
            ..Default::default()
        }),
        labels::SKACHANO,
        tooltip::Position::Top,
    )
    .into()
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct StatusChoice(usize);

impl std::fmt::Display for StatusChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(STATUSES[self.0])
    }
}

fn status_choices(current: usize, replay_ready: bool) -> Vec<StatusChoice> {
    (0..STATUSES.len())
        .filter(|&n| n != current && (n != REWATCHING || replay_ready))
        .map(StatusChoice)
        .collect()
}

fn status_picker(i: usize, replay_ready: bool) -> Element<'static, Message> {
    let options = status_choices(i, replay_ready);
    const INSET: f32 = 10.;
    let (fg, bg) = status_colors(i);
    let picker = crate::ui::effects::icon_menu(
        crate::ui::effects::MenuIcons {
            items: options.iter().map(|n| STATUS_ICONS[n.0]).collect(),
            inset: INSET,
            size: STATUS_ICON_SIZE,
        },
        pick_list(options, Some(StatusChoice(i)), |n| msg(Action::Status(n.0)))
            // Include the current label in iced's width calculation even when it is the longest.
            .placeholder(STATUSES[i])
            .text_size(13)
            .menu_style(tokens::dropdown_menu)
            .padding(iced::Padding {
                left: INSET + STATUS_ICON_SIZE + STATUS_ICON_GAP,
                ..[4, 10].into()
            })
            .style(move |theme, status| pick_list::Style {
                text_color: fg,
                handle_color: fg,
                background: bg.into(),
                border: iced::Border::default().rounded(16),
                ..pick_list::default(theme, status)
            }),
        move |y| {
            let options = status_choices(i, replay_ready);
            let next = if y < 0. {
                options.iter().find(|n| n.0 > i)
            } else {
                options.iter().rfind(|n| y > 0. && n.0 < i)
            };
            next.map(|n| msg(Action::Status(n.0)))
        },
    );
    stack![
        picker,
        container(status_icon(i, fg))
            .height(Fill)
            .align_y(iced::alignment::Vertical::Center)
            .padding(iced::Padding {
                left: INSET,
                ..iced::Padding::ZERO
            }),
    ]
    .into()
}

fn selectable_text(content: &text_editor::Content, field: ViewText) -> Element<'_, Message> {
    use text_editor::Binding;
    let title = matches!(field, ViewText::Title);
    text_editor(content)
        .id(if title {
            "cinema-view-title"
        } else {
            "cinema-view-description"
        })
        .font(iced::Font {
            weight: if title {
                iced::font::Weight::Bold
            } else {
                iced::font::Weight::Normal
            },
            ..crate::ui::fonts::FAMILY
        })
        .size(if title { 30. } else { 15. })
        .line_height(if title {
            Default::default()
        } else {
            iced::widget::text::LineHeight::Relative(1.55)
        })
        .padding(0)
        .style(|theme: &iced::Theme, _| text_editor::Style {
            background: iced::Color::TRANSPARENT.into(),
            border: iced::Border::default(),
            placeholder: iced::Color::TRANSPARENT,
            value: theme.palette().text,
            selection: theme.palette().primary.scale_alpha(0.42),
        })
        .key_binding(|event| {
            Binding::from_key_press(event).filter(|binding| {
                matches!(
                    binding,
                    Binding::Unfocus
                        | Binding::Copy
                        | Binding::Move(_)
                        | Binding::Select(_)
                        | Binding::SelectWord
                        | Binding::SelectLine
                        | Binding::SelectAll
                )
            })
        })
        .on_action(move |action| msg(Action::SelectText(field, action)))
        .into()
}

fn parse_release_day(value: &str) -> Option<NaiveDate> {
    ["%d.%m.%Y", "%Y-%m-%d"]
        .into_iter()
        .find_map(|format| NaiveDate::parse_from_str(value.trim(), format).ok())
}
fn format_release_day(day: NaiveDate) -> String {
    day.format("%d.%m.%Y").to_string()
}
fn normalize_release_date(value: &str, field: ReleaseDate) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() || (value.len() == 4 && value.bytes().all(|b| b.is_ascii_digit())) {
        return Ok(value.to_owned());
    }
    parse_release_day(value)
        .map(|day| day.format("%Y-%m-%d").to_string())
        .ok_or_else(|| {
            labels::format_label!(FORMAT_VVEDITE_DATU_KAK_25_11 [],
                field.label()
            )
        })
}
fn display_date(value: &str) -> String {
    parse_release_day(value).map_or_else(
        || {
            if value.is_empty() {
                "—".into()
            } else {
                value.to_owned()
            }
        },
        format_release_day,
    )
}
fn progress(t: &Title) -> String {
    let (seen, total) = progress_counts(t);
    format_progress(seen, total)
}
fn progress_counts(t: &Title) -> (u32, Option<u32>) {
    if t.film {
        (t.watched_films(), Some(1))
    } else {
        (t.seen, t.episodes)
    }
}
fn format_progress(seen: u32, total: Option<u32>) -> String {
    total.map_or_else(|| format!("{seen} / ?"), |n| format!("{seen} / {n}"))
}
fn set_default_category(t: &mut Title, categories: &[String]) {
    let category = t.default_category();
    t.category = categories
        .iter()
        .find(|name| name.as_str() == category)
        .cloned()
        .unwrap_or_default();
}
fn custom_category(name: &str) -> bool {
    !name.is_empty() && !DEFAULT_CATEGORIES.contains(&name)
}
impl Shell {
    pub(super) fn editing_existing_title(&self) -> bool {
        let c = &self.cinema;
        c.draft.is_some()
            && c.current.is_some_and(|id| c.data.titles.contains_key(&id))
            && c.panel.is_none()
            && c.pending_exit.is_none()
            && c.calendar.is_none()
            && c.trash_confirmation.is_none()
            && c.link_settings.is_none()
    }

    pub(super) fn cinema_present(&self) -> bool {
        self.cinema.current.is_some() || self.cinema.panel.is_some()
    }
    pub(super) fn dismisses_episode_panel(&self) -> bool {
        self.cinema.episode_panel
            && self.cinema.panel.is_none()
            && self.cinema.trash_confirmation.is_none()
            && self.cinema.calendar.is_none()
    }
    pub(super) fn cinema_navigation(&mut self, intent: Intent) -> bool {
        if self.cinema.saving || self.cinema.trash_confirmation.is_some() {
            return true;
        }
        if self.cinema.panel.as_ref().is_some_and(|p| p.dirty) {
            self.cinema.panel.as_mut().unwrap().confirm = true;
            return true;
        }
        if self.cinema.dirty {
            self.cinema.pending_exit = Some(intent);
            return true;
        }
        self.cinema.close();
        false
    }
    fn cinema_form_error(&mut self, error: impl Into<String>) -> Task<Message> {
        self.cinema.error = error.into();
        self.activity_toast(self.cinema.error.clone(), true);
        Task::none()
    }

    // Both the open title and the constellation persist through the same
    // journal, undo and replay path after validating their own click target.
    fn save_episode(&mut self, id: Uuid, n: u32, replay: bool) -> Task<Message> {
        let mut next = self.cinema.data.clone();
        let Some(t) = next.titles.get_mut(&id) else {
            return Task::none();
        };
        if replay {
            if !next.journal.entry(id).or_default().mark_replay(t, n) {
                return Task::none();
            }
            return self.persist_cinema(next, None, "Пересмотр обновлён");
        }
        if t.status == REWATCHING {
            return Task::none();
        }
        if t.film && n == 1 {
            t.set_viewing_status(if t.status == WATCHED {
                PLANNED
            } else {
                WATCHED
            });
        } else if !t.toggle_episode(n) {
            return Task::none();
        }
        t.updated = chrono::Utc::now();
        self.persist_cinema(next, None, labels::OTMETKA_OBNOVLENA)
    }

    fn persist_cinema(
        &mut self,
        mut next: Cinema,
        cover: Option<Bytes>,
        notice: &'static str,
    ) -> Task<Message> {
        if self.cinema.saving || self.cinema.data.needs_link_upgrade() {
            return Task::none();
        }
        self.cinema.prepare_change(&mut next, cover.is_some());
        if !matches!(self.loader.state, LoadState::Ready(_)) {
            if self.demo {
                next.sync_replays();
                next.sync_plans(&self.cinema.data);
                self.cinema.save_notice = Some(notice);
                return self.cinema_update(Action::Saved(Ok(Box::new(next))));
            }
            return Task::none();
        }
        self.cinema.saving = true;
        self.cinema.save_notice = Some(notice);
        self.write_cinema(next, cover, |result| msg(Action::Saved(result)))
    }

    pub(super) fn purge_cinema_title(&mut self, id: Uuid) -> Task<Message> {
        if self.cinema.saving || !self.cinema.data.catalog.trash.contains(&id) {
            return Task::none();
        }
        if !self.reserve_optimization_item(OptimizationItem::Title(id)) {
            return Task::none();
        }
        let LoadState::Ready(session) = &self.loader.state else {
            return Task::none();
        };
        let library = session.library.clone();
        self.cinema.saving = true;
        self.cinema.save_notice = Some(labels::TAYTL_UDALYON_NAVSEGDA);
        super::super::worker::run(
            move || {
                library
                    .lock()
                    .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA.to_owned())?
                    .purge_cinema_title(id)
                    .map(Box::new)
                    .map_err(|error| error.to_string())
            },
            |result| msg(Action::Saved(result)),
        )
    }

    fn write_cinema(
        &self,
        next: Cinema,
        cover: Option<Bytes>,
        complete: impl Fn(Result<Box<Cinema>, String>) -> Message + Send + 'static,
    ) -> Task<Message> {
        let LoadState::Ready(session) = &self.loader.state else {
            return Task::none();
        };
        let id = self.cinema.current;
        let lib = session.library.clone();
        let old = self.cinema.data.clone();
        super::super::worker::run(
            move || {
                let cover = match cover {
                    Some(png) => Some((id.ok_or(labels::KARTOCHKA_ZAKRYTA)?, png.to_vec())),
                    None => None,
                };
                lib.lock()
                    .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA)?
                    .save_cinema(&old, next, cover)
                    .map(Box::new)
                    .map_err(|e| e.to_string())
            },
            complete,
        )
    }
    pub(super) fn cinema_catalog_command(&mut self, command: CatalogCommand) -> Task<Message> {
        if self.nav.dialog != Some(Dialog::Catalog)
            || !self.catalog_cinema
            || self.nav.saving
            || self.cinema.saving
            || !self.cinema.load_error.is_empty()
            || !matches!(self.loader.state, LoadState::Ready(_))
        {
            return Task::none();
        }
        if self.cinema.data.needs_link_upgrade() {
            self.fail_catalog_change(labels::SNACHALA_OBNOVITE_SVYAZI_V_KINOTEKE.into());
            return Task::none();
        }
        let update = match self.cinema.change_catalog(command) {
            Ok(update) => update,
            Err(error) => {
                self.fail_catalog_change(error);
                return Task::none();
            }
        };
        self.nav.saving = true;
        self.catalog_error.clear();
        let CatalogUpdate {
            data,
            selection,
            category,
        } = update;
        self.write_cinema(*data, None, move |result| {
            Message::CinemaCatalogUpdated(result.map(|data| CatalogUpdate {
                data,
                selection,
                category: category.clone(),
            }))
        })
    }

    pub(super) fn apply_cinema_catalog(&mut self, update: CatalogUpdate) -> Option<usize> {
        self.cinema.replace_data(*update.data);
        self.cinema.category = update.category;
        update.selection
    }

    pub(super) fn cinema_update(&mut self, a: Action) -> Task<Message> {
        let task = self.apply_cinema_action(a);
        if !self.motion_enabled()
            && self.cinema.mode_progress.take().is_some()
            && self.cinema.draft.is_none()
        {
            self.cinema.release_editor_rows();
        }
        task
    }
    fn apply_cinema_action(&mut self, a: Action) -> Task<Message> {
        if let Action::Atlas(cmd @ atlas::Command::ModeSettled(_)) = a {
            return self.atlas_update(cmd);
        }
        // A click queued on the previous screen must not edit a hidden tile or
        // dismiss the title underneath the membership editor. Async completions
        // still need to release their in-flight state.
        if self.nav.overlay.is_none()
            && self.nav.dialog.is_none()
            && !self.cinema_upgrade_prompt()
            && !matches!(
                a,
                Action::Atlas(_)
                    | Action::Saved(_)
                    | Action::Picked(..)
                    | Action::CoverPrepared(..)
                    | Action::UpgradeCopy(_)
                    | Action::UpgradeCopyReady(_)
                    | Action::ShowLinkUpgrade(_)
            )
            && (self.atlas_popup()
                || (self.browsing_universes()
                    && !self.cinema_present()
                    && !matches!(a, Action::Open(_))))
        {
            return Task::none();
        }
        if !self.cinema.saving {
            if let Action::Journal(cmd) = &a {
                return self.journal_action(cmd.clone());
            }
            if self.cinema.panel.is_some() {
                match a {
                    Action::Close => return self.journal_action(journal::Command::Close),
                    Action::Save => return self.journal_action(journal::Command::Save),
                    Action::Saved(_) => {}
                    _ => return Task::none(),
                }
            }
        }
        // Validate stale clicks before reserving an item from the optimization queue.
        if let Action::StartWatching(id) | Action::MarkWatched(id) = a {
            let c = &self.cinema;
            if c.saving
                || c.trash_confirmation.is_some()
                || c.draft.is_some()
                || c.current.is_some_and(|open| open != id)
                || (c.current.is_none() && self.nav.page != Page::Cinema)
                || c.data.needs_link_upgrade()
                || c.data.catalog.trash.contains(&id)
                || !c.data.titles.get(&id).is_some_and(|t| match a {
                    Action::StartWatching(_) => t.status == PLANNED,
                    _ => can_mark_watched(t),
                })
            {
                return Task::none();
            }
        }
        let editing_title = match &a {
            Action::ToggleReplay
            | Action::Edit
            | Action::Downloaded(_)
            | Action::Status(_)
            | Action::Rate(..) => self.cinema.current,
            Action::StartWatching(id)
            | Action::MarkWatched(id)
            | Action::ToggleEpisode(id, _)
            | Action::SetPriority(id, _)
            | Action::Favorite(id, _)
            | Action::RequestTrash(id)
            | Action::Trash(id, _) => Some(*id),
            _ => None,
        };
        if let Some(id) = editing_title
            && !self.reserve_optimization_item(OptimizationItem::Title(id))
        {
            return Task::none();
        }
        let motion_enabled = self.motion_enabled();
        let c = &mut self.cinema;
        if c.saving
            && !matches!(
                a,
                Action::Saved(_)
                    | Action::ListScrolled(..)
                    | Action::Hover(..)
                    | Action::HoverQuickWatch(..)
                    | Action::HoverTileTicket(..)
                    | Action::HoverRail(_)
                    | Action::HoverAnnouncement(..)
                    | Action::HoverUniverse(..)
                    | Action::HoverTicket(..)
                    | Action::HoverReplay(_)
                    | Action::EpisodePanel(false)
                    | Action::UpgradeCopyReady(_)
                    | Action::Picked(..)
                    | Action::CoverPrepared(..)
            )
        {
            return Task::none();
        }
        if c.trash_confirmation.is_some()
            && !matches!(
                a,
                Action::CancelTrash
                    | Action::HoverRail(false)
                    | Action::Close
                    | Action::Trash(_, true)
                    | Action::Picked(..)
                    | Action::CoverPrepared(..)
            )
        {
            return Task::none();
        }
        if matches!(&a, Action::Sort(sort) if *sort == c.sort) {
            return Task::none();
        }
        let changed_status_set =
            matches!(a, Action::MultiStatus(false)) && c.filter.selection().items.len() > 1;
        let reset_scroll = match &a {
            Action::MultiStatus(_) => changed_status_set,
            Action::WholeSeries(v) => {
                c.filter.excluding
                    && !c.filter.hidden.items.is_empty()
                    && *v != c.filter.whole_series
            }
            Action::FilterCover(v) => *v != c.filter.cover,
            Action::StatusExclusion(next) => {
                *next != c.filter.excluding
                    && (!c.filter.shown.items.is_empty() || !c.filter.hidden.items.is_empty())
            }
            Action::RatingOperator(op) => {
                !c.rating_query.trim().is_empty() && *op != c.rating_operator
            }
            Action::Announcement(i, value) => c.filter.announcements.get(*i) != Some(value),
            Action::Premiere(value) => *value != c.filter.premiere,
            Action::Year(year) => *year != c.filter.year,
            Action::Query(_)
            | Action::RatingQuery(_)
            | Action::Category(_)
            | Action::Filter(_)
            | Action::FilterDownloaded(_)
            | Action::FilterFavorite(_)
            | Action::HideUnranked(_)
            | Action::Sort(_)
            | Action::ReverseSort
            | Action::ResetFilters => true,
            _ => false,
        };
        if reset_scroll {
            c.ordered_ids.take();
            c.list_offset = 0.;
            c.list_header_height = 0.;
        }
        if reset_scroll
            || matches!(
                a,
                Action::New | Action::Open(_) | Action::ToggleFilters | Action::OpenSort
            )
        {
            c.clear_tile_hover();
        }
        match a {
            Action::Atlas(a) => return self.atlas_update(a),
            Action::Journal(_) => return Task::none(),
            Action::ListScrolled(..) if c.atlas.active || self.nav.page != Page::Cinema => {
                return Task::none();
            }
            Action::ListScrolled(offset, header) => {
                c.list_offset = offset;
                c.list_header_height = header;
            }
            Action::Episodes(edit) => c.edit_episodes(edit),
            Action::EpisodePanel(open) => {
                if open
                    && (c.draft.is_some()
                        || c.current
                            .and_then(|id| c.data.titles.get(&id))
                            .is_none_or(|t| t.strip_total(t.seen, t.episodes).is_none()))
                {
                    return Task::none();
                }
                if c.episode_panel == open {
                    return Task::none();
                }
                if open && !c.episode_motion.active() {
                    c.episode_offset = 0.;
                }
                c.episode_panel = open;
                c.replay_hover = false;
                c.replay_hint = Transition::default();
                c.episode_motion.target(
                    if open { 1. } else { 0. },
                    if open { 0.34 } else { 0.27 },
                    self.reduce || self.system_reduce,
                );
            }
            Action::EpisodeOffset(x) => c.episode_offset = x,
            Action::ScrollEpisodes(x) => {
                return iced::widget::operation::scroll_by(
                    episodes::STRIP,
                    iced::widget::scrollable::AbsoluteOffset { x, y: 0. },
                );
            }
            Action::RevealEpisodes(x) => {
                c.episode_offset = x;
                return iced::widget::operation::scroll_to(
                    episodes::STRIP,
                    iced::widget::scrollable::AbsoluteOffset { x, y: 0. },
                );
            }
            Action::ReplayPulse => {
                if motion_enabled && c.pulse_replay() {
                    c.replay_hint.target_symmetric(
                        if c.replay_hint.value() < 0.5 { 1. } else { 0. },
                        0.48,
                        false,
                    );
                }
            }
            Action::HoverReplay(hover) => {
                c.replay_hover = hover && c.episode_panel;
                if c.current.is_some_and(|id| c.replay(id).is_some()) {
                    return Task::none();
                }
                c.replay_hint.target_symmetric(
                    if c.replay_hover { 1. } else { 0. },
                    0.14,
                    self.reduce || self.system_reduce,
                );
            }
            Action::ToggleEpisode(id, n) => {
                if let Some(main) = c.current
                    && c.replay(main).is_some()
                {
                    if main == id && c.draft.is_none() {
                        return self.save_episode(id, n, true);
                    }
                    return Task::none();
                }
                if c.draft.is_none()
                    && !c.data.catalog.trash.contains(&id)
                    // A linked episode cannot remove a first-watch mark in a different title's replay.
                    && c.data.titles.get(&id).is_some_and(|t| t.status != REWATCHING)
                    && c.current.is_some_and(|season| {
                        season == id
                            || c.data
                                .links()
                                .episodes
                                .iter()
                                .any(|e| e.season == season && e.source == id && e.episode == n)
                    })
                {
                    return self.save_episode(id, n, false);
                }
            }
            Action::RevealSeason(id, offset) => {
                return iced::widget::operation::scroll_to(
                    season_strip_id(id),
                    iced::widget::scrollable::AbsoluteOffset { x: offset, y: 0. },
                );
            }
            Action::HoverQuickWatch(id, over) => {
                if over
                    && c.current.is_none()
                    && self.nav.page == Page::Cinema
                    && self.nav.overlay.is_none()
                    && self.nav.dialog.is_none()
                {
                    c.quick_hover = Some(id);
                } else if c.quick_hover == Some(id) {
                    c.quick_hover = None;
                }
            }
            Action::Hover(id, hovered) => {
                if self.nav.page == Page::Cinema
                    && self.nav.overlay.is_none()
                    && self.nav.dialog.is_none()
                    && c.current.is_none()
                {
                    c.hover_tile(id, hovered, self.reduce || self.system_reduce);
                }
            }
            Action::Saved(result) => {
                let undo = c.pending_undo.take();
                let undoing = std::mem::take(&mut c.undoing);
                let notice = c.save_notice.take();
                match (&result, notice) {
                    (Ok(_), Some(text)) => {
                        self.activity_notice = Some((
                            text.into(),
                            false,
                            Instant::now() + std::time::Duration::from_secs(4),
                        ))
                    }
                    (Err(error), _) => {
                        self.activity_notice = Some((
                            labels::format_label!(
                                FORMAT_NE_UDALOS_SOKHRANIT_IZMENENIYA_KINOTEKI[error]
                            ),
                            true,
                            Instant::now() + std::time::Duration::from_secs(4),
                        ))
                    }
                    _ => {}
                }
                c.saving = false;
                match result {
                    Ok(next) => {
                        let ticket_change = c.current.and_then(|id| {
                            let before = c.data.titles.get(&id)?.favorite;
                            let after = next.titles.get(&id)?.favorite;
                            (before != after).then_some((after, c.ticket_reveal, c.ticket_star))
                        });
                        c.replace_data(*next);
                        if c.current.is_none() {
                            c.clear_tile_hover();
                        }
                        if !undoing {
                            c.undo = undo;
                        }
                        c.saved_panel();
                        c.error.clear();
                        c.upgrade_prompt = false;
                        c.upgrade_error.clear();
                        if c.current
                            .is_some_and(|id| c.data.catalog.trash.contains(&id))
                        {
                            c.close()
                        }
                        if let Some(id) = c.current {
                            c.show(id);
                            if let Some((favorite, mut reveal, mut star)) = ticket_change {
                                let reduce = self.reduce || self.system_reduce;
                                reveal.target(0., 0.28, reduce);
                                star.target(u8::from(favorite) as f32, 0.32, reduce);
                                c.ticket_reveal = reveal;
                                c.ticket_star = star;
                            }
                        }
                        let intent = c.pending_exit;
                        c.clear_editor();
                        if let Some(intent) = intent.filter(|intent| *intent != Intent::Close) {
                            c.close();
                            return Task::done(Message::Navigate(intent));
                        }
                    }
                    Err(e) => {
                        c.pending_exit = None;
                        c.atlas.failed();
                        if c.upgrade_prompt {
                            c.upgrade_error = e;
                        } else {
                            c.error = e;
                        }
                    }
                }
            }
            Action::ShowLinkUpgrade(show) => {
                c.upgrade_prompt = show && c.data.needs_link_upgrade();
                if c.upgrade_prompt {
                    self.upgrade_choice = UpgradeChoice::default();
                }
                c.upgrade_error.clear();
            }
            Action::OpenOtherLibrary => {
                c.upgrade_prompt = false;
                return Task::done(Message::ChooseLibrary(false));
            }
            Action::UpgradeLinks => {
                if !c.upgrade_prompt || !c.data.needs_link_upgrade() {
                    return Task::none();
                }
                let LoadState::Ready(session) = &self.loader.state else {
                    return Task::none();
                };
                let library = session.library.clone();
                let old = c.data.clone();
                c.saving = true;
                return super::super::worker::run(
                    move || {
                        library
                            .lock()
                            .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA)?
                            .migrate_cinema_links(&old)
                            .map(Box::new)
                            .map_err(|e| e.to_string())
                    },
                    |result| msg(Action::Saved(result)),
                );
            }
            Action::PickUpgradeCopy => {
                if c.upgrade_prompt && c.data.needs_link_upgrade() && !self.demo {
                    return Self::on_window(move |_| {
                        msg(Action::UpgradeCopy(
                            crate::platform::macos::pick_library_directory(
                                objc2::MainThreadMarker::new().expect("window thread"),
                                true,
                            ),
                        ))
                    });
                }
            }
            Action::UpgradeCopy(parent) => {
                let Some(parent) =
                    parent.filter(|_| c.upgrade_prompt && c.data.needs_link_upgrade())
                else {
                    return Task::none();
                };
                let LoadState::Ready(session) = &self.loader.state else {
                    return Task::none();
                };
                let Some(settings) = self.settings_dir.clone() else {
                    c.upgrade_error = labels::PAPKA_NASTROEK_NEDOSTUPNA_2.into();
                    return Task::none();
                };
                let library = session.library.clone();
                let old = c.data.clone();
                let reduce = self.reduce;
                c.saving = true;
                return super::super::worker::run(
                    move || {
                        let path = library
                            .lock()
                            .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA)?
                            .copy_and_upgrade_cinema(&old, &parent)
                            .map_err(|e| e.to_string())?;
                        super::super::session::Session::connect(&settings, &path, false, reduce)
                            .map(Box::new)
                    },
                    |result| msg(Action::UpgradeCopyReady(result)),
                );
            }
            Action::UpgradeCopyReady(result) => {
                c.saving = false;
                match result {
                    Ok(session) => return self.update(Message::Connected(Ok(*session))),
                    Err(error) => c.upgrade_error = error,
                }
            }
            Action::New => {
                if !self.can_create()
                    || !self.cinema.load_error.is_empty()
                    || self.cinema.data.needs_link_upgrade()
                {
                    return Task::none();
                }
                let c = &mut self.cinema;
                let mut t = Title::new(
                    c.category
                        .clone()
                        .or_else(|| c.data.catalog.categories.first().cloned())
                        .unwrap_or_default(),
                );
                t.premiere = Local::now().date_naive().format("%Y-%m-%d").to_string();
                if t.category == DEFAULT_CATEGORIES[2] || t.category == DEFAULT_CATEGORIES[1] {
                    t.film = false;
                    t.episodes = None;
                }
                t.style = Some(t.project_style());
                c.edit(t);
                c.dates[ReleaseDate::End.index()] = c.dates[ReleaseDate::Premiere.index()].clone();
            }
            Action::Open(id) => {
                if c.draft.is_none()
                    && c.data.titles.contains_key(&id)
                    && !c.data.catalog.trash.contains(&id)
                    && c.current != Some(id)
                {
                    if let Some(old) = c.current {
                        c.trail.push(old)
                    }
                    c.show(id);
                    c.error.clear();
                }
            }
            Action::Close | Action::CancelTrash if c.trash_confirmation.is_some() => {
                c.trash_confirmation = None;
            }
            Action::CancelTrash => {}
            Action::Close => {
                if c.pending_exit.take().is_some() {
                    return Task::none();
                }
                if c.calendar.take().is_some() {
                    return Task::none();
                }
                if c.link_settings.as_mut().is_some_and(|settings| {
                    settings.form.take().is_some() || settings.picker.take().is_some()
                }) {
                    return Task::none();
                }
                if let Some(settings) = c.link_settings.take() {
                    c.draft_links = settings.original;
                    c.short_name = c
                        .current
                        .and_then(|id| c.draft_links.find(id))
                        .map_or(String::new(), |(_, work)| work.short.clone());
                } else if c.dirty {
                    c.pending_exit = Some(Intent::Close)
                } else if c.draft.is_some() {
                    c.leave_editor();
                } else {
                    let panel = c.return_panel.take();
                    c.close();
                    if let Some(p) = panel {
                        return p.restore(c);
                    }
                }
            }
            Action::Discard => {
                if let Some(intent) = c.pending_exit.filter(|intent| *intent != Intent::Close) {
                    c.close();
                    return Task::done(Message::Navigate(intent));
                }
                c.leave_editor();
            }
            Action::Stay => c.pending_exit = None,
            Action::Back => {
                if c.draft.is_none()
                    && let Some(prev) = c.trail.pop()
                {
                    c.show(prev);
                }
            }
            Action::Edit => {
                if !c.data.needs_link_upgrade()
                    && c.draft.is_none()
                    && let Some(t) = c.current.and_then(|id| c.data.titles.get(&id)).cloned()
                {
                    c.edit(t)
                }
            }
            Action::Links => {
                if let Some(title) = &c.draft
                    && c.link_settings.is_none()
                {
                    let original = c.draft_links.clone();
                    c.draft_links.prepare(title.id, &title.name);
                    let (chronology, work) = c.draft_links.find(title.id).unwrap();
                    c.link_settings = Some(LinkSettings {
                        form: None,
                        pages: Default::default(),
                        original,
                        show_order: false,
                        crossovers: false,
                        active_filter: String::new(),
                        picker: None,
                        changed: false,
                        expanded: [work.id].into(),
                        target: None,
                        query: String::new(),
                        name: chronology.name.clone(),
                        error: String::new(),
                    });
                }
            }
            Action::HoverRail(hover) => {
                if c.current.is_some() && c.draft.is_none() {
                    c.rail_label.target(
                        u8::from(hover) as f32,
                        if hover { 0.21 } else { 0.17 },
                        self.reduce || self.system_reduce,
                    );
                }
            }
            Action::ToggleRail => {
                if c.draft.is_none()
                    && c.current
                        .is_some_and(|id| c.data.links().find(id).is_some())
                {
                    c.rail_hidden = !c.rail_hidden;
                    c.rail_motion.target(
                        u8::from(c.rail_hidden) as f32,
                        0.23,
                        self.reduce || self.system_reduce,
                    );
                    if !self.demo
                        && let (Some(dir), LoadState::Ready(session)) =
                            (&self.settings_dir, &self.loader.state)
                        && let Err(error) =
                            crate::storage::settings::SettingsStore::save_cinema_rail_hidden(
                                dir,
                                &session.path,
                                c.rail_hidden,
                            )
                    {
                        c.error = format!("Не удалось сохранить вид связей: {error}");
                    }
                }
            }
            Action::ToggleLinked(id) => {
                if c.link_settings
                    .as_ref()
                    .is_some_and(|s| s.show_order && s.form.is_none())
                    && !c.expanded_episodes.remove(&id)
                {
                    c.expanded_episodes.insert(id);
                }
            }
            Action::CrossoverView(show) => {
                c.related_open = show;
                c.related_motion.target(
                    if show { 1. } else { 0. },
                    0.26,
                    self.reduce || self.system_reduce,
                );
            }
            Action::CrossoverTab => {
                if let Some(s) = &mut c.link_settings {
                    s.crossovers = true;
                    s.show_order = false;
                }
            }
            Action::CrossoverSearch(v) => {
                if let Some(s) = &mut c.link_settings {
                    s.active_filter = v;
                }
            }
            Action::CrossoverPicker(open) => {
                if let Some(s) = &mut c.link_settings {
                    s.picker = open.then(CrossoverPicker::default);
                    if open {
                        return iced::widget::operation::focus("crossover-query");
                    }
                }
            }
            Action::CrossoverQuery(v) => {
                if let Some(picker) = c.link_settings.as_mut().and_then(|s| s.picker.as_mut())
                    && let Some((owner, _)) = c.current.and_then(|id| c.draft_links.find(id))
                    && picker.query != v
                {
                    picker.matches = crossover_matches(&c.data, &c.draft_links, owner.id, &v);
                    picker.query = v;
                }
            }
            Action::AddCrossover(id) => {
                if let Some(s) = &mut c.link_settings
                    && s.picker.is_some()
                    && let Some(title) = c.data.titles.get(&id)
                    && !c.data.catalog.trash.contains(&id)
                    && let Some((owner, _)) = c.current.and_then(|id| c.draft_links.find(id))
                {
                    let owner = owner.id;
                    c.draft_links.prepare(id, &title.name);
                    let other = c.draft_links.find(id).unwrap().0.id;
                    s.changed |= c.draft_links.set_crossover(owner, other, true);
                    s.active_filter.clear();
                    s.picker = None;
                }
            }
            Action::RemoveCrossover(other) => {
                if let Some(s) = &mut c.link_settings
                    && let Some((owner, _)) = c.current.and_then(|id| c.draft_links.find(id))
                {
                    s.changed |= c.draft_links.set_crossover(owner.id, other, false);
                }
            }
            Action::ShowLinkOrder(show) => {
                if let Some(settings) = &mut c.link_settings {
                    settings.crossovers = false;
                    settings.show_order = show;
                    settings.form = None;
                }
            }
            Action::FinishLinks(apply) => {
                if c.link_settings
                    .as_ref()
                    .is_some_and(|settings| !apply || settings.error.is_empty())
                {
                    let settings = c.link_settings.take().unwrap();
                    if !apply || !settings.changed {
                        c.draft_links = settings.original;
                    } else {
                        c.dirty |= c.draft_links != settings.original;
                    }
                    c.short_name = c
                        .current
                        .and_then(|id| c.draft_links.find(id))
                        .map_or(String::new(), |(_, work)| work.short.clone());
                }
            }
            Action::ShortName(value) => {
                if let Some(title) = &c.draft {
                    c.short_name = value.chars().take(64).collect();
                    c.dirty |= c
                        .draft_links
                        .set_short(title.id, &title.name, &c.short_name);
                }
            }
            Action::ChronologyName(value) => {
                if let (Some(id), Some(settings)) = (c.current, &mut c.link_settings) {
                    settings.name = value.chars().take(96).collect();
                    let before = c
                        .draft_links
                        .find(id)
                        .map(|(chrono, _)| chrono.name.clone());
                    match c.draft_links.rename(id, &settings.name) {
                        Ok(()) => {
                            settings.error.clear();
                            settings.changed |= before.as_deref()
                                != c.draft_links
                                    .find(id)
                                    .map(|(chrono, _)| chrono.name.as_str());
                        }
                        Err(error) => settings.error = error.into(),
                    }
                }
            }
            Action::ExpandWork(work) => {
                if let Some(settings) = &mut c.link_settings
                    && !settings.expanded.remove(&work)
                {
                    settings.expanded.insert(work);
                }
            }
            Action::LinkFinder(target) => {
                if let Some(settings) = &mut c.link_settings {
                    settings.target = target.filter(|_| settings.target != target);
                    settings.query.clear();
                }
            }
            Action::Cover => return self.open_cinema_cover(),
            Action::Attach => {
                if !self.demo && c.draft.is_some() && c.cover_request.is_none() {
                    let request = Uuid::new_v4();
                    c.cover_request = Some(CoverRequest::Picking(request));
                    return Self::on_window(move |_| {
                        msg(Action::Picked(
                            request,
                            crate::platform::macos::pick_cover(
                                objc2::MainThreadMarker::new().expect("window thread"),
                            ),
                        ))
                    });
                }
            }
            Action::Picked(request, path) => {
                if c.cover_request == Some(CoverRequest::Picking(request)) {
                    c.cover_request = None;
                    let Some(path) = path else {
                        return Task::none();
                    };
                    c.cover_request = Some(CoverRequest::Loading(request));
                    c.error.clear();
                    return super::super::worker::run(
                        move || DraftCover::read(&path),
                        move |result| msg(Action::CoverPrepared(request, result)),
                    );
                }
            }
            Action::CoverPrepared(request, result) => {
                if c.cover_request == Some(CoverRequest::Loading(request))
                    && let Some(draft) = &mut c.draft
                {
                    c.cover_request = None;
                    match result {
                        Ok(cover) => {
                            draft.cover = true;
                            c.draft_cover = Some(cover);
                            c.dirty = true;
                            c.error.clear();
                        }
                        Err(error) => {
                            return self.cinema_form_error(labels::format_label!(
                                FORMAT_NE_UDALOS_ZAGRUZIT_OBLOZHKU[error]
                            ));
                        }
                    }
                }
            }
            Action::RemoveCover => {
                if let Some(t) = &mut c.draft {
                    t.cover = false;
                    t.cover_digest = None;
                    c.draft_cover = None;
                    c.cover_request = None;
                    c.dirty = true
                }
            }
            Action::DetailRatings(show) => {
                c.detail_ratings = show;
                c.extra_settings = false;
            }
            Action::ExtraSettings => {
                if c.length_limit() > 0 {
                    c.select_length(c.length_selection.clamp(1, c.length_limit()));
                }
                c.extra_settings = true;
                c.detail_ratings = false;
                return c.reveal_length();
            }
            Action::EditDescription(action) => {
                if let Some(t) = &mut c.draft {
                    let editing = action.is_edit();
                    c.description_editor.perform(action);
                    if editing {
                        t.description = c.description_editor.text();
                        c.dirty = true;
                    }
                }
            }
            Action::SelectText(field, action) => {
                if c.current.is_some() && c.draft.is_none() && !action.is_edit() {
                    match field {
                        ViewText::Title => &mut c.viewed_title,
                        ViewText::Description => &mut c.description_editor,
                    }
                    .perform(action);
                }
            }
            Action::ScrollLengths(x) => {
                return iced::widget::operation::scroll_by(
                    extras::STRIP,
                    iced::widget::scrollable::AbsoluteOffset { x, y: 0. },
                );
            }
            Action::LengthOffset(offset) => c.length_offset = offset,
            Action::SelectLength(n) => {
                if c.extra_settings && (1..=c.length_limit()).contains(&n) {
                    c.select_length(n);
                }
            }
            Action::JumpLength(v) => {
                if c.extra_settings {
                    c.length_jump = v;
                    if let Ok(n) = c.length_jump.trim().parse::<u32>()
                        && (1..=c.length_limit()).contains(&n)
                    {
                        c.length_selection = n;
                        return c.reveal_length();
                    }
                }
            }
            Action::EditLength(n) => {
                if c.draft.as_ref().is_some_and(|t| !t.film)
                    && c.extra_settings
                    && c.valid_jump()
                    && n == c.length_selection
                {
                    c.lengths.entry(n).or_insert_with(|| c.minutes.clone());
                    c.dirty = true;
                    return Task::batch([
                        iced::widget::operation::focus("extra-duration"),
                        iced::widget::operation::select_all("extra-duration"),
                    ]);
                }
            }
            Action::RemoveLength(n) => {
                if c.draft.is_some() && c.lengths.remove(&n).is_some() {
                    c.dirty = true;
                    c.select_length(n.min(c.length_limit()).max(1));
                    c.error.clear();
                }
            }
            Action::AddAlias => {
                if c.draft.is_some() {
                    let i = c
                        .aliases
                        .iter()
                        .position(|s| s.trim().is_empty())
                        .unwrap_or_else(|| {
                            c.aliases.push(String::new());
                            c.aliases.len() - 1
                        });
                    c.editing_alias = Some(i);
                    return iced::widget::operation::focus("alias-edit");
                }
            }
            Action::EditAlias(i) => {
                if c.draft.is_some() {
                    c.editing_alias = i.filter(|i| *i < c.aliases.len());
                    if c.editing_alias.is_some() {
                        return iced::widget::operation::focus("alias-edit");
                    }
                    return iced::widget::operation::snap_to_end("aliases");
                }
            }
            Action::RemoveAlias(i) => {
                if c.draft.is_some() && i < c.aliases.len() {
                    c.dirty |= !c.aliases.remove(i).trim().is_empty();
                    c.editing_alias = c
                        .editing_alias
                        .filter(|&n| n != i)
                        .map(|n| if n > i { n - 1 } else { n });
                }
            }
            Action::Field(key, value) => {
                if let Some(t) = &mut c.draft {
                    match key {
                        Field::Alias(i) => {
                            if let Some(alias) = c.aliases.get_mut(i) {
                                *alias = value
                            }
                        }
                        Field::Minutes => c.minutes = value,
                        Field::EpisodeLength(n) => {
                            if let Some(length) = c.lengths.get_mut(&n) {
                                *length = value;
                            }
                        }
                        Field::Name => t.name = value,
                        Field::LinkName => t.link_name = value,
                        Field::Season => c.season = value,
                        Field::Part => c.part = value,
                        Field::Date(field) => c.dates[field.index()] = value,
                        Field::Seen => {
                            c.seen_edited = true;
                            c.seen = value
                        }
                        Field::Episodes => {
                            c.total_edited = true;
                            c.total = value
                        }
                        Field::Category => {
                            if value.is_empty() {
                                set_default_category(t, &c.data.catalog.categories);
                            } else {
                                t.category = value;
                            }
                        }
                        Field::Release => t.release = value,
                    }
                    c.dirty = true
                }
            }
            Action::Calendar(field) => {
                if c.draft.is_some() {
                    let value = &c.dates[field.index()];
                    let day = parse_release_day(value)
                        .or_else(|| {
                            value
                                .parse()
                                .ok()
                                .and_then(|year| NaiveDate::from_ymd_opt(year, 1, 1))
                        })
                        .unwrap_or_else(|| Local::now().date_naive());
                    c.calendar = day.with_day(1).map(|month| (field, month));
                }
            }
            Action::CalendarMonth(next) => {
                if let Some((_, month)) = &mut c.calendar {
                    let shift = chrono::Months::new(1);
                    if let Some(new) = if next {
                        month.checked_add_months(shift)
                    } else {
                        month.checked_sub_months(shift)
                    } {
                        *month = new;
                    }
                }
            }
            Action::CalendarDay(day) => {
                if let Some((field, _)) = c.calendar.take() {
                    let date = format_release_day(day);
                    if c.dates[field.index()] != date {
                        c.dates[field.index()] = date;
                        c.dirty = true;
                    }
                }
            }
            Action::Film(f) => {
                if let Some(t) = &mut c.draft
                    && t.film != f
                {
                    t.film = f;
                    c.format_motion.target(
                        if f { 0. } else { 1. },
                        0.26,
                        self.reduce || self.system_reduce,
                    );
                    if !custom_category(&t.category) {
                        set_default_category(t, &c.data.catalog.categories);
                    }
                    c.error.clear();
                    c.dirty = true
                }
            }
            Action::Style(style) => {
                if let Some(t) = &mut c.draft
                    && t.project_style() != style
                {
                    t.style = Some(style);
                    if !custom_category(&t.category) {
                        set_default_category(t, &c.data.catalog.categories);
                    }
                    c.dirty = true;
                }
            }
            Action::Upcoming(v) => {
                if let Some(t) = &mut c.draft {
                    t.upcoming = v;
                    c.dirty = true;
                }
            }
            Action::FilmWatched(v) => {
                if c.draft.as_ref().is_some_and(|t| t.film) {
                    c.film_watched = v;
                    c.dirty = true;
                }
            }
            Action::HoverTileTicket(id, kind, hover) => {
                let key = (id, kind);
                if c.current.is_none() {
                    if hover {
                        for (other, motion) in &mut c.tile_tickets {
                            if *other != key {
                                motion.target(0., 0.3, self.reduce || self.system_reduce);
                            }
                        }
                    }
                    if !hover && (self.reduce || self.system_reduce) {
                        c.tile_tickets.remove(&key);
                    } else {
                        c.tile_tickets.entry(key).or_default().target(
                            u8::from(hover) as f32,
                            0.34,
                            self.reduce || self.system_reduce,
                        );
                    }
                }
            }
            Action::HoverUniverse(id, hover) => {
                if c.current == Some(id) && c.draft.is_none() {
                    c.universe_hover
                        .target(f32::from(hover), 0.36, !motion_enabled);
                }
            }
            Action::HoverAnnouncement(id, hover) => {
                if c.current == Some(id) && c.draft.is_none() {
                    c.announcement_reveal
                        .target(u8::from(hover) as f32, 0.2, !motion_enabled);
                }
            }
            Action::HoverTicket(id, hover) => {
                if c.current == Some(id) && c.draft.is_none() && !c.data.titles[&id].favorite {
                    c.ticket_reveal
                        .target(u8::from(hover) as f32, 0.28, !motion_enabled);
                }
            }
            Action::SetPriority(id, priority) => {
                if c.current == Some(id)
                    && c.draft.is_none()
                    && !c.data.needs_link_upgrade()
                    && let Some(t) = c.data.titles.get(&id)
                    && t.status == PLANNED
                    && c.data.priority(id) != priority
                {
                    let mut next = c.data.clone();
                    next.plans
                        .entry(id)
                        .or_insert(PlanEntry {
                            priority: None,
                            added: t.updated,
                        })
                        .priority = priority;
                    return self.persist_cinema(next, None, "Приоритет обновлён");
                }
            }
            Action::Favorite(id, favorite) => {
                if c.current == Some(id) && c.draft.is_none() && !c.data.needs_link_upgrade() {
                    let mut next = c.data.clone();
                    if let Some(t) = next.titles.get_mut(&id)
                        && t.favorite != favorite
                    {
                        t.favorite = favorite;
                        return self.persist_cinema(next, None, labels::OTMETKA_OBNOVLENA);
                    }
                }
            }
            Action::Downloaded(downloaded) => {
                if c.draft.is_none()
                    && let Some(id) = c.current
                {
                    let mut next = c.data.clone();
                    if let Some(t) = next.titles.get_mut(&id) {
                        t.downloaded = downloaded;
                        return self.persist_cinema(next, None, labels::OTMETKA_OBNOVLENA);
                    }
                }
            }
            Action::Status(_)
            | Action::ToggleReplay
            | Action::StartWatching(_)
            | Action::MarkWatched(_) => {
                let selected = match a {
                    Action::StartWatching(id) | Action::MarkWatched(id) => Some(id),
                    _ => c.current,
                };
                if c.draft.is_none()
                    && let Some(id) = selected
                {
                    let mut next = c.data.clone();
                    if let Some(t) = next.titles.get_mut(&id) {
                        let previous = t.status;
                        let v = match a {
                            Action::StartWatching(_) => WATCHING,
                            Action::MarkWatched(_) => WATCHED,
                            Action::Status(v) if v == previous => return Task::none(),
                            Action::Status(v) => v,
                            _ if !c.episode_panel || !t.replay_ready() => return Task::none(),
                            _ if previous == REWATCHING => WATCHED,
                            _ => REWATCHING,
                        };
                        t.set_viewing_status(v);
                        if t.status != v || t == &c.data.titles[&id] {
                            return Task::none();
                        }
                        let notice = if matches!(a, Action::StartWatching(_)) {
                            "Статус изменён на «Смотрю»"
                        } else if matches!(a, Action::MarkWatched(_)) {
                            "Отмечено как просмотренное"
                        } else if v == REWATCHING || previous == REWATCHING {
                            if v == REWATCHING {
                                "Пересмотр включён"
                            } else {
                                "Пересмотр выключен"
                            }
                        } else {
                            labels::STATUS_PROSMOTRA_OBNOVLYON
                        };
                        t.updated = chrono::Utc::now();
                        return self.persist_cinema(next, None, notice);
                    }
                }
            }
            Action::Rate(i, n) => {
                let set = |t: &mut Title| {
                    t.ratings[i] = if t.ratings[i] == n { 0 } else { n };
                };
                if let Some(t) = &mut c.draft {
                    set(t);
                    c.dirty = true
                } else if let Some(id) = c.current {
                    let mut next = c.data.clone();
                    if let Some(t) = next.titles.get_mut(&id) {
                        set(t);
                        t.updated = chrono::Utc::now();
                        return self.persist_cinema(next, None, labels::OTSENKA_SOKHRANENA);
                    }
                }
            }
            Action::Query(q) => {
                self.focus = Some(Focus::Search);
                c.query = q;
            }
            Action::RatingOperator(operator) => {
                self.focus = Some(Focus::CinemaRating(operator));
                c.rating_operator = operator;
            }
            Action::RatingQuery(value) => {
                if c.filters_open && c.section == FilterSection::Rating {
                    self.focus = Some(Focus::RatingInput);
                }
                c.rating_query = value;
            }
            Action::Category(cat) => c.category = cat,
            Action::Filter(status) => {
                if c.filters_open
                    && c.section == FilterSection::Status
                    && let Some(i) = status
                {
                    self.focus = Some(Focus::StatusChoice(i));
                }
                c.filter.select(status);
                c.sync_priority_filter();
            }
            Action::Section(section) => {
                self.focus = Some(Focus::CinemaSection(section));
                if c.section != section {
                    c.filter_reveal = motion_enabled.then(Instant::now);
                    c.section = section;
                }
            }
            Action::Premiere(v) => {
                c.filter.premiere = v;
                if v != journal::Premiere::All && c.filter.announcements[0] == Some(false) {
                    c.filter.announcements[0] = None;
                }
            }
            Action::Year(year) => c.filter.year = year,
            Action::Announcement(i, v) => {
                c.filter.announcements[i] = v;
                if i == 0 && v == Some(false) {
                    c.filter.premiere = journal::Premiere::All;
                }
            }
            Action::MultiStatus(enabled) => {
                self.focus = Some(Focus::StatusMulti);
                c.filter.set_multi(enabled);
                if changed_status_set {
                    c.sync_priority_filter();
                }
            }
            Action::StatusExclusion(excluding) => {
                self.focus = Some(Focus::StatusMode);
                c.filter.excluding = excluding;
                c.sync_priority_filter();
            }
            Action::WholeSeries(v) => {
                if c.filters_open && c.section == FilterSection::Status && c.filter.excluding {
                    self.focus = Some(Focus::WholeSeries);
                }
                c.filter.whole_series = v;
            }
            Action::FilterCover(v) => {
                if c.filters_open && c.section == FilterSection::Rating {
                    self.focus = Some(Focus::CinemaCover(v));
                }
                c.filter.cover = v;
            }
            Action::FilterFavorite(v) => c.favorites_only = v,
            Action::FilterDownloaded(v) => c.downloaded_only = v,
            Action::HideUnranked(on) => {
                c.hide_unranked = on && c.sort == CinemaSort::Priority && c.planned_only()
            }
            Action::Sort(sort) => {
                if sort == CinemaSort::Priority && !c.planned_only() {
                    return Task::none();
                }
                if sort != CinemaSort::Priority {
                    c.hide_unranked = false;
                }
                if c.sort != sort {
                    c.sort = sort;
                    c.sort_direction = sort.default_direction();
                }
            }
            Action::ReverseSort => {
                c.sort_direction = match c.sort_direction {
                    Direction::Ascending => Direction::Descending,
                    Direction::Descending => Direction::Ascending,
                };
            }
            Action::OpenSort => {
                c.section = FilterSection::Sort;
                self.focus = Some(Focus::CinemaSection(c.section));
                c.filters_open = true;
                c.filter_reveal = None;
            }
            Action::ToggleFilters => {
                self.focus = Some(Focus::Filters);
                c.filters_open = !c.filters_open;
                c.filter_reveal = None;
            }
            Action::ResetFilters => {
                self.focus = Some(Focus::FilterReset);
                c.query.clear();
                c.rating_query.clear();
                c.rating_operator = RatingOperator::default();
                c.filter = StatusFilter::default();
                c.sync_priority_filter();
                c.downloaded_only = false;
                c.favorites_only = false;
            }

            Action::LinkQuery(v) => {
                if let Some(settings) = &mut c.link_settings {
                    settings.query = v;
                }
            }
            action @ (Action::AddLink(_)
            | Action::MoveInOrder(_, _)
            | Action::UnlinkWork(_)
            | Action::UnlinkPart(_)) => c.change_links(action),
            Action::Save => {
                if c.calendar.is_some() || c.link_settings.is_some() {
                    return Task::none();
                }
                if c.loading_cover() {
                    self.activity_toast(labels::COVER_STILL_LOADING, true);
                    return Task::none();
                }
                if c.cover_request.is_some() {
                    return Task::none();
                }
                let Some(mut t) = c.draft.clone() else {
                    return Task::none();
                };
                t.name = t.name.trim().into();
                t.style = Some(t.project_style());
                let dates = [
                    (ReleaseDate::Premiere, &mut t.premiere),
                    (ReleaseDate::End, &mut t.end),
                ];
                for (field, target) in dates {
                    if t.film && !matches!(field, ReleaseDate::Premiere) {
                        continue;
                    }
                    match normalize_release_date(&c.dates[field.index()], field) {
                        Ok(date) => *target = date,
                        Err(error) => {
                            return self.cinema_form_error(error);
                        }
                    }
                }
                if t.film {
                    t.set_viewing_status(if c.film_watched {
                        WATCHED
                    } else if matches!(t.status, WATCHED | REWATCHING) {
                        PLANNED
                    } else {
                        t.status
                    });
                } else {
                    let Ok(seen) = c.seen.trim().parse() else {
                        return self
                            .cinema_form_error(labels::VVEDITE_KOLICHESTVO_PROSMOTRENNYKH_SERIY);
                    };
                    let total = if c.total.trim().is_empty() {
                        None
                    } else if let Ok(n) = c.total.trim().parse() {
                        Some(n)
                    } else {
                        return self.cinema_form_error(labels::VVEDITE_TSELOE_CHISLO_SERIY);
                    };
                    if c.seen_edited || c.total_edited || seen != t.seen || total != t.episodes {
                        let fill_unknown = !c.seen_edited
                            && t.status == WATCHED
                            && t.episodes.is_none()
                            && seen == t.seen;
                        t.set_series_progress(
                            if fill_unknown {
                                total.unwrap_or(seen)
                            } else {
                                seen
                            },
                            total,
                        );
                    }
                }
                if c.draft_links.episodes.iter().any(|e| {
                    (e.season == t.id && (t.film || t.episodes.is_none_or(|n| e.anchor > n)))
                        || (e.source == t.id && t.episodes.is_none_or(|n| e.episode > n))
                }) {
                    return self.cinema_form_error(
                        "Сначала уберите связи с недоступными сериями во вкладке «Порядок показа»",
                    );
                }
                if let Err(e) = t.validate() {
                    return self.cinema_form_error(e.to_string());
                }
                t.updated = chrono::Utc::now();
                let mut next = c.data.clone();
                let created = !next.titles.contains_key(&t.id);
                if created {
                    next.catalog.ids.push(t.id)
                }
                if !t.film {
                    match seasons::parse(&c.season, &c.part) {
                        Ok(Some(v)) => {
                            next.season_numbers.insert(t.id, v);
                        }
                        Ok(None) => {
                            next.season_numbers.remove(&t.id);
                        }
                        Err(err) => return self.cinema_form_error(err),
                    }
                } else {
                    next.season_numbers.remove(&t.id);
                }
                let (minutes, lengths) = match journal::parse_lengths(&c.minutes, &c.lengths, &t) {
                    Ok(v) => v,
                    Err((episode, reason)) => {
                        if let Some(n) = episode {
                            if t.episodes.is_none() {
                                c.extra_settings = false;
                                c.detail_ratings = false;
                                return self.cinema_form_error(format!(
                                    "Укажите количество серий, чтобы исправить длительность серии {n}."
                                ));
                            }
                            c.select_length(n);
                        }
                        c.extra_settings = true;
                        c.detail_ratings = false;
                        let reveal = c.reveal_length();
                        return Task::batch([reveal, self.cinema_form_error(reason)]);
                    }
                };
                let profile = next.journal.entry(t.id).or_default();
                if c.aliases != journal::alias_rows(&profile.aliases) {
                    profile.aliases = journal::encode_aliases(&c.aliases);
                }
                let previous = profile.minutes;
                profile.minutes = minutes;
                profile.episode_minutes = lengths;
                for v in &mut profile.history {
                    if !v.custom_time
                        && (v.minutes.is_none() || v.minutes == previous && minutes.is_some())
                        && v.film == t.film
                    {
                        v.minutes = minutes;
                    }
                }
                if *profile == Default::default() {
                    next.journal.remove(&t.id);
                }
                next.titles.insert(t.id, t);
                next.catalog.links = c.draft_links.clone();
                let cover = c.draft_cover.as_ref().map(|cover| cover.bytes.clone());
                return self.persist_cinema(
                    next,
                    cover,
                    if created {
                        labels::TAYTL_SOZDAN
                    } else {
                        labels::IZMENENIYA_TAYTLA_SOKHRANENY
                    },
                );
            }
            Action::RequestTrash(id) => {
                if c.current == Some(id)
                    && c.data.titles.contains_key(&id)
                    && !c.data.catalog.trash.contains(&id)
                    && !c.data.needs_link_upgrade()
                {
                    c.trash_confirmation = Some(id);
                }
            }
            Action::Trash(id, trash) => {
                if trash {
                    if c.trash_confirmation != Some(id) {
                        return Task::none();
                    }
                    c.trash_confirmation = None;
                }
                let mut next = c.data.clone();
                if !next.titles.contains_key(&id) || next.catalog.trash.contains(&id) == trash {
                    return Task::none();
                }
                if trash {
                    next.catalog.trash.push(id)
                } else {
                    next.catalog.trash.retain(|v| *v != id)
                }
                return self.persist_cinema(
                    next,
                    None,
                    if trash {
                        labels::TAYTL_UDALYON_I_NAKHODITSYA_V
                    } else {
                        labels::TAYTL_VOSSTANOVLEN_IZ_KORZINY
                    },
                );
            }
        }
        if reset_scroll {
            iced::widget::operation::snap_to(
                iced::widget::Id::new("cinema-list"),
                iced::widget::scrollable::RelativeOffset::START,
            )
        } else {
            Task::none()
        }
    }
    fn cinema_title(&self) -> Option<&Title> {
        let cinema = &self.cinema;
        cinema
            .draft
            .as_ref()
            .or_else(|| cinema.current.and_then(|id| cinema.data.titles.get(&id)))
    }

    pub(super) fn cinema_cover_title(&self) -> Option<&str> {
        self.cinema_title()
            .map(|title| title.name.as_str())
            .filter(|name| !name.is_empty())
    }

    fn rail_toggle(&self) -> Element<'static, Message> {
        let (label, icon) = if self.cinema.rail_hidden {
            ("Показать связи", Icon::PanelOpen)
        } else {
            ("Скрыть связи", Icon::PanelClose)
        };
        let progress = self.cinema.rail_label.value();
        // Keep the left edge fixed while the caption unfolds into the header spacer.
        let caption = container(text(label).size(13).wrapping(text::Wrapping::None).style(
            move |theme: &iced::Theme| text::Style {
                color: Some(theme.palette().text.scale_alpha(progress)),
            },
        ))
        .padding(iced::Padding::ZERO.left(6. * progress))
        .width(112. * progress)
        .clip(true);
        let glyph = icon
            .view()
            .width(16)
            .height(16)
            .style(|t, _| iced::widget::svg::Style {
                color: Some(t.palette().text),
            });
        let action = msg(Action::ToggleRail);
        let control = mouse_area(
            button(row![glyph, caption].align_y(iced::Alignment::Center))
                .height(32)
                .padding(8)
                .on_press(action.clone())
                .style(|t, s| tokens::control(t, s, false, false)),
        )
        .on_enter(msg(Action::HoverRail(true)))
        .on_exit(msg(Action::HoverRail(false)));
        self.accessible_control("cinema-rail-toggle".into(), label, true, action, control)
    }

    fn selected_cover(&self, title: &Title) -> Option<&Handle> {
        (title.cover
            && self
                .cinema
                .draft
                .as_ref()
                .is_some_and(|draft| draft.id == title.id))
        .then_some(self.cinema.draft_cover.as_ref().map(|cover| &cover.preview))
        .flatten()
    }

    fn stored_cover(&self, title: &Title) -> Option<(&std::path::Path, PathBuf)> {
        let LoadState::Ready(session) = &self.loader.state else {
            return None;
        };
        if !title.cover {
            return None;
        }
        let path = self.cinema.data.cover_path(title.id)?;
        Some((&session.path, path.to_path_buf()))
    }

    fn open_cinema_cover(&mut self) -> Task<Message> {
        if self.nav.dialog.is_some() {
            return Task::none();
        }
        let Some(title) = self.cinema_title() else {
            return Task::none();
        };
        let id = title.id;
        let selected = self.selected_cover(title).cloned();
        let stored = self
            .stored_cover(title)
            .map(|(root, path)| (root.to_owned(), path));
        let generation = self.begin_media_view(None);
        use super::super::photo_loader;
        let load = if let Some(handle) = selected {
            self.viewer_photo = Some(handle);
            return Task::none();
        } else if let Some((root, path)) = stored {
            photo_loader::load(
                root,
                path,
                crate::domain::model::MediaKind::Photo,
                Vec::new(),
            )
        } else {
            self.viewer_photo = Some(Self::default_poster(id));
            return Task::none();
        };
        load.map(move |result| Message::MediaLoaded(generation, result))
    }

    fn default_poster(id: Uuid) -> iced::widget::image::Handle {
        static BACKGROUNDS: std::sync::LazyLock<[iced::widget::image::Handle; 5]> =
            std::sync::LazyLock::new(|| {
                [
                    include_bytes!("../../../assets/cinema/backgrounds/orbit.png").as_slice(),
                    include_bytes!("../../../assets/cinema/backgrounds/city.png").as_slice(),
                    include_bytes!("../../../assets/cinema/backgrounds/lighthouse.png").as_slice(),
                    include_bytes!("../../../assets/cinema/backgrounds/ether.png").as_slice(),
                    include_bytes!("../../../assets/cinema/backgrounds/tide.png").as_slice(),
                ]
                .map(iced::widget::image::Handle::from_bytes)
            });
        BACKGROUNDS[(id.as_u128() % BACKGROUNDS.len() as u128) as usize].clone()
    }

    fn poster_handle(&self, title: &Title) -> Handle {
        self.selected_cover(title).cloned().unwrap_or_else(|| {
            #[cfg(test)]
            if self.demo
                && let Some(path) = self.cinema.data.cover_path(title.id)
            {
                return Handle::from_path(path.to_owned());
            }
            self.stored_cover(title).map_or_else(
                || Self::default_poster(title.id),
                |(_, path)| Handle::from_path(path),
            )
        })
    }

    fn poster(&self, title: &Title, w: f32, h: f32, radius: f32) -> Element<'static, Message> {
        crate::ui::poster::Poster {
            handle: self.poster_handle(title),
            size: Size::new(w, h),
            fit: iced::ContentFit::Cover,
            radius,
        }
        .into()
    }

    pub(super) fn refresh_cinema_suggestions(&mut self) {
        self.cinema.home_choices.take();
        self.cinema.suggestion_seed = Uuid::new_v4().as_u128();
    }

    pub(super) fn cinema_suggestions(&self) -> impl Iterator<Item = (&Title, &'static str)> {
        let c = &self.cinema;
        let choices = c.home_choices.get_or_init(|| {
            let mut watching = Vec::new();
            let mut planned = Vec::new();
            for title in c.data.active_titles() {
                if matches!(title.status, WATCHING | REWATCHING) {
                    watching.push(title.id)
                }
                if title.can_start_watching()
                    && !c
                        .blocked
                        .get_or_init(|| c.data.blocked_starts())
                        .contains(&title.id)
                {
                    planned.push(title.id);
                }
            }
            let pick = |ids: Vec<Uuid>, seed: u128| {
                (!ids.is_empty()).then(|| ids[(seed % ids.len() as u128) as usize])
            };
            [
                pick(watching, c.suggestion_seed),
                pick(planned, c.suggestion_seed.rotate_left(64)),
            ]
        });
        choices
            .iter()
            .zip([labels::DOSMOTRET, labels::NACHAT_PROSMOTR])
            .filter_map(|(id, label)| Some((c.data.titles.get(id.as_ref()?)?, label)))
    }

    pub(super) fn cinema_suggestion<'a>(
        &'a self,
        title: &'a Title,
        label: &'static str,
        width: f32,
    ) -> Element<'a, Message> {
        let detail = if matches!(title.status, WATCHING | REWATCHING) {
            self.cinema.viewing_progress(title)
        } else {
            display_date(&title.premiere)
        };
        let meta_line = text::LineHeight::Absolute(15.into());
        let slot = usize::from(!matches!(title.status, WATCHING | REWATCHING));
        let caption = self.cinema.home_captions[slot]
            .borrow_mut()
            .suggestion(&title.name, width - 16.);
        let action = msg(Action::Open(title.id));
        self.accessible_control(
            format!("home-cinema:{}", title.id),
            &format!("{label} · {}", title.name),
            true,
            action.clone(),
            button(
                column![
                    // Let the poster absorb the shorter row at minimum window height.
                    container(self.poster(title, width - 16., 128., 8.)).height(Fill),
                    text(label)
                        .size(12)
                        .line_height(meta_line)
                        .color(tokens::accent(self.light_theme)),
                    container(caption).height(54).width(Fill).clip(true),
                    container(
                        text(detail)
                            .size(12)
                            .line_height(meta_line)
                            .color(tokens::muted(self.light_theme))
                    )
                    .id(if slot == 0 {
                        "home-watching-progress"
                    } else {
                        "home-planned-date"
                    }),
                ]
                .spacing(4)
                .height(Fill)
                .width(Fill),
            )
            .padding(8)
            .width(width)
            .height(Fill)
            .style(recommendation_style)
            .on_press(action),
        )
    }

    pub(super) fn cinema_summary(&self) -> Element<'_, Message> {
        let [total, watching, planned, upcoming, watched] =
            *self.cinema.home_counts.get_or_init(|| {
                let mut counts = [0usize; 3];
                let mut upcoming = 0;
                let mut total = 0;
                for title in self.cinema.data.active_titles() {
                    total += 1;
                    upcoming += usize::from(title.upcoming);
                    if let Some(count) = counts.get_mut(if title.status == REWATCHING {
                        WATCHING
                    } else {
                        title.status
                    }) {
                        *count += 1;
                    }
                }
                [
                    total,
                    counts[WATCHING],
                    counts[PLANNED],
                    upcoming,
                    counts[WATCHED],
                ]
            });
        let mut stats = row![text(labels::KINOTEKA).size(17)]
            .spacing(6)
            .align_y(iced::Alignment::Center);
        let metrics = [
            (labels::VSEGO, total),
            (STATUSES[WATCHING], watching),
            (STATUSES[PLANNED], planned),
            ("Анонсы", upcoming),
            (STATUSES[WATCHED], watched),
        ];
        for (index, (label, count)) in metrics.into_iter().enumerate() {
            if index > 0 {
                stats = stats.push(container(Space::new()).width(1).height(24).style(|theme| {
                    container::Style {
                        background: Some(tokens::panel(theme).border.color.into()),
                        ..Default::default()
                    }
                }));
            }
            let mut value = text(count.to_string()).size(18);
            if index == 0 {
                value = value.color(tokens::accent(self.light_theme));
            }
            stats = stats
                .push(Space::new().width(Fill))
                .push(
                    row![
                        self.home_value(index + 3, false, container(value).center_x(45)),
                        text(label).size(12).color(tokens::muted(self.light_theme))
                    ]
                    .align_y(iced::Alignment::Center)
                    .spacing(7),
                )
                .push(Space::new().width(Fill));
        }
        container(stats)
            .id("home-cinema-summary")
            .padding([10, 14])
            .width(Fill)
            .style(tokens::panel)
            .into()
    }

    pub(super) fn cinema_categories(&self) -> &[String] {
        &self.cinema.data.catalog.categories
    }

    pub(super) fn cinema_category_entries(&self) -> Vec<(CatalogItem, &str, usize)> {
        let mut counts = HashMap::new();
        for title in self.cinema.data.active_titles() {
            *counts.entry(title.category.as_str()).or_insert(0) += 1;
        }
        self.cinema_categories()
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let count = counts.get(name.as_str()).copied().unwrap_or_default();
                (CatalogItem::Cinema(index), name.as_str(), count)
            })
            .collect()
    }

    pub(super) fn cinema_category_assignment_count(&self, index: usize) -> Option<usize> {
        let name = self.cinema_categories().get(index)?;
        Some(
            self.cinema
                .data
                .titles
                .values()
                .filter(|title| &title.category == name)
                .count(),
        )
    }

    pub(super) fn cinema_trash(&self) -> impl Iterator<Item = (Uuid, &str)> {
        self.cinema.data.catalog.trash.iter().filter_map(|id| {
            self.cinema
                .data
                .titles
                .get(id)
                .map(|title| (*id, title.name.as_str()))
        })
    }

    pub(super) fn cinema_trash_error(&self) -> &str {
        &self.cinema.error
    }

    pub(super) fn reset_cinema_view(&mut self) -> Task<Message> {
        self.cinema.list_offset = 0.;
        self.cinema.list_header_height = 0.;
        self.cinema.clear_tile_hover();
        iced::widget::operation::snap_to(
            iced::widget::Id::new("cinema-list"),
            iced::widget::scrollable::RelativeOffset::START,
        )
    }

    fn cinema_catalog(&self, split: bool) -> Element<'_, Message> {
        use crate::ui::effects::atlas::Piece;
        let c = &self.cinema;
        let counts = c.category_counts();
        let total: usize = counts.values().sum();
        let categories = &c.data.catalog.categories;
        let mut cats = row![].spacing(8);
        for (index, category) in std::iter::once(None)
            .chain(categories.iter().map(Some))
            .enumerate()
        {
            let (name, count) = category.map_or((labels::VSE, total), |name| {
                (
                    name.as_str(),
                    counts.get(name.as_str()).copied().unwrap_or_default(),
                )
            });
            let label = format!("{name} · {count}");
            let selected = c.category.as_ref() == category;
            let tab = if split {
                motion(
                    MotionFx::AtlasPiece(Piece::Tab { selected }),
                    container(text(label).size(14)).padding([8, 12]),
                )
            } else {
                self.action(
                    &label,
                    Focus::Tab(index),
                    msg(Action::Category(category.cloned())),
                    selected,
                )
            };
            cats = cats.push(tab);
        }
        let collection_index = c
            .data
            .catalog
            .categories
            .iter()
            .position(|n| Some(n) == c.category.as_ref())
            .map_or(0, |i| i + 1);
        let rail = if split {
            MotionFx::AtlasPiece(Piece::Tabs)
        } else {
            MotionFx::Rail(crate::ui::effects::selected(false, collection_index))
        };
        let categories = scrollable(motion(rail, cats))
            .style(crate::ui::effects::atlas::scrollbar)
            .direction(iced::widget::scrollable::Direction::Horizontal(scrollbar()))
            .width(Fill);
        let compact = self.size.width < 1100.;
        let mut heading = row![self.atlas_heading(None, labels::KINOTEKA), categories]
            .spacing(tokens::SECTION_GAP)
            .align_y(iced::Alignment::Center);
        const TOOL_SIZE: u16 = 40;
        let tool = |kind, child| motion(MotionFx::AtlasPiece(Piece::Tool(kind)), child);
        let mut tools = row![
            tool(Icon::Exchange, self.exchange_button(false)),
            tool(
                Icon::Clock,
                toolbar_icon(
                    "Статистика просмотров",
                    Icon::Clock,
                    journal::Command::Stats.into(),
                    false,
                    TOOL_SIZE,
                )
            )
        ]
        .spacing(4);
        if c.undo.is_some() {
            tools = tools.push(tool(Icon::Undo, journal::undo_button(c, TOOL_SIZE)));
        }
        if self.can_create() && c.load_error.is_empty() && !c.data.needs_link_upgrade() {
            tools = tools.push(tool(
                Icon::New,
                toolbar_icon(
                    labels::DOBAVIT_TAYTL,
                    Icon::New,
                    Action::New,
                    self.focus == Some(Focus::New),
                    TOOL_SIZE,
                ),
            ));
        }
        heading = heading.push(tools);
        let pad = if compact {
            tokens::COMPACT_PADDING
        } else {
            tokens::PAGE_PADDING
        };
        let padding = self.catalog_padding(pad);
        let available = (self.size.width - padding.x()).max(1.);
        let (columns, gap) = self.cinema_view.grid(available, tokens::GAP);
        let width = (available - (columns - 1) as f32 * gap) / columns as f32;
        let titles = c.sorted_ids();
        let search = row![
            self.filter_buttons(self.cinema_view, msg(Action::ToggleFilters), c.filters_open),
            text_input(labels::CINEMA_SEARCH_TITLE_OR_CHRONOLOGY, &c.query)
                .id("search")
                .style(tokens::input)
                .padding([9, 12])
                .size(14)
                .width(Fill)
                .on_input(|value| msg(Action::Query(value))),
            self.action(
                labels::SBROSIT_POISK_I_FIL_TRY,
                Focus::FilterReset,
                msg(Action::ResetFilters),
                false
            ),
            text(labels::format_label!(FORMAT_NAYDENO_3 [], titles.len()))
                .size(12)
                .color(tokens::muted(self.light_theme)),
            self.catalog_view_controls(self.cinema_view),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);
        let mut controls = column![].spacing(10);
        let ordered = self.cinema_view != ViewMode::List
            && (c.sort != CinemaSort::Updated || matches!(c.sort_direction, Direction::Ascending));
        if c.filters_open {
            controls = controls.push(c.filter_panel(self));
        }
        let chips_visible = c.filter.has_selection()
            || c.favorites_only
            || c.downloaded_only
            || !c.rating_query.trim().is_empty()
            || (ordered && !c.filters_open);
        if chips_visible {
            let mut chips = row![].spacing(8);
            if c.hide_unranked {
                chips = chips.push(filter_chip(
                    "Только с приоритетом",
                    Action::HideUnranked(false),
                ));
            }
            for (i, label) in STATUSES
                .into_iter()
                .enumerate()
                .filter(|(i, _)| c.filter.selected(*i))
            {
                let (label, action) = if c.filter.excluding {
                    (
                        labels::format_label!(FORMAT_KROME[label]),
                        Action::Filter(Some(i)),
                    )
                } else {
                    (label.to_string(), Action::Filter(Some(i)))
                };
                chips = chips.push(filter_chip(label, action));
            }
            if c.filter.excludes_series() {
                chips = chips.push(filter_chip("Весь сериал", Action::WholeSeries(false)));
            }
            if c.filter.cover.is_some() {
                chips = chips.push(filter_chip(
                    cover_label(c.filter.cover),
                    Action::FilterCover(None),
                ));
            }
            if c.filter.premiere != journal::Premiere::All {
                chips = chips.push(filter_chip(
                    c.filter.premiere.to_string(),
                    Action::Premiere(journal::Premiere::All),
                ));
            }
            for (i, name) in c.filter.announcements() {
                chips = chips.push(filter_chip(name, Action::Announcement(i, None)));
            }
            if let Some(y) = c.filter.year {
                chips = chips.push(filter_chip(y.to_string(), Action::Year(None)));
            }
            if c.favorites_only {
                chips = chips.push(filter_chip("Избранное", Action::FilterFavorite(false)));
            }
            if c.downloaded_only {
                chips = chips.push(filter_chip(
                    labels::SKACHANO,
                    Action::FilterDownloaded(false),
                ));
            }
            if !c.rating_query.trim().is_empty() {
                chips = chips.push(filter_chip(
                    format!(
                        "{} {} {}",
                        labels::CINEMA_RATING_FILTER,
                        c.rating_operator,
                        c.rating_query.trim()
                    ),
                    Action::RatingQuery(String::new()),
                ));
            }
            if ordered && !c.filters_open {
                let direction = if matches!(c.sort_direction, Direction::Ascending) {
                    Icon::Up
                } else {
                    Icon::Down
                };
                chips = chips.push(action_button(
                    row![text(c.sort.to_string()).size(14), direction.inline(14.)]
                        .spacing(5)
                        .align_y(iced::Alignment::Center),
                    Action::OpenSort,
                    false,
                ));
            }
            controls = controls.push(chips.wrap());
        }
        let mut page = column![].spacing(tokens::SECTION_GAP);
        if self.demo {
            page = page.push(
                text(labels::DEMONSTRATSIONNAYA_BIBLIOTEKA_IZMENENIYA_NE_ZAPISYVAYUTSYA)
                    .size(13)
                    .color(tokens::muted(self.light_theme)),
            );
        }
        if c.data.needs_link_upgrade() {
            page = page.push(
                container(
                    row![
                        text(labels::KINOTEKA_OTKRYTA_DLYA_PROSMOTRA_OBNOVITE).width(Fill),
                        btn(labels::OBNOVIT_SVYAZI, Action::ShowLinkUpgrade(true), true),
                    ]
                    .spacing(12)
                    .align_y(iced::Alignment::Center),
                )
                .padding(12)
                .width(Fill)
                .style(tokens::panel),
            );
        }

        if titles.is_empty() {
            page = page.push(text(if !c.load_error.is_empty() {
                &c.load_error
            } else if !self.can_create() {
                labels::PODKLYUCHITE_BIBLIOTEKU_V_NASTROYKAKH
            } else if c.data.titles.is_empty() {
                labels::DOBAV_TE_PERVYY_FIL_M_ILI_SEZON
            } else {
                labels::TAYTLY_PO_ETIM_FIL_TRAM_NE
            }))
        }
        let row_count = titles.len().div_ceil(columns);
        let (height, row_gap) = match self.cinema_view {
            ViewMode::Cards => (self.cinema_tile_height(), tokens::SECTION_GAP),
            ViewMode::Compact => (118., gap),
            ViewMode::List => (76., 0.),
        };
        let stride = height + row_gap;
        let grid_height = (row_count as f32 * stride - row_gap).max(0.);
        if row_count > 0 {
            let offset = c.list_offset.min(c.list_header_height + grid_height);
            let rows = crate::ui::virtual_rows::visible(
                row_count,
                c.list_header_height,
                offset,
                self.size.height,
                stride,
            );
            // Spacers preserve the full scroll range. Only nearby cards need widgets and images.
            let mut grid = column![].spacing(0);
            for row_index in rows.start..rows.end {
                let start = row_index * columns;
                let mut r = row![].spacing(gap);
                for id in &titles[start..(start + columns).min(titles.len())] {
                    let title = &c.data.titles[id];
                    r = r.push(match self.cinema_view {
                        ViewMode::Cards => self.cinema_tile(title),
                        ViewMode::Compact => self.cinema_block(title, width),
                        ViewMode::List => self.cinema_entry(
                            title,
                            width,
                            row_index == 0,
                            row_index + 1 == row_count,
                        ),
                    });
                }
                grid = grid.push(container(motion(MotionFx::Item(row_index), r)).height(
                    if row_index + 1 == row_count {
                        height
                    } else {
                        stride
                    },
                ));
            }
            page = page.push(crate::ui::effects::switch(
                false,
                collection_index,
                format!("{:?}-{}", self.cinema_view, c.grid_transition_key()),
                rows.column(grid, row_gap),
            ));
        }
        let inset = crate::ui::glass::Inset::default();
        let results = scrollable(inset.content(container(page).width(Fill).padding(padding)))
            .id("cinema-list")
            .style(crate::ui::effects::atlas::scrollbar)
            .on_scroll(move |viewport| {
                let header =
                    (viewport.content_bounds().height - padding.bottom - grid_height).max(0.);
                msg(Action::ListScrolled(viewport.absolute_offset().y, header))
            })
            .height(Fill);
        self.pinned_catalog(
            inset,
            pad,
            heading.into(),
            self.catalog_search(
                search.into(),
                controls.into(),
                c.filters_open || chips_visible,
            ),
            crate::ui::effects::watch_scroll_fit(
                results,
                self.cinema_scrolled()
                    .then_some(|| Message::CatalogFits(Page::Cinema)),
            ),
        )
    }

    pub(super) fn adjust_cinema_header(&mut self, reclaimed: f32) {
        if self.cinema.list_offset > 0. {
            self.cinema.list_header_height = (self.cinema.list_header_height - reclaimed).max(0.);
        }
    }

    pub(super) fn cinema_scrolled(&self) -> bool {
        !self.cinema.atlas.active && self.cinema.list_offset > 0.
    }

    fn quick_status(
        &self,
        t: &Title,
        content: Element<'static, Message>,
        (fg, bg): (iced::Color, iced::Color),
    ) -> Element<'static, Message> {
        let badge =
            if can_mark_watched(t) && !self.cinema.data.needs_link_upgrade() {
                let divider =
                    container(Space::new())
                        .width(1)
                        .height(14)
                        .style(move |_| container::Style {
                            background: Some(fg.scale_alpha(0.32).into()),
                            ..Default::default()
                        });
                let mark = Icon::DoubleCheck
                    .view()
                    .width(16)
                    .height(16)
                    .style(move |_, _| iced::widget::svg::Style { color: Some(fg) });
                let (action, hint) = if t.status == PLANNED {
                    (Action::StartWatching(t.id), "Начать просмотр")
                } else {
                    (Action::MarkWatched(t.id), "Отметить просмотренным")
                };
                let control = button(
                    row![divider, container(mark).center(28)].align_y(iced::Alignment::Center),
                )
                .padding(0)
                .on_press_maybe((!self.cinema.saving).then(|| msg(action)))
                .style(move |_, status| button::Style {
                    background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                        .then(|| fg.scale_alpha(0.16).into()),
                    border: iced::Border::default().rounded(iced::border::right(16)),
                    ..Default::default()
                });
                let mark = crate::ui::tooltip::hint(
                    container(control).id("cinema-mark-watched"),
                    hint,
                    tooltip::Position::Top,
                );
                // Keep the hit target still while a pointer is on the checkmark.
                let mark: Element<'static, Message> = if self.cinema_view == ViewMode::Cards
                    && self.cinema.current.is_none()
                    && !t.description.trim().is_empty()
                {
                    mouse_area(mark)
                        .on_enter(msg(Action::HoverQuickWatch(t.id, true)))
                        .on_exit(msg(Action::HoverQuickWatch(t.id, false)))
                        .into()
                } else {
                    mark.into()
                };
                row![content, mark].align_y(iced::Alignment::Center).into()
            } else {
                content
            };
        container(badge)
            .style(move |_| container::Style {
                background: Some(bg.into()),
                border: iced::Border::default().rounded(16),
                ..Default::default()
            })
            .into()
    }

    fn quick_watch_ring(&self, t: &Title) -> Option<Element<'static, Message>> {
        if !can_mark_watched(t) || self.cinema.data.needs_link_upgrade() {
            return None;
        }
        let (seen, total) = self.cinema.viewing_counts(t);
        let fraction = match total {
            Some(total) if seen > 0 && seen < total => {
                (seen as f32 / total as f32).clamp(0.01, 0.99)
            }
            Some(_) if seen > 0 => 1.,
            _ => 0.,
        };
        let ink = tokens::accent(false);
        let check = Icon::Check
            .view()
            .width(16)
            .height(16)
            .style(move |_, _| iced::widget::svg::Style { color: Some(ink) });
        let ring = motion(
            MotionFx::LiveRing(fraction, ink, iced::Color::WHITE),
            container(check).center(25),
        );
        let control = button(container(ring).center(38))
            .padding(0)
            .on_press_maybe((!self.cinema.saving).then(|| msg(Action::MarkWatched(t.id))))
            .style(|theme, status| {
                let mut style = cover_control(theme, status);
                style.border.radius = 19.into();
                if status == button::Status::Active {
                    style.background = Some(iced::Color::from_rgba(0.03, 0.05, 0.07, 0.94).into());
                }
                style
            });
        Some(
            crate::ui::tooltip::hint(
                container(control).id("cinema-watch-ring"),
                "Отметить просмотренным",
                tooltip::Position::Top,
            )
            .into(),
        )
    }

    fn cinema_tile_height(&self) -> f32 {
        crate::ui::card_layout::CARD_WIDTH * (2.5 - 0.9 * self.density.value())
    }
    fn cinema_tile<'a>(&self, t: &'a Title) -> Element<'a, Message> {
        let w = crate::ui::card_layout::CARD_WIDTH;
        let h = self.cinema_tile_height();
        let hover = self
            .cinema
            .tile_motion
            .get(&t.id)
            .map_or(0., Transition::value);
        let mut badges = row![
            self.quick_status(t, status_badge(t.status), status_colors(t.status)),
            Space::new().width(Fill)
        ]
        .align_y(iced::Alignment::Center);
        if t.downloaded {
            badges =
                badges.push(container(downloaded_badge()).padding(iced::Padding::ZERO.left(4)));
        }
        let ticket_reveal = |kind| {
            self.cinema
                .tile_tickets
                .get(&(t.id, kind))
                .map_or(0., Transition::value)
        };
        let reveal = ticket_reveal(if t.upcoming {
            TileTicket::Announcement
        } else {
            TileTicket::Priority
        });
        let mut captions = self.cinema.tile_captions.borrow_mut();
        let caption = captions.entry(t.id).or_insert_with(|| TileCaption {
            shortened: shortened_title(&t.name, w - 32.),
            links: tile_links(&self.cinema.data, t),
        });
        let chips = caption
            .links
            .iter()
            .fold(row![].spacing(5), |row, (label, hint)| {
                row.push(link_chip(label.clone(), t.id, hint.clone()))
            });
        let mut bottom =
            column![badges, title_label(&t.name, caption.shortened.clone())].spacing(5);
        drop(captions);
        bottom = bottom.extend([
            container(category_badge(if custom_category(&t.category) {
                &t.category
            } else {
                t.format_label()
            }))
            .padding([3, 0])
            .into(),
            text(format!(
                "{}   ·   {}",
                display_date(&t.premiere),
                self.cinema.viewing_progress(t)
            ))
            .size(13)
            .into(),
            container(chips).height(38).align_bottom(38).into(),
        ]);
        // Keep a stable parent for the status control throughout the reveal.
        let mut bottom = column![bottom].spacing(5. * hover);
        if hover > 0. && !t.description.trim().is_empty() {
            let preview: String = t.description.trim().chars().take(144).collect();
            bottom = bottom.push(
                container(text(preview).size(13))
                    .id("cinema-tile-preview")
                    .width(Fill)
                    .height(tokens::CARD_PREVIEW_HEIGHT * hover)
                    .clip(true),
            );
        }
        let bottom = container(bottom)
            .width(Fill)
            .padding(12)
            .style(|_| container::Style {
                text_color: Some(iced::Color::WHITE),
                ..Default::default()
            });
        let inset = tokens::CARD_COVER_INSET;
        let light = self.light_theme;
        let radius = tokens::RADIUS - inset;
        let mut face = stack![
            container(self.poster(t, w - 2. * inset, h - 2. * inset, radius)).padding(inset),
            Self::inset_tile_surface("tile-cover-shade", |theme| {
                tokens::card_cover_shade(theme, 0.45)
            }),
        ];
        face = face
            .push(
                column![
                    container(score(t, (1. - reveal * 1.65).max(0.)))
                        .padding(10)
                        .center_x(Fill)
                        .style(|_| container::Style {
                            text_color: Some(iced::Color::WHITE),
                            ..Default::default()
                        }),
                    Space::new().height(Fill),
                    bottom
                ]
                .height(h),
            )
            .push(
                container(Space::new())
                    .width(w)
                    .height(h)
                    .style(tokens::card_frame),
            );
        if hover > 0. {
            face = face.push(Self::tile_accent(hover * 0.65, 1.));
        }
        if t.favorite {
            face = face.push(
                container(favorite_ticket(0., 1., false))
                    .padding(iced::Padding::ZERO.top(20))
                    .align_right(w),
            );
        }
        let flag = |kind, top: f32, ticket: Element<'static, Message>| {
            let area = mouse_area(ticket)
                .on_enter(msg(Action::HoverTileTicket(t.id, kind, true)))
                .on_exit(msg(Action::HoverTileTicket(t.id, kind, false)));
            container(area).padding(iced::Padding::ZERO.top(top))
        };
        if t.upcoming {
            face = face.push(flag(
                TileTicket::Announcement,
                20.,
                tile_ticket(
                    "Анонс тайтла",
                    Icon::Calendar,
                    iced::Color::from_rgb8(239, 180, 101),
                    iced::Color::from_rgb8(67, 41, 11),
                    reveal,
                    &self.cinema.ticket_text_width,
                ),
            ));
        }
        if t.status == PLANNED
            && let Some(level) = self.cinema.data.priority(t.id)
        {
            face = face.push(flag(
                TileTicket::Priority,
                if t.upcoming { 54. } else { 20. },
                priorities::ticket(
                    level,
                    ticket_reveal(TileTicket::Priority),
                    &self.cinema.priority_widths[level as usize],
                ),
            ));
        }
        let tile = button(face)
            .width(w)
            .height(h)
            .padding(0)
            .clip(true)
            .on_press_maybe((!self.cinema.saving).then(|| msg(Action::Open(t.id))))
            .style(move |theme, status| {
                let mut style = tokens::note_card(theme, status);
                if light {
                    style.background = Some(tokens::surface(theme).into());
                }
                style
            });
        if self.cinema_present() || self.nav.overlay.is_some() || self.nav.dialog.is_some() {
            return tile.into();
        }
        mouse_area(tile)
            .on_enter(msg(Action::Hover(t.id, true)))
            .on_exit(msg(Action::Hover(t.id, false)))
            .into()
    }
    pub(super) fn cinema_upgrade_overlay(&self) -> Option<Element<'_, Message>> {
        let c = &self.cinema;
        if !c.upgrade_prompt || self.nav.dialog.is_some() || self.nav.overlay.is_some() {
            return None;
        }
        let count = c.data.links().chronologies.len();
        let unresolved: usize = c
            .data
            .links()
            .chronologies
            .iter()
            .map(|chronology| {
                chronology
                    .works
                    .iter()
                    .filter(|work| work.unresolved)
                    .count()
            })
            .sum();
        let mut body = column![
            row![
                self.confirm_heading(
                    Icon::Links,
                    labels::OBNOVIT_SVYAZI_KINOTEKI,
                    labels::format_label!(FORMAT_TSEPOCHEK[count]),
                    Tone::Primary
                ),
                self.confirm_cancel_icon(
                    labels::OTLOZHIT_OBNOVLENIE,
                    msg(Action::ShowLinkUpgrade(false))
                ),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Start),
            self.confirm_detail(labels::DREAMLIST_SNACHALA_SOKHRANIT_ARKHIV_ZATEM_2),
            self.confirm_warning(
                labels::POSLE_OBNOVLENIYA_DLYA_REDAKTIROVANIYA_KINOTEKI,
                Tone::Neutral
            ),
        ];
        if unresolved != 0 {
            body = body.push(self.confirm_detail(labels::format_label!(
                FORMAT_PONADOBITSYA_UTOCHNIT_GRUPPU_DLYA_TAYTLOV[unresolved]
            )));
        }
        if !c.upgrade_error.is_empty() {
            body = body.push(self.confirm_warning(&c.upgrade_error, Tone::Danger));
        }
        let panel = self.confirm_upgrade(
            body,
            [
                labels::OBNOVIT_ZDES,
                labels::SOZDAT_OBNOVLYONNUYU_KOPIYU,
                labels::OTKRYT_DRUGUYU_BIBLIOTEKU,
            ],
            if c.saving {
                labels::OBNOVLYAEM
            } else {
                labels::PRODOLZHIT
            },
        );
        Some(self.backdrop_with(panel, Message::Noop))
    }

    pub(super) fn cinema_upgrade_prompt(&self) -> bool {
        self.cinema.upgrade_prompt && self.nav.dialog.is_none() && self.nav.overlay.is_none()
    }

    fn cinema_link_works<'a>(
        &'a self,
        title: &'a Title,
        settings: &'a LinkSettings,
    ) -> iced::widget::Column<'a, Message> {
        let c = &self.cinema;
        let (chronology, _) = c.draft_links.find(title.id).unwrap();
        let editable = settings.error.is_empty();
        let independent = chronology.works.len() == 1;
        let finder = |target: LinkTarget| {
            let mut results = column![
                row![
                    text(match target {
                        LinkTarget::Chronology => labels::DOBAVIT_PROIZVEDENIE_V_KHRONOLOGIYU,
                        LinkTarget::Parts(_) => labels::DOBAVIT_SEZON_ILI_CHAST_K,
                    })
                    .size(13)
                    .width(Fill),
                    link_icon(
                        labels::ZAKRYT_POISK,
                        Icon::Close,
                        Some(Action::LinkFinder(None)),
                        26.
                    ),
                ]
                .align_y(iced::Alignment::Center),
                text_input(labels::NAYTI_PO_NAZVANIYU_V_KINOTEKE, &settings.query)
                    .size(13)
                    .on_input(|value| msg(Action::LinkQuery(value)))
                    .padding([6, 8])
                    .style(tokens::input),
            ]
            .spacing(6);
            let candidates = c.link_candidates(title.id, target, &settings.query);
            if candidates.is_empty() {
                results = results.push(text(labels::PODKHODYASHCHIKH_KARTOCHEK_NET).size(12));
            }
            for candidate in candidates.into_iter().take(40) {
                let mut label = candidate.name_in_links().to_string();
                if let Some((other, _)) = c.draft_links.find(candidate.id)
                    && other.id != chronology.id
                    && other.works.len() > 1
                {
                    label.push_str(&labels::format_label!(FORMAT_IZ [], other.name));
                }
                results = results.push(
                    button(
                        row![
                            Icon::New.inline(14.),
                            text(label)
                                .size(13)
                                .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                        ]
                        .spacing(5)
                        .align_y(iced::Alignment::Center),
                    )
                    .width(Fill)
                    .padding([5, 8])
                    .style(|theme, status| tokens::control(theme, status, false, false))
                    .on_press_maybe(editable.then(|| msg(Action::AddLink(candidate.id)))),
                );
            }
            container(results)
                .width(Fill)
                .padding(8)
                .style(tokens::card_frame)
        };
        let name = column![
            text_input(labels::VVEDITE_NAZVANIE, &settings.name)
                .on_input(|value| msg(Action::ChronologyName(value)))
                .size(14)
                .padding([7, 9])
                .style(tokens::input),
        ]
        .spacing(4)
        .width(iced::Length::FillPortion(3));
        let mut entries = column![
            row![
                text(labels::NAZVANIE_KHRONOLOGII).size(12).width(Fill),
                independent.then(
                    || container(text(labels::NEZAVISIMAYA_KHRONOLOGIYA).size(11))
                        .padding([3, 7])
                        .style(tokens::chip_surface)
                )
            ]
            .align_y(iced::Alignment::Center)
        ]
        .spacing(6);
        entries = entries.push(
            row![
                name,
                Space::new().width(Fill),
                action_button(
                    row![
                        Icon::New.inline(15.),
                        text(labels::DOBAVIT_PROIZVEDENIE).size(14)
                    ]
                    .align_y(iced::Alignment::Center)
                    .spacing(5),
                    Action::LinkFinder(Some(LinkTarget::Chronology)),
                    settings.target == Some(LinkTarget::Chronology)
                ),
            ]
            .spacing(10)
            .align_y(iced::Alignment::End),
        );
        if !settings.error.is_empty() {
            entries = entries.push(
                text(&settings.error)
                    .size(13)
                    .color(iced::Color::from_rgb8(245, 150, 140)),
            );
        }
        if settings.target == Some(LinkTarget::Chronology) {
            entries = entries.push(finder(LinkTarget::Chronology));
        }
        for (position, work) in chronology.ordered_works().enumerate() {
            let parts: Vec<_> = chronology.ordered_parts(work).collect();
            let expands = parts.len() > 1;
            let expanded = settings.expanded.contains(&work.id);
            let first = c.title_for_links(parts[0]).unwrap();
            let selected = parts.contains(&title.id);
            let name = work.display_name(if selected { title } else { first });
            let target = LinkTarget::Parts(work.id);
            let numbers = if expands {
                seasons::draft_labels(c, &parts)
            } else {
                Vec::new()
            };
            let subtitle = if expands && !first.film {
                let count = seasons::season_count(&numbers);
                format!("{count} {}", number_label(count))
            } else {
                work_subtitle(first.film, parts.len(), false, work.unresolved)
            };
            let heading = link_heading(
                position,
                selected,
                name,
                subtitle,
                self.light_theme,
                expands.then_some((
                    expanded,
                    Action::ExpandWork(work.id),
                    if expanded {
                        labels::SVERNUT_GRUPPU
                    } else {
                        labels::RASKRYT_GRUPPU
                    },
                )),
                None,
            );
            let mut block = column![
                row![
                    heading,
                    link_icon(
                        if first.film {
                            labels::DOBAVIT_CHAST
                        } else {
                            labels::DOBAVIT_SEZON
                        },
                        Icon::New,
                        Some(Action::LinkFinder(Some(target))),
                        30.
                    ),
                    link_icon(
                        if independent {
                            labels::UZHE_OTDEL_NAYA_KHRONOLOGIYA
                        } else {
                            labels::OTVYAZAT_PROIZVEDENIE
                        },
                        Icon::Discard,
                        (editable && !independent).then_some(Action::UnlinkWork(work.id)),
                        30.
                    ),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center)
            ]
            .spacing(8);
            if settings.target == Some(target) {
                block = block.push(finder(target));
            }
            if expands && expanded {
                let mut seasons = column![].spacing(2);
                for (i, id) in parts.iter().enumerate() {
                    let member = c.title_for_links(*id).unwrap();
                    let selected = *id == title.id;
                    let mut label = member.name_in_links().to_owned();
                    if selected {
                        label.push_str(labels::TEKUSHCHIY);
                    }
                    if c.data.catalog.trash.contains(id) {
                        label.push_str(labels::V_KORZINE);
                    }
                    seasons = seasons.push(iced::widget::rule::horizontal(1)).push(
                        row![
                            container(text(numbers[i].chip()).size(12))
                                .center_x(numbers[i].width())
                                .center_y(24)
                                .style(move |theme| if selected {
                                    tokens::cinema_category_chip(theme)
                                } else {
                                    container::Style::default()
                                }),
                            text(label)
                                .size(13)
                                .width(Fill)
                                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                            link_icon(
                                if member.film {
                                    labels::OTVYAZAT_CHAST
                                } else {
                                    labels::OTVYAZAT_SEZON
                                },
                                Icon::Discard,
                                editable.then_some(Action::UnlinkPart(*id)),
                                26.
                            ),
                        ]
                        .spacing(6)
                        .align_y(iced::Alignment::Center),
                    );
                }
                block = block.push(container(seasons).padding(iced::Padding {
                    left: 30.,
                    ..iced::Padding::ZERO
                }));
            }
            entries = entries.push(
                container(block)
                    .padding(8)
                    .width(Fill)
                    .style(tokens::card_frame),
            );
        }
        entries
    }

    fn cinema_link_order<'a>(
        &'a self,
        title: &'a Title,
        settings: &'a LinkSettings,
    ) -> iced::widget::Column<'a, Message> {
        let c = &self.cinema;
        let (chronology, _) = c.draft_links.find(title.id).unwrap();
        let editable = settings.error.is_empty();
        let muted = tokens::muted(self.light_theme);
        let rows = episodes::by_source(c, &chronology.order);
        let count = chronology.order.len();
        let noun = match (count % 10, count % 100) {
            (_, 11..=14) => labels::WATCH_ORDER_CARDS_MANY,
            (1, _) => labels::WATCH_ORDER_CARD,
            (2..=4, _) => labels::WATCH_ORDER_CARDS_FEW,
            _ => labels::WATCH_ORDER_CARDS_MANY,
        };
        let mut entries = column![
            row![
                chronology_icon(self.light_theme),
                text(&chronology.name)
                    .size(14)
                    .width(Fill)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                text(format!("{count} {noun}")).size(12).color(muted),
                episodes::labeled(
                    "Связать серии",
                    Icon::Links,
                    Action::Episodes(episodes::Edit::Open),
                    true
                ),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center)
        ]
        .spacing(8);
        if !editable {
            entries = entries.push(
                text(&settings.error)
                    .size(13)
                    .color(iced::Color::from_rgb8(245, 150, 140)),
            );
        }
        let mut cards = column![].spacing(8).width(Fill);
        for (index, &id) in chronology.order.iter().enumerate() {
            let member = c.title_for_links(id).unwrap();
            let (_, work) = c.draft_links.find(id).unwrap();
            let selected = id == title.id;
            let subtitle = if c.data.catalog.trash.contains(&id) {
                labels::TRASHED_TITLE
            } else if selected {
                labels::TEKUSHCHAYA_KARTOCHKA
            } else if work.titles.len() > 1 {
                work.display_name(member)
            } else if member.film {
                labels::FIL_M
            } else {
                labels::SERIAL
            };
            let expanded = c.expanded_episodes.contains(&id);
            let badge = rows.get(&id).map(|links| {
                let count = links.count;
                let noun = match (count % 10, count % 100) {
                    (_, 11..=14) => "серий",
                    (1, _) => "серия",
                    (2..=4, _) => "серии",
                    _ => "серий",
                };
                format!("{count} {noun}")
            });
            let heading = link_heading(
                index,
                selected,
                member.name_in_links(),
                subtitle,
                self.light_theme,
                badge.is_some().then_some((
                    expanded,
                    Action::ToggleLinked(id),
                    if expanded {
                        "Скрыть связанные серии"
                    } else {
                        "Показать связанные серии"
                    },
                )),
                badge,
            );
            let header = row![
                heading,
                link_icon(
                    labels::VYSHE,
                    Icon::Up,
                    (editable && neighbor(index, count, true).is_some())
                        .then_some(Action::MoveInOrder(id, true)),
                    30.
                ),
                link_icon(
                    labels::NIZHE,
                    Icon::Down,
                    (editable && neighbor(index, count, false).is_some())
                        .then_some(Action::MoveInOrder(id, false)),
                    30.
                ),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center);
            let block = column![header]
                .extend(
                    rows.get(&id)
                        .filter(|_| expanded)
                        .and_then(|entries| episodes::linked(c, entries, self.light_theme)),
                )
                .spacing(8);
            cards = cards.push(
                container(block)
                    .width(Fill)
                    .padding(8)
                    .style(tokens::card_frame),
            );
        }
        entries.push(cards)
    }

    fn crossover_icon(
        &self,
        label: &'static str,
        icon: Icon,
        action: Action,
        size: f32,
        tone: Tone,
    ) -> Element<'static, Message> {
        let color = confirm::accent(self.light_theme, tone);
        let face = |color: Option<iced::Color>| {
            container(icon.view().width(15).height(15).style(move |theme, _| {
                iced::widget::svg::Style {
                    color: Some(color.unwrap_or(theme.palette().text)),
                }
            }))
            .center(size)
        };
        link_hint(
            button(iced::widget::hover(face(None), face(Some(color))))
                .padding(0)
                .on_press(msg(action))
                .style(move |theme, status| {
                    let mut style = tokens::neutral_control(theme, status, false);
                    style.border.color = tokens::panel(theme).border.color;
                    if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                        confirm::tint_action(theme, &mut style, status, color, false);
                    }
                    style
                }),
            label.into(),
        )
    }

    fn crossover_entries<'a>(
        &'a self,
        title: &'a Title,
        settings: &'a LinkSettings,
    ) -> iced::widget::Column<'a, Message> {
        let c = &self.cinema;
        let muted = tokens::muted(self.light_theme);
        let links = &c.draft_links;
        let owner = links.find(title.id).unwrap().0;
        let projects: Vec<_> = links
            .related(owner.id)
            .filter_map(|p| Some((p.id, visible_project(&c.data, p)?)))
            .collect();
        let mut rows = column![
            row![
                chronology_icon(self.light_theme),
                text(if owner.name.is_empty() {
                    title.name_in_links()
                } else {
                    &owner.name
                })
                .size(14)
                .width(Fill),
                text(format!("Связей: {}", projects.len()))
                    .size(12)
                    .color(muted)
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            row![
                text_input("Поиск среди связанных хронологий", &settings.active_filter)
                    .on_input(|v| msg(Action::CrossoverSearch(v)))
                    .padding([7, 9])
                    .size(14)
                    .style(tokens::input),
                self.crossover_icon(
                    "Добавить хронологию",
                    Icon::New,
                    Action::CrossoverPicker(true),
                    32.,
                    Tone::Primary
                )
            ]
            .spacing(8)
        ]
        .spacing(8);
        if projects.is_empty() {
            let color = confirm::accent(self.light_theme, Tone::Primary);
            return rows.push(
                button(
                    row![
                        Icon::New.inline(15.),
                        text("Добавить хронологию в кроссовер").size(14)
                    ]
                    .spacing(5)
                    .align_y(iced::Alignment::Center),
                )
                .on_press(msg(Action::CrossoverPicker(true)))
                .style(move |theme, status| {
                    let mut style = button::text(theme, status);
                    if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                        style = tokens::control(theme, status, true, false);
                        confirm::tint_action(theme, &mut style, status, color, false);
                    }
                    style
                }),
            );
        }
        let key = crate::domain::model::name_key(&settings.active_filter);
        let mut matches = 0;
        for (id, (name, _, count)) in projects {
            if !crate::domain::model::name_key(name).contains(&key) {
                continue;
            }
            matches += 1;
            rows = rows.push(
                container(
                    row![
                        container(Icon::Group.view().width(15).height(15)).center(24),
                        column![
                            text(name).size(14),
                            text(format!("Карточек в хронологии: {count}"))
                                .size(12)
                                .color(muted)
                        ]
                        .spacing(2)
                        .width(Fill),
                        self.crossover_icon(
                            "Убрать связь",
                            Icon::Close,
                            Action::RemoveCrossover(id),
                            30.,
                            Tone::Danger
                        )
                    ]
                    .spacing(6)
                    .align_y(iced::Alignment::Center),
                )
                .width(Fill)
                .padding(8)
                .style(tokens::card_frame),
            );
        }
        if matches == 0 {
            rows = rows.push(
                text("Среди связанных хронологий совпадений нет")
                    .size(13)
                    .color(muted),
            );
        }
        rows
    }

    fn crossover_picker<'a>(&'a self, picker: &'a CrossoverPicker) -> Element<'a, Message> {
        let muted = tokens::muted(self.light_theme);
        let mut results = column![].spacing(4);
        if picker.query.trim().is_empty() {
            results = results.push(
                text("Введите название хронологии или тайтла")
                    .size(13)
                    .color(muted),
            );
        } else {
            if picker.matches.is_empty() {
                results = results.push(text("Подходящих хронологий нет").size(13).color(muted));
            }
            for (index, (name, id)) in picker.matches.iter().enumerate() {
                if index == 30 {
                    results = results.push(
                        text("Уточните запрос, чтобы увидеть другие результаты")
                            .size(12)
                            .color(muted),
                    );
                    break;
                }
                results = results.push(
                    button(
                        row![
                            Icon::Links.inline(15.),
                            text(name).size(14).width(Fill),
                            Icon::New.inline(15.)
                        ]
                        .spacing(8)
                        .align_y(iced::Alignment::Center),
                    )
                    .width(Fill)
                    .padding(8)
                    .style(|t, s| tokens::control(t, s, false, false))
                    .on_press(msg(Action::AddCrossover(*id))),
                );
            }
        }
        let panel = column![
            row![
                text("Добавить хронологию").size(17).width(Fill),
                icon(labels::ZAKRYT, Icon::Close, Action::CrossoverPicker(false))
            ]
            .align_y(iced::Alignment::Center),
            iced::widget::rule::horizontal(1),
            text_input("Поиск по кинотеке", &picker.query)
                .id("crossover-query")
                .on_input(|v| msg(Action::CrossoverQuery(v)))
                .size(14)
                .padding([7, 9])
                .style(tokens::input),
            container(scrollable(results).height(iced::Length::Shrink)).max_height(240),
            iced::widget::rule::horizontal(1),
            row![
                Space::new().width(Fill),
                btn(labels::OTMENA, Action::CrossoverPicker(false), false)
            ]
        ]
        .spacing(10);
        self.backdrop_with(
            container(panel)
                .width(430)
                .padding(18)
                .style(tokens::panel)
                .into(),
            msg(Action::CrossoverPicker(false)),
        )
    }

    fn cinema_link_editor<'a>(
        &'a self,
        title: &'a Title,
        settings: &'a LinkSettings,
    ) -> Element<'a, Message> {
        let entries = if settings.crossovers {
            self.crossover_entries(title, settings)
        } else if settings.show_order {
            self.cinema_link_order(title, settings)
        } else {
            self.cinema_link_works(title, settings)
        };
        let close = msg(Action::FinishLinks(false));
        let heading = stack![
            row![
                text(labels::SVYAZI).size(17),
                episodes::help(self.light_theme),
                Space::new().width(Fill),
                icon(labels::ZAKRYT, Icon::Close, Action::FinishLinks(false)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            container(
                row![
                    btn(
                        labels::PROIZVEDENIYA,
                        Action::ShowLinkOrder(false),
                        !settings.show_order && !settings.crossovers
                    ),
                    btn(
                        labels::PORYADOK_POKAZA,
                        Action::ShowLinkOrder(true),
                        settings.show_order
                    ),
                    btn("Кроссоверы", Action::CrossoverTab, settings.crossovers),
                ]
                .spacing(4)
            )
            .center_x(Fill)
            .center_y(32),
        ];
        let done = button(
            text(if settings.show_order {
                labels::PRIMENIT
            } else {
                labels::GOTOVO
            })
            .size(14),
        )
        .padding([6, 10])
        .on_press_maybe(
            (settings.error.is_empty() && !(settings.show_order && settings.form.is_some()))
                .then(|| msg(Action::FinishLinks(true))),
        )
        .style(|theme, status| tokens::control(theme, status, true, false));
        self.backdrop_with(
            container(
                column![
                    heading,
                    iced::widget::rule::horizontal(1),
                    container(
                        scrollable(entries)
                            .height(iced::Length::Shrink)
                            .width(Fill)
                            .spacing(7)
                    )
                    .max_height((self.size.height - 222.).max(160.)),
                    iced::widget::rule::horizontal(1),
                    row![
                        (!settings.show_order && !settings.crossovers)
                            .then(|| episodes::order_hint(self.light_theme)),
                        Space::new().width(Fill),
                        btn(labels::OTMENA, Action::FinishLinks(false), false),
                        done
                    ]
                    .align_y(iced::Alignment::Center)
                    .spacing(8),
                ]
                .spacing(12),
            )
            .width(700)
            .padding(20)
            .style(tokens::panel)
            .into(),
            close,
        )
    }

    pub(super) fn cinema_overlay(&self) -> Element<'_, Message> {
        if self.cinema.current.is_none()
            && let Some(p) = &self.cinema.panel
        {
            return self.journal_panel(p);
        }
        let mut layers = stack![self.title_overlay()];
        if let Some(p) = &self.cinema.panel {
            layers = layers.push(self.journal_panel(p));
        }
        layers.into()
    }

    fn title_overlay(&self) -> Element<'_, Message> {
        let c = &self.cinema;
        let t = c
            .draft
            .as_ref()
            .or_else(|| c.current.and_then(|id| c.data.titles.get(&id)))
            .unwrap();
        let close = msg(Action::Close);
        if let Some(id) = c.trash_confirmation {
            let mut body = column![
                self.confirm_heading(
                    Icon::Discard,
                    labels::PEREMESTIT_V_KORZINU,
                    &t.name,
                    Tone::Danger
                ),
                self.confirm_detail(labels::TAYTL_MOZHNO_BUDET_VOSSTANOVIT_IZ),
            ];
            if c.dirty {
                body = body.push(self.confirm_warning(
                    labels::NESOKHRANYONNYE_IZMENENIYA_BUDUT_POTERYANY,
                    Tone::Danger,
                ));
            }
            let actions = row![
                self.confirm_action(
                    labels::OTMENA,
                    Focus::Cancel,
                    msg(Action::CancelTrash),
                    Tone::Neutral
                ),
                self.confirm_action(
                    labels::V_KORZINU,
                    Focus::TrashConfirm,
                    msg(Action::Trash(id, true)),
                    Tone::Danger
                ),
            ];
            return self.backdrop_with(
                self.confirm_panel(body, actions, 448.),
                msg(Action::CancelTrash),
            );
        }
        if c.pending_exit.is_some() {
            let panel = self.confirm_leave(
                t.name.clone(),
                &c.error,
                [msg(Action::Stay), msg(Action::Discard), msg(Action::Save)],
            );
            return self.backdrop_with(panel, msg(Action::Stay));
        }
        if let Some(settings) = &c.link_settings {
            let editor = self.cinema_link_editor(t, settings);
            if let Some(form) = &settings.form {
                let close = Action::Episodes(episodes::Edit::Close);
                let panel = container(
                    column![
                        row![
                            Icon::Links.view().width(18).height(18),
                            text("Связать серии").size(17).width(Fill),
                            icon(labels::ZAKRYT, Icon::Close, close.clone())
                        ]
                        .align_y(iced::Alignment::Center)
                        .spacing(8),
                        iced::widget::rule::horizontal(1),
                        form.view(c)
                    ]
                    .spacing(14),
                )
                .width(650)
                .padding(20)
                .style(tokens::panel);
                return stack![editor, self.backdrop_with(panel.into(), msg(close))].into();
            }
            if let Some(query) = &settings.picker {
                return stack![editor, self.crossover_picker(query)].into();
            }
            return editor;
        }
        let editing = c.draft.is_some();
        let p = c
            .mode_progress
            .filter(|_| self.motion_enabled())
            .unwrap_or(u8::from(editing) as f32);
        let moving = p > 0. && p < 1.;
        let notice = if p < 0.5 {
            c.data.announcement(t)
        } else {
            None
        };
        let header_save = cfg!(test) && {
            #[cfg(test)]
            {
                c.header_save_preview
            }
            #[cfg(not(test))]
            {
                false
            }
        };
        let series_reveal = if editing {
            c.format_motion.value()
        } else {
            u8::from(!t.film) as f32
        };
        let reveal = c.rail_motion.value();
        let has_rail = c.data.links().find(t.id).is_some();
        let total = t.strip_total(t.seen, t.episodes);
        let existing = c.data.titles.contains_key(&t.id);
        // The artwork and the panel share one footprint in both modes.
        let height = (self.size.height - 96.).min(if existing {
            526. + 60. * series_reveal
        } else {
            490. + 96. * series_reveal
        });
        let cover_top = 78.;
        let cover_actions_top = 12. - 4. * series_reveal;
        let footer_top_gap = 4.;
        let cover_height = (if existing {
            396.
        } else {
            330. + 66. * series_reveal
        })
        .min(height - 84.);
        let read_only = c.data.needs_link_upgrade();
        let scrollbar_gap = 8.;
        let scrollbar_gutter = if has_rail { scrollbar_gap + 6. } else { 0. };
        let header = self.title_head(t, p, header_save);
        let anchors = title_text::Anchors::default();
        let wave = bridge::Wave::new(
            p,
            t,
            !t.film && total.is_some() && !c.extra_settings && !c.detail_ratings,
        );
        let build_body = |editing: bool| -> Element<'_, Message> {
            let navigation = if editing || reveal == 0. {
                None
            } else {
                seasons::navigation(self, t.id)
            };
            let rating_label = text(labels::OSNOVNAYA_OTSENKA).size(12);

            const CARD_HEADER_GAP: f32 = 10.;
            const CARD_CONTROLS_HEIGHT: f32 = 29.;
            const EDIT_PROGRESS_GAP: f32 = 14.;
            let mut progress_footer = None;
            let mut fields = column![].spacing(if editing { 8. } else { CARD_HEADER_GAP });
            let mut editor_header = None;
            let editor_tab = if c.extra_settings {
                2
            } else {
                usize::from(c.detail_ratings)
            };
            if editing {
                let header = column![].spacing(8).push(
                    row![
                        shift(
                            column![
                                rating_label,
                                container(stars(t, 0)).center_y(CARD_CONTROLS_HEIGHT)
                            ]
                            .spacing(CARD_HEADER_GAP),
                            0.,
                            0.,
                            if moving { 0. } else { 1. }
                        ),
                        Space::new().width(Fill),
                        shift(
                            btn("Анонс тайтла", Action::Upcoming(!t.upcoming), t.upcoming),
                            0.,
                            26. * (1. - part(p, 0.37, 0.83)),
                            part(p, 0.37, 0.83)
                        )
                    ]
                    .spacing(12)
                    .align_y(iced::Alignment::End),
                );
                editor_header = Some(
                    header.push(cascade(
                        column![
                            container(motion(
                                MotionFx::Rail(editor_tab),
                                row![
                                    tab_button(
                                        "Карточка",
                                        Action::DetailRatings(false),
                                        editor_tab == 0
                                    ),
                                    tab_button(
                                        "Детальные оценки",
                                        Action::DetailRatings(true),
                                        editor_tab == 1
                                    ),
                                    tab_button(
                                        "Дополнительно",
                                        Action::ExtraSettings,
                                        editor_tab == 2
                                    ),
                                ]
                                .spacing(4),
                            ))
                            .center_x(Fill),
                            iced::widget::rule::horizontal(1)
                        ]
                        .spacing(8),
                        p,
                        true,
                        0.115,
                    )),
                );
            } else {
                let mut rating =
                    row![stars(t, 0), Space::new().width(Fill)].align_y(iced::Alignment::Center);
                if !read_only {
                    rating = rating.push(shift(
                        container(episodes::labeled(
                            labels::SKACHANO,
                            Icon::Archive,
                            Action::Downloaded(!t.downloaded),
                            t.downloaded,
                        ))
                        .id("download-toggle"),
                        0.,
                        -26. * part(p, 0.08, 0.45),
                        1. - part(p, 0.08, 0.45),
                    ));
                } else if t.downloaded {
                    rating = rating.push(downloaded_badge());
                }
                fields = fields
                    .push(rating_label)
                    .push(container(rating).center_y(CARD_CONTROLS_HEIGHT));
            }
            let fill_extras = editing && c.extra_settings && height >= 470. && c.error.is_empty();
            if editing && c.extra_settings {
                fields = fields.push(extras::view(c, t, self.light_theme, fill_extras));
            } else if editing && c.detail_ratings {
                for (index, criterion) in CRITERIA.iter().enumerate() {
                    fields = fields.push(
                        row![text(*criterion).size(13).width(Fill), stars(t, index + 1)]
                            .align_y(iced::Alignment::Center),
                    );
                }
            } else if editing {
                let field = |label: &'static str, v: &str, f: Field| {
                    column![
                        text(label).size(12),
                        text_input(label, v)
                            .style(tokens::input)
                            .padding(7)
                            .on_input(move |v| msg(Action::Field(f, v)))
                    ]
                    .spacing(3)
                };
                let date_field = |field: ReleaseDate| {
                    column![
                        text(field.label()).size(12),
                        stack![
                            text_input(labels::DD_MM_GGGG_ILI_GOD, &c.dates[field.index()])
                                .style(tokens::input)
                                .size(13)
                                .padding(iced::Padding::new(8.).right(34.))
                                .on_input(move |value| msg(Action::Field(
                                    Field::Date(field),
                                    value
                                ))),
                            container(crate::ui::tooltip::hint(
                                button(Icon::Calendar.view().width(15).height(15))
                                    .padding(6)
                                    .style(button::text)
                                    .on_press(msg(Action::Calendar(field))),
                                labels::VYBRAT_DATU,
                                tooltip::Position::Bottom
                            ))
                            .align_right(Fill)
                            .center_y(33)
                            .padding([0, 3]),
                        ],
                    ]
                    .spacing(3)
                    .width(Fill)
                };
                let custom: Vec<_> = c
                    .data
                    .catalog
                    .categories
                    .iter()
                    .filter(|name| custom_category(name))
                    .map(String::as_str)
                    .collect();
                // Use spare height for the description, keeping dates and progress together.
                let description_height = if t.film {
                    52.
                } else {
                    let category_height = if custom.is_empty() { 0. } else { 40. };
                    (height - 469. - category_height - EDIT_PROGRESS_GAP).max(52.)
                };
                fields = fields
                    .push(anchors.wrap(
                        p,
                        true,
                        false,
                        field(labels::NAZVANIE, &t.name, Field::Name),
                    ))
                    .push(
                        anchors.wrap(
                            p,
                            true,
                            true,
                            column![
                                text(labels::OPISANIE).size(12),
                                text_editor(&c.description_editor)
                                    .id("cinema-description-editor")
                                    .height(description_height)
                                    .padding(7)
                                    .style(tokens::note_input)
                                    .on_action(|a| msg(Action::EditDescription(a)))
                            ]
                            .spacing(3),
                        ),
                    );
                if !custom.is_empty() {
                    let mut chooser = row![
                        text(labels::KATEGORIYA).size(12),
                        motion(
                            MotionFx::Menu,
                            pick_list(
                                custom,
                                custom_category(&t.category).then_some(t.category.as_str()),
                                |name| { msg(Action::Field(Field::Category, name.into())) }
                            )
                            .placeholder(if t.category.is_empty() {
                                labels::BEZ_KATEGORII
                            } else {
                                &t.category
                            })
                            .style(tokens::dropdown)
                            .menu_style(tokens::dropdown_menu)
                            .text_size(13)
                            .padding([6, 10])
                        )
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center);
                    if custom_category(&t.category) {
                        chooser = chooser.push(icon(
                            labels::VERNUT_KATEGORIYU_PO_FORMATU,
                            Icon::Close,
                            Action::Field(Field::Category, String::new()),
                        ));
                    }
                    fields = fields.push(cascade(chooser, p, true, 0.115));
                }
                let dates = if t.film {
                    let watched = row![
                        btn(
                            labels::PROSMOTRENO,
                            Action::FilmWatched(!c.film_watched),
                            c.film_watched
                        ),
                        text(if c.film_watched { "1/1" } else { "0/1" })
                            .size(13)
                            .color(tokens::muted(self.light_theme))
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center);
                    column![
                        row![
                            date_field(ReleaseDate::Premiere),
                            container(watched).center_y(35),
                        ]
                        .spacing(16)
                        .align_y(iced::Alignment::End),
                    ]
                } else {
                    column![
                        row![
                            date_field(ReleaseDate::Premiere),
                            date_field(ReleaseDate::End)
                        ]
                        .spacing(8),
                    ]
                };
                if !t.film || series_reveal > 0. {
                    let counter = |value: &str, placeholder: &'static str, key: Field| {
                        text_input(placeholder, value)
                            .size(13)
                            .width(
                                (measured_width(
                                    if value.is_empty() { placeholder } else { value },
                                    13.,
                                )
                                .ceil()
                                    + 20.)
                                    .clamp(34., 120.),
                            )
                            .align_x(iced::alignment::Horizontal::Center)
                            .padding([4, 7])
                            .style(framed_input)
                            .on_input(move |v| msg(Action::Field(key, v)))
                    };
                    let mut series_fields = column![
                        wave.caption(
                            row![
                                text(labels::PROSMOTRENO_SERIY).size(12).width(Fill),
                                counter(&c.seen, "0", Field::Seen),
                                text("из").size(12),
                                counter(&c.total, "?", Field::Episodes)
                            ]
                            .spacing(6)
                            .align_y(iced::Alignment::Center)
                        )
                    ]
                    .spacing(1);
                    let seen = c.seen.trim().parse::<u32>().unwrap_or(0);
                    let extent = if c.total.trim().is_empty() {
                        t.strip_total(seen, None)
                    } else {
                        c.total.trim().parse::<u32>().ok().filter(|&n| n > 0)
                    };
                    if let Some(total) = extent {
                        series_fields =
                            series_fields.push(wave.strip(c, t, total, seen, self.light_theme));
                    }
                    // Keep the fields at their natural size while their viewport opens.
                    let reveal_height = if c.format_motion.active() {
                        72. * series_reveal
                    } else {
                        f32::INFINITY
                    };
                    let hidden = iced::widget::scrollable::Scrollbar::hidden();
                    progress_footer = Some(
                        column![
                            cascade(dates, p, true, 0.165),
                            container(
                                scrollable(series_fields)
                                    .direction(iced::widget::scrollable::Direction::Vertical(
                                        hidden
                                    ))
                                    .height(iced::Length::Shrink),
                            )
                            .max_height(reveal_height)
                        ]
                        .spacing(EDIT_PROGRESS_GAP),
                    );
                } else {
                    fields = fields.push(cascade(dates, p, true, 0.165));
                }
            } else {
                let mut badges = row![category_badge(t.format_label())];
                if custom_category(&t.category) {
                    badges = badges.push(category_badge(&t.category));
                }
                fields = fields.push(anchors.wrap(
                    p,
                    false,
                    false,
                    selectable_text(&c.viewed_title, ViewText::Title),
                ));
                badges = badges.push(if read_only {
                    status_badge(t.status)
                } else {
                    self.quick_status(
                        t,
                        container(status_picker(t.status, t.replay_ready()))
                            .id("view-status")
                            .into(),
                        status_colors(t.status),
                    )
                });
                // The title moves through the status row on the way to its
                // input. Fade the row in place before their bounds overlap.
                fields = fields.push(shift(
                    badges.spacing(10).align_y(iced::Alignment::Center).wrap(),
                    0.,
                    0.,
                    1. - part(p, 0.015, 0.225),
                ));
            }
            if !editing {
                let dates = if t.film || t.end.is_empty() {
                    display_date(&t.premiere)
                } else {
                    format!("{} — {}", display_date(&t.premiere), display_date(&t.end))
                };
                let count = format!(
                    "{} {}",
                    c.viewing_progress(t),
                    if t.film {
                        labels::FIL_M_2
                    } else {
                        labels::SERIY
                    }
                );
                let muted = tokens::muted(self.light_theme);
                if !t.description.is_empty() {
                    fields = fields.push(Space::new().height(4)).push(anchors.wrap(
                        p,
                        false,
                        true,
                        selectable_text(&c.description_editor, ViewText::Description),
                    ));
                }
                let date_label = if t.film {
                    labels::PREM_ERA
                } else {
                    labels::VYKHOD_SEZONA
                };
                let dates = column![text(date_label).size(13).color(muted), text(dates).size(15)]
                    .spacing(4);
                let mut facts = row![dates].spacing(30);
                let facts_alpha = 1. - part(p, 0.10, 0.335);
                if t.film || (total.is_none() && !t.upcoming) {
                    facts = facts.push(
                        column![
                            text(labels::PROSMOTRENO).size(13).color(muted),
                            text(count).size(15)
                        ]
                        .spacing(4),
                    );
                }
                if !t.film {
                    let release = c.data.release_label(t, chrono::Local::now().date_naive());
                    let state = column![
                        text(labels::VYPUSK_SERIALA).size(13).color(muted),
                        release_badge(release, self.light_theme)
                    ]
                    .spacing(4);
                    if total.is_none() && !t.upcoming {
                        fields = fields.push(shift(facts, 0., 0., facts_alpha)).push(shift(
                            state,
                            0.,
                            0.,
                            facts_alpha,
                        ));
                    } else {
                        fields = fields.push(shift(facts.push(state), 0., 0., facts_alpha));
                    }
                } else {
                    fields = fields.push(shift(facts, 0., 0., facts_alpha));
                }
            }
            if !c.error.is_empty() {
                fields = fields.push(self.validation_slot(&c.error))
            }
            // Bound the aliases viewport to the actual space left above the footer.
            // Only compact layouts need an additional outer scroll area.
            let fields_scroll: Element<'_, Message> = if fill_extras {
                fields.height(Fill).into()
            } else {
                scrollable(fields)
                    .id("cinema-card-fields")
                    .width(Fill)
                    .height(Fill)
                    .spacing(if editing { 10 } else { 8 })
                    .into()
            };
            // Keep rating, announcement and tabs outside both the slide and the scroll area.
            let content = column![
                if editing && editor_tab != 0 {
                    cascade(fields_scroll, p, true, 0.12)
                } else {
                    fields_scroll
                },
                progress_footer
            ]
            .spacing(6);
            let mut article = if let Some(header) = editor_header {
                let tab = if c.extra_settings {
                    "extras"
                } else if c.detail_ratings {
                    "ratings"
                } else {
                    "card"
                };
                let panel = motion(MotionFx::PanelSwitch(editor_tab, tab.into()), content);
                column![column![header, panel].spacing(8)].spacing(6)
            } else {
                content
            };
            if editing {
                let mut footer = row![].spacing(8).align_y(iced::Alignment::Center);
                if !header_save {
                    footer = footer
                        .push(Space::new().width(Fill))
                        .push(btn(labels::OTMENA, Action::Close, false))
                        .push(btn(labels::SOKHRANIT, Action::Save, true));
                }
                article = article
                    .push(
                        container(cascade(iced::widget::rule::horizontal(1), p, true, 0.28))
                            .padding(iced::Padding {
                                top: footer_top_gap,
                                ..iced::Padding::ZERO
                            }),
                    )
                    .push(cascade(footer, p, true, 0.28));
            } else {
                if let Some(bar) = navigation {
                    // Include the column gap in the animated height.
                    let height = seasons::NAV_HEIGHT * reveal - 6.;
                    if height > 0. {
                        article = article.push(
                            scrollable(cascade(bar, p, false, 0.08))
                                .direction(iced::widget::scrollable::Direction::Vertical(
                                    iced::widget::scrollable::Scrollbar::hidden(),
                                ))
                                .width(Fill)
                                .height(height),
                        );
                    }
                }
                article = article.push(wave.divider()).push(rating_panel(t, &wave));
            }
            let mut body =
                row![article.width(Fill)].spacing(if editing { 10. } else { 10. * (1. - reveal) });
            let muted = tokens::muted(self.light_theme);
            // The off-screen rail can contain a long chronology. Reserve its
            // exact width for the article without laying out hidden controls.
            if (editing && p <= 0.51)
                || (!editing && p >= 0.48 && has_rail && !c.rail_hidden && !c.rail_motion.active())
            {
                body = body.push(Space::new().width(148).height(Fill));
            } else if editing {
                let name_input = |value: &str, right| {
                    text_input("", value)
                        .size(14)
                        .padding(iced::Padding::from([6, 7]).right(right))
                        .style(framed_input)
                };
                let empty = t.link_name.trim().is_empty();
                let mut link_name = stack![
                    name_input(&t.link_name, if empty { 25. } else { 7. })
                        .on_input(|v| msg(Action::Field(Field::LinkName, v)))
                ];
                if empty {
                    link_name = link_name.push(
                        container(crate::ui::tooltip::hint(
                            Icon::Info.tinted(15., muted),
                            "В связях будет показано основное название тайтла.",
                            tooltip::Position::Left,
                        ))
                        .align_right(Fill)
                        .center_y(30)
                        .padding([0, 7]),
                    );
                }
                // The native picker paints its handle outside its parent's clip.
                // During the rail slide draw a non-interactive label in the same footprint.
                let sliding = moving && p < 0.98;
                let picker_label = |label: String| -> Element<'static, Message> {
                    container(
                        row![
                            text(label).size(12).width(Fill),
                            Icon::ChevronDown.inline(12.)
                        ]
                        .align_y(iced::Alignment::Center),
                    )
                    .width(Fill)
                    .padding([6, 5])
                    .style(|theme| {
                        let style = tokens::dropdown(theme, pick_list::Status::Active);
                        container::Style {
                            background: Some(style.background),
                            border: style.border,
                            text_color: Some(style.text_color),
                            ..Default::default()
                        }
                    })
                    .into()
                };
                let mut rail = column![
                    column![
                        text(labels::STIL).size(13),
                        if sliding {
                            picker_label(t.project_style().to_string())
                        } else {
                            motion(
                                MotionFx::Menu,
                                pick_list(ProjectStyle::ALL, Some(t.project_style()), |style| {
                                    msg(Action::Style(style))
                                })
                                .style(tokens::dropdown)
                                .menu_style(tokens::dropdown_menu)
                                .width(Fill)
                                .text_size(12)
                                .padding([6, 5]),
                            )
                        }
                    ]
                    .spacing(5),
                    (!t.film).then(|| {
                        let options = [
                            labels::AVTOMATICHESKI,
                            labels::PRODOLZHAETSYA,
                            labels::ZAVERSHYON,
                            labels::PREKRASHCHYON,
                        ];
                        let selected = options
                            .iter()
                            .copied()
                            .find(|v| *v == t.release)
                            .unwrap_or(options[0]);
                        column![
                            text(labels::SOSTOYANIE_VYPUSKA).size(12),
                            if sliding {
                                picker_label(selected.to_owned())
                            } else {
                                motion(
                                    MotionFx::Menu,
                                    pick_list(options, Some(selected), |v| {
                                        msg(Action::Field(Field::Release, v.into()))
                                    })
                                    .style(tokens::dropdown)
                                    .menu_style(tokens::dropdown_menu)
                                    .width(Fill)
                                    .text_size(12)
                                    .padding([6, 5]),
                                )
                            }
                        ]
                        .spacing(5)
                        .padding(iced::Padding::ZERO.top(6))
                    }),
                    Space::new().height(6),
                    text(labels::SVYAZI).size(13),
                    text("Название в связях").size(12).color(muted),
                    link_name,
                    text(labels::KOROTKOE_NAZVANIE).size(12).color(muted),
                    name_input(&c.short_name, 7.).on_input(|value| msg(Action::ShortName(value))),
                ]
                .spacing(6)
                .width(134);
                if !t.film {
                    rail = rail.push(seasons::fields(c));
                }
                // After cancellation the outgoing rail reads the committed links.
                let links = if c.draft.is_some() {
                    &c.draft_links
                } else {
                    c.data.links()
                };
                if let Some((chronology, work)) = links.find(t.id) {
                    let positions: Vec<_> = chronology
                        .ordered_parts(work)
                        .filter(|id| !c.data.catalog.trash.contains(id))
                        .collect();
                    if positions.len() > 1
                        && let Some(i) = positions.iter().position(|id| *id == t.id)
                    {
                        rail = rail.push(
                        text(if t.film {
                            labels::format_label!(FORMAT_IZ_2 [],labels::CHAST,i+1,positions.len())
                        } else {
                            let number = seasons::draft_labels(c, &positions)[i];
                            format!("{} · {}", number.long(), number.chip())
                        })
                        .size(12)
                        .color(muted),
                    );
                    }
                    let name = if chronology.name.is_empty() {
                        labels::KHRONOLOGIYA.into()
                    } else {
                        labels::format_label!(FORMAT_KHRONOLOGIYA_2 [], chronology.name)
                    };
                    rail = rail.push(
                        text(name)
                            .size(12)
                            .color(muted)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    );
                }
                body = body.push(shift(
                    scrollable(rail).width(148).height(Fill).spacing(4),
                    148. * (1. - part(p, 0.51, 0.98)),
                    0.,
                    1.,
                ));
            } else if (!c.rail_hidden || c.rail_motion.active())
                && let Some((chronology, runs, selected)) = chronology_runs(&c.data, t.id)
            {
                let rail_width = 134.;
                let order = || {
                    let mut rail = column![].spacing(8).width(rail_width);
                    let parts = c.data.visible_parts(t.id);
                    if parts.len() > 1 {
                        let label = if t.film {
                            labels::CHASTI_2
                        } else {
                            labels::SEZONY
                        };
                        let seasons = column![
                            text(label).size(12).color(muted),
                            container(season_strip(&c.data, t.id, &parts))
                                .center_y(CARD_CONTROLS_HEIGHT),
                        ]
                        .spacing(CARD_HEADER_GAP);
                        rail = rail.push(seasons).push(iced::widget::rule::horizontal(1));
                    }
                    rail = rail.push(text(labels::KHRONOLOGIYA).size(12).color(muted));
                    if !chronology.name.is_empty() {
                        rail = rail.push(
                            text(&chronology.name)
                                .size(13)
                                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                        );
                    }
                    let mut works = column![].spacing(4).width(Fill);
                    for (i, &(work, first)) in runs.iter().enumerate() {
                        let active = i == selected;
                        let name =
                            work.display_name(if active { t } else { &c.data.titles[&first] });
                        let film = c.data.titles[&first].film;
                        let parts: Vec<_> = chronology
                            .ordered_parts(work)
                            .filter(|id| !c.data.catalog.trash.contains(id))
                            .collect();
                        let from = parts.iter().position(|id| *id == first).unwrap();
                        let next = runs[i + 1..]
                            .iter()
                            .find(|(next_work, _)| next_work.id == work.id)
                            .map(|(_, id)| id);
                        let to = next
                            .and_then(|next| parts.iter().position(|part| part == next))
                            .unwrap_or(parts.len());
                        let numbers = if !film && parts.len() > 1 {
                            seasons::labels_for(&c.data, &parts)
                        } else {
                            Vec::new()
                        };
                        let subtitle = if !film
                            && parts.len() > 1
                            && numbers
                                .iter()
                                .enumerate()
                                .any(|(i, n)| n.part.is_some() || n.number != i + 1)
                        {
                            if to == from + 1 {
                                numbers[from].long()
                            } else {
                                format!(
                                    "Сезоны {}–{}",
                                    numbers[from].chip(),
                                    numbers[to - 1].chip()
                                )
                            }
                        } else if from == 0 && to == parts.len() {
                            work_subtitle(film, parts.len(), active, work.unresolved)
                        } else if to == from + 1 {
                            let label = if film { labels::CHAST } else { labels::SEZON };
                            format!("{label} {to}")
                        } else {
                            let label = if film {
                                labels::CHASTI_2
                            } else {
                                labels::SEZONY
                            };
                            format!("{label} {}–{to}", from + 1)
                        };
                        let item = chronology_row(i + 1, name, subtitle, first, active, muted);
                        let hint = if active {
                            labels::TEKUSHCHEE_PROIZVEDENIE.into()
                        } else {
                            c.data.titles[&first].name_in_links().to_owned()
                        };
                        works = works.push(link_hint(item, hint));
                    }
                    column![
                        rail,
                        scrollable(container(works).max_width(rail_width))
                            .id("cinema-card-links")
                            .width(Fill)
                            .height(Fill)
                            .spacing(scrollbar_gap),
                    ]
                    .spacing(8)
                    .width(rail_width + scrollbar_gutter)
                    .height(Fill)
                };
                let projects: Vec<_> = c
                    .data
                    .links()
                    .related(chronology.id)
                    .filter_map(|p| visible_project(&c.data, p))
                    .collect();
                let rail: Element<'_, Message> = if projects.is_empty() {
                    order().into()
                } else {
                    let w = rail_width + scrollbar_gutter;
                    let related = || {
                        let mut rows = column![].spacing(4).width(rail_width);
                        for (index, (name, id, count)) in projects.iter().enumerate() {
                            let item = chronology_row(
                                index + 1,
                                name,
                                format!("Карточек: {count}"),
                                *id,
                                false,
                                muted,
                            );
                            rows = rows.push(item);
                        }
                        column![
                            text("Связанные хронологии").size(12).color(muted),
                            scrollable(rows).height(Fill).spacing(scrollbar_gap)
                        ]
                        .spacing(8)
                        .width(w)
                        .height(Fill)
                    };
                    let viewport: Element<'_, Message> = if !c.related_motion.active() {
                        if c.related_open {
                            related().into()
                        } else {
                            order().into()
                        }
                    } else {
                        let pages =
                            iced::widget::scrollable(row![order(), related()].width(w * 2.))
                                .direction(iced::widget::scrollable::Direction::Horizontal(
                                    iced::widget::scrollable::Scrollbar::hidden(),
                                ));
                        container(iced::widget::pin(pages).x(-w * c.related_motion.value()))
                            .clip(true)
                            .into()
                    };
                    let switch = rail_action(
                        if c.related_open {
                            "Кроссоверы"
                        } else {
                            "Хронология"
                        },
                        Icon::Exchange,
                        Action::CrossoverView(!c.related_open),
                    );
                    column![container(viewport).height(Fill), switch]
                        .spacing(8)
                        .width(w)
                        .height(Fill)
                        .into()
                };
                let rail = shift(rail, 148. * part(p, 0., 0.48), 0., 1.);
                if c.rail_motion.active() {
                    let visible = (rail_width + scrollbar_gutter) * (1. - c.rail_motion.value());
                    body = body.push(
                        scrollable(rail)
                            .direction(iced::widget::scrollable::Direction::Horizontal(
                                iced::widget::scrollable::Scrollbar::hidden(),
                            ))
                            .width(visible.max(1.))
                            .height(Fill),
                    );
                } else {
                    body = body.push(rail);
                }
            }
            body.into()
        };
        let body = if moving {
            stack![
                build_body(false),
                build_body(true),
                wave.overlay(),
                anchors.overlay(p, &t.name, &t.description)
            ]
            .into()
        } else {
            build_body(p == 1.)
        };
        let muted = tokens::muted(self.light_theme);
        let panel = container(
            column![
                container(column![header, iced::widget::rule::horizontal(1)].spacing(14))
                    .padding(iced::Padding::ZERO.right(scrollbar_gutter)),
                row![Space::new().width(118), body].spacing(8)
            ]
            .spacing(14),
        )
        .padding(iced::Padding {
            right: 22. - scrollbar_gutter,
            ..iced::Padding::new(22.)
        })
        .width(742)
        .height(height)
        .style(tokens::panel);
        let h = cover_height;
        let w = h * 2. / 3.;
        let show_score = p >= 0.5 || t.score().is_some();
        let show_priority = p < 0.5 && t.status == PLANNED && !read_only;
        let priority_top = if show_score {
            COVER_EDGE_INSET + COVER_SCORE_HEIGHT + COVER_BADGE_GAP
        } else {
            12.
        };
        let notice_top = priority_top
            + if show_priority {
                COVER_TAB_HEIGHT + COVER_BADGE_GAP
            } else {
                0.
            };
        let cover: Element<'_, Message> = if c.loading_cover() {
            container(
                column![
                    motion(MotionFx::Spinner, Space::new().width(28).height(28)),
                    text(labels::ZAGRUZHAEM_OBLOZHKU).size(13).color(muted),
                ]
                .spacing(10)
                .align_x(iced::Alignment::Center),
            )
            .center_x(w)
            .center_y(h)
            .style(tokens::panel)
            .into()
        } else {
            let artwork = stack![self.poster(t, w, h, tokens::RADIUS)];
            let artwork = if show_score {
                artwork.push(
                    container(
                        container(score(t, 1.))
                            .id("cover-score")
                            .padding([4, 8])
                            .center_y(COVER_SCORE_HEIGHT)
                            .style(|_| container::Style {
                                border: iced::Border::default().rounded(8),
                                background: Some(iced::Color::from_rgba(0., 0., 0., 0.7).into()),
                                text_color: Some(iced::Color::WHITE),
                                ..Default::default()
                            }),
                    )
                    .padding(COVER_EDGE_INSET),
                )
            } else {
                artwork
            };
            let artwork = if let Some(own) = notice {
                artwork.push(
                    container(announcement_mark(c, t.id, own))
                        .padding(iced::Padding::ZERO.left(COVER_EDGE_INSET).top(notice_top)),
                )
            } else {
                artwork
            };
            let empty = p >= 0.58 && !t.cover;
            let action = if empty { Action::Attach } else { Action::Cover };
            let cover = button(container(artwork).id("cinema-cover-art"))
                .padding(0)
                .width(w)
                .height(h)
                .clip(true)
                .style(tokens::note_card)
                .on_press(msg(action.clone()));
            let (glyph, size, target, label) = if empty {
                (Icon::New, 38., 70., labels::VYBRAT_OBLOZHKU)
            } else {
                (Icon::ZoomIn, 17., COVER_ZOOM_SIZE, labels::OTKRYT_OBLOZHKU)
            };
            let glyph =
                glyph
                    .view()
                    .width(size)
                    .height(size)
                    .style(|_, _| iced::widget::svg::Style {
                        color: Some(iced::Color::WHITE),
                    });
            let control = button(container(glyph).center(target))
                .padding(0)
                .on_press(msg(action))
                .style(move |theme, status| {
                    let mut style = cover_control(theme, status);
                    if empty {
                        style.border.radius = (target / 2.).into();
                    }
                    style
                });
            let hint = container(crate::ui::tooltip::hint(
                control,
                label,
                tooltip::Position::Bottom,
            ));
            iced::widget::hover(
                cover,
                if empty {
                    hint.center_x(w).center_y(h)
                } else {
                    hint.align_right(w)
                        .align_bottom(h)
                        .padding(COVER_ZOOM_INSET)
                },
            )
        };
        let cover = if p < 0.5 && !read_only {
            let reveal = c.ticket_reveal.value();
            let star = c.ticket_star.value();
            let hit_height = 44.;
            let ticket_top = if show_priority {
                priority_top - (hit_height - COVER_TAB_HEIGHT) / 2.
            } else {
                6.
            };
            let ticket = button(
                container(favorite_ticket(reveal, star, show_priority))
                    .id("cinema-favorite")
                    .height(hit_height)
                    .align_y(iced::Alignment::Center)
                    .align_right(ticket_width(reveal, star, show_priority).max(44.)),
            )
            .padding(0)
            .on_press(msg(Action::Favorite(t.id, !t.favorite)))
            .style(|_, _| button::Style::default());
            let area = mouse_area(ticket)
                .on_enter(msg(Action::HoverTicket(t.id, true)))
                .on_exit(msg(Action::HoverTicket(t.id, false)));
            stack![
                cover,
                container(area)
                    .padding(iced::Padding::ZERO.top(ticket_top))
                    .align_right(w)
            ]
            .into()
        } else if t.favorite {
            stack![
                cover,
                container(favorite_ticket(0., 1., false))
                    .padding(iced::Padding::ZERO.top(15))
                    .align_right(w)
            ]
            .into()
        } else {
            cover
        };
        let cover: Element<Message> = if show_priority {
            stack![
                cover,
                container(priorities::picker(t.id, c.data.priority(t.id)))
                    .padding(iced::Padding::ZERO.top(priority_top))
            ]
            .into()
        } else {
            cover
        };
        let mut cover_column = column![Space::new().height(cover_top), cover]
            .spacing(0)
            .width(w);
        // Share the space below the artwork with the editor's cover controls.
        if p < 0.43 && existing && !read_only && c.universe_of(t.id).is_some() {
            let exit = part(p, 0.02, 0.43);
            cover_column = cover_column.push(shift(
                container(cover_universe(t.id, c.universe_hover.value(), 1. - exit))
                    .width(w)
                    .padding(iced::Padding::ZERO.top(cover_actions_top)),
                0.,
                -8. * exit,
                1.,
            ));
        } else if p > 0.43 && t.cover {
            let actions = row![
                icon(labels::ZAMENIT_OBLOZHKU, Icon::Picture, Action::Attach),
                icon(labels::UBRAT_OBLOZHKU, Icon::Discard, Action::RemoveCover),
            ]
            .spacing(8);
            cover_column = cover_column.push(shift(
                container(actions).center_x(w).padding(iced::Padding {
                    top: cover_actions_top,
                    ..iced::Padding::ZERO
                }),
                0.,
                -44. * (1. - part(p, 0.43, 0.94)),
                1.,
            ));
        }
        // The stack measures the panel first. Reserve room for the cover
        // actions even when the film form is shorter than the cover column.
        let mut cover_offset = Space::new().width(w - 132.);
        if editing || existing {
            cover_offset =
                cover_offset.height(cover_top + h + cover_actions_top + COVER_ACTION_HEIGHT);
        }
        let mut frame = stack![row![cover_offset, panel], cover_column];
        if p < 0.45 && (total.is_some() || (existing && !read_only && can_mark_watched(t))) {
            let motion = c.episode_motion.value();
            let control = if let Some(total) =
                total.filter(|_| c.episode_panel || c.episode_motion.active())
            {
                // Consume clicks outside the sheet before they reach the cover or the fields.
                frame = frame.push(opaque(
                    mouse_area(Space::new().width(Fill).height(Fill))
                        .on_press(msg(Action::EpisodePanel(false))),
                ));
                // Span the cover and the article, stopping before the chronology.
                let article_width = if has_rail {
                    428. + (144. + scrollbar_gutter) * reveal
                } else {
                    572.
                };
                let width = w + 16. + article_width - COVER_EDGE_INSET;
                episodes::panel(c, t, total, width, motion, self.light_theme)
            } else {
                let ring = existing.then(|| self.quick_watch_ring(t)).flatten();
                let mut controls = row![].spacing(8).align_y(iced::Alignment::Center);
                if total.is_some() {
                    let available = w
                        - COVER_EDGE_INSET
                        - COVER_ZOOM_INSET
                        - COVER_ZOOM_SIZE
                        - 6.
                        - if ring.is_some() { 38. + 8. } else { 0. };
                    let counter = episodes::counter(t, c.replay(t.id).map(|m| m.len()));
                    controls = controls.push(
                        container(counter)
                            .max_width(available)
                            .id("episode-counter"),
                    );
                }
                if let Some(ring) = ring {
                    controls = controls.push(ring);
                }
                controls.into()
            };
            frame = frame.push(shift(
                container(control).align_bottom(cover_top + h).padding(
                    iced::Padding::ZERO
                        .left(COVER_EDGE_INSET)
                        .bottom(COVER_EDGE_INSET),
                ),
                0.,
                48. * part(p, 0.02, 0.45),
                1.,
            ));
        }
        // Only the backdrop accepts clicks while actions exchange their identities.
        let frame = if p != f32::from(editing) {
            motion(MotionFx::TitleGhost, frame)
        } else {
            frame.into()
        };
        let mut layers = stack![self.backdrop_with(frame, close.clone())];
        if let Some((field, month)) = c.calendar {
            let calendar = self.date_calendar(
                field.label(),
                month,
                parse_release_day(&c.dates[field.index()]),
                close,
                |next| msg(Action::CalendarMonth(next)),
                |day| msg(Action::CalendarDay(day)),
            );
            layers = layers.push(calendar);
        }
        layers.into()
    }
}
fn paragraph_height(
    value: &str,
    width: f32,
    size: f32,
    line_height: iced::widget::text::LineHeight,
    weight: iced::font::Weight,
    wrapping: text::Wrapping,
) -> f32 {
    use iced::advanced::text::{Paragraph, Renderer, Text};
    <iced::Renderer as Renderer>::Paragraph::with_text(Text {
        content: value,
        bounds: Size::new(width, f32::INFINITY),
        size: size.into(),
        line_height,
        font: iced::Font {
            weight,
            ..crate::ui::fonts::FAMILY
        },
        align_x: Default::default(),
        align_y: iced::alignment::Vertical::Top,
        shaping: Default::default(),
        wrapping,
    })
    .min_height()
}

// Measure with the same renderer and font as the actual tile; split only at grapheme boundaries.
#[derive(Default)]
pub(super) struct NoteCaption {
    text: String,
    width: f32,
    shortened: Option<String>,
}
impl NoteCaption {
    pub(super) fn filter_tag(&mut self, name: &str, width: f32) -> String {
        if self.width != width || self.text != name {
            self.text = name.to_owned();
            self.width = width;
            self.shortened = shorten_at(name, width, 12.);
        }
        self.shortened.as_ref().unwrap_or(&self.text).clone()
    }

    fn suggestion<'a>(&mut self, title: &'a str, width: f32) -> Element<'a, Message> {
        // Reserve three full lines even when the home row shrinks.
        let line = text::LineHeight::Absolute(18.into());
        let wrap = text::Wrapping::WordOrGlyph;
        if self.width != width || self.text != title {
            self.text = title.to_owned();
            self.width = width;
            self.shortened = shorten_to_fit(title, |value| {
                paragraph_height(value, width, 15., line, iced::font::Weight::Normal, wrap) <= 54.
            });
        }
        let label = self
            .shortened
            .clone()
            .map_or_else(|| text(title), text)
            .size(15)
            .line_height(line)
            .wrapping(wrap);
        if self.shortened.is_some() {
            crate::ui::tooltip::hint(label, title, tooltip::Position::Top).into()
        } else {
            label.into()
        }
    }

    // Hover, focus and density ticks do not change the title's glyph advances.
    pub(super) fn label<'a>(&mut self, title: &'a str, width: f32) -> Element<'a, Message> {
        if self.width != width || self.text != title {
            self.text = title.to_owned();
            self.width = width;
            self.shortened = shortened_title(title, width);
        }
        title_label(title, self.shortened.clone())
    }
}

fn shortened_title(title: &str, width: f32) -> Option<String> {
    shorten_at(title, width, 22.)
}

fn shorten_at(title: &str, width: f32, size: f32) -> Option<String> {
    shorten_to_fit(title, |value| measured_width(value, size) <= width)
}

fn shorten_to_fit(title: &str, fits: impl Fn(&str) -> bool) -> Option<String> {
    use unicode_segmentation::UnicodeSegmentation;
    if fits(title) {
        return None;
    }
    let ends: Vec<_> = title.grapheme_indices(true).map(|(i, _)| i).collect();
    let n = ends.partition_point(|i| fits(&format!("{}…", &title[..*i])));
    let end = n.checked_sub(1).map_or(0, |i| ends[i]);
    Some(format!("{}…", &title[..end]))
}

fn title_label<'a>(title: &'a str, shortened: Option<String>) -> Element<'a, Message> {
    let Some(shortened) = shortened else {
        return text(title).size(22).into();
    };
    crate::ui::tooltip::hint(text(shortened).size(22), title, tooltip::Position::Top).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::{
        Layout,
        layout::Limits,
        widget::{Id, Operation, Tree},
    };

    #[derive(Default)]
    struct ScrollGeometry {
        target: Option<Id>,
        viewport: iced::Rectangle,
        content: iced::Rectangle,
        offset: iced::Vector,
    }

    impl Operation for ScrollGeometry {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }

        fn scrollable(
            &mut self,
            id: Option<&Id>,
            viewport: iced::Rectangle,
            content: iced::Rectangle,
            offset: iced::Vector,
            _state: &mut dyn iced::advanced::widget::operation::Scrollable,
        ) {
            if self.target.as_ref().is_none_or(|target| Some(target) == id) {
                self.viewport = viewport;
                self.content = content;
                self.offset = offset;
            }
        }
    }

    #[test]
    fn cinema_episode_panel_reveals_once_and_stops_requesting_frames() {
        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let mut title = Title::new("Аниме".into());
        title.film = false;
        title.set_series_progress(87, Some(130));
        let mut state = State::default();
        state.episode_motion.target(1., 0.34, false);
        let mut tree = Tree::empty();
        let size = Size::new(800., 420.);
        let mut reveals = vec![];
        let mut offsets = 0;
        for frame in 0..40 {
            state.tick(1. / 60.);
            let mut view: Element<'_, Message> = container(episodes::panel(
                &state,
                &title,
                130,
                703.,
                state.episode_motion.value(),
                false,
            ))
            .align_bottom(420.)
            .into();
            tree.diff(view.as_widget());
            let node =
                view.as_widget_mut()
                    .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, size));
            let mut messages = vec![];
            let mut ui = iced::advanced::Shell::new(&mut messages);
            view.as_widget_mut().update(
                &mut tree,
                &iced::Event::Window(iced::window::Event::RedrawRequested(
                    iced::time::Instant::now(),
                )),
                Layout::new(&node),
                iced::mouse::Cursor::Unavailable,
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut ui,
                &iced::Rectangle::with_size(size),
            );
            if frame > 24 {
                assert_eq!(ui.redraw_request(), iced::window::RedrawRequest::Wait);
                assert!(messages.is_empty());
                assert!(!state.animating());
            }
            for message in messages {
                match message {
                    Message::Cinema(Action::RevealEpisodes(x)) => reveals.push(x),
                    Message::Cinema(Action::EpisodeOffset(_)) => offsets += 1,
                    _ => panic!("unexpected event: {message:?}"),
                }
            }
        }
        assert_eq!(reveals.len(), 1);
        assert!((reveals[0] - (87. * 34. - 619. * 0.42)).abs() < 1.);
        assert!(offsets <= 1, "{offsets} scroll events without user input");
    }

    #[test]
    fn quick_watch_undo_keeps_priority_and_the_original_planning_date() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let id = Uuid::from_u128(103);
        let t = shell.cinema.data.titles.get_mut(&id).unwrap();
        t.set_viewing_status(PLANNED);
        let plan = PlanEntry {
            priority: Some(Priority::High),
            added: t.updated - chrono::Duration::days(3),
        };
        shell.cinema.data.plans.insert(id, plan);
        let old = shell.cinema.data.titles[&id].clone();
        let _ = shell.update(msg(Action::Hover(id, true)));
        shell.cinema.tick(1.);
        assert!(shell.cinema.tile_motion.contains_key(&id));
        let _ = shell.update(msg(Action::StartWatching(id)));
        assert_eq!(shell.cinema.data.titles[&id].status, WATCHING);
        assert!(!shell.cinema.data.plans.contains_key(&id));
        assert!(shell.cinema.tile_motion.is_empty());
        let _ = shell.update(msg(Action::Journal(journal::Command::Undo)));
        assert_eq!(shell.cinema.data.titles[&id], old);
        assert_eq!(shell.cinema.data.plans[&id], plan);
        shell.cinema.data.plans.remove(&id);
        let _ = shell.update(msg(Action::MarkWatched(id)));
        let _ = shell.update(msg(Action::Journal(journal::Command::Undo)));
        assert_eq!(shell.cinema.data.plans[&id].added, old.updated);
        assert_eq!(shell.cinema.data.priority(id), None);
    }

    #[test]
    fn quick_watch_keeps_scrolling_live_while_saving() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        shell.cinema.saving = true;
        let id = Uuid::from_u128(100);
        let _ = shell.update(msg(Action::ListScrolled(4000., 200.)));
        let _ = shell.update(msg(Action::MarkWatched(id)));
        assert_eq!(shell.cinema.list_offset, 4000.);
        assert_eq!(shell.cinema.list_header_height, 200.);
        assert_eq!(shell.cinema.data.titles[&id].status, WATCHING);
    }

    #[test]
    fn tile_preview_stays_at_the_bottom_and_episode_controls_do_not_overlap() {
        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        shell.size = Size::new(900., 640.);
        shell.reduce = true;
        let id = Uuid::from_u128(100);
        let measure = |mut view: Element<'_, Message>| {
            let mut tree = Tree::new(view.as_widget());
            let node = view.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &Limits::new(Size::ZERO, Size::new(900., 640.)),
            );
            let mut bounds = super::super::visual_tests::Bounds::default();
            view.as_widget_mut()
                .operate(&mut tree, Layout::new(&node), &renderer, &mut bounds);
            bounds.0
        };
        for status in [PLANNED, WATCHING, WATCHED] {
            shell
                .cinema
                .data
                .titles
                .get_mut(&id)
                .unwrap()
                .set_viewing_status(status);
            for step in 0..=10 {
                let hover = step as f32 / 10.;
                shell
                    .cinema
                    .tile_motion
                    .entry(id)
                    .or_default()
                    .target(hover, 0., true);
                let rects = measure(shell.cinema_tile(&shell.cinema.data.titles[&id]));
                if step == 0 {
                    assert!(!rects.contains_key("cinema-tile-preview"));
                    continue;
                }
                let preview = rects["cinema-tile-preview"];
                assert!((preview.height - tokens::CARD_PREVIEW_HEIGHT * hover).abs() < 0.01);
                assert!(
                    (preview.y + preview.height + 12. - shell.cinema_tile_height()).abs() < 0.01
                );
                if let Some(mark) = rects.get("cinema-mark-watched") {
                    assert!(mark.y + mark.height < preview.y);
                }
            }
        }
        shell
            .cinema
            .data
            .titles
            .get_mut(&id)
            .unwrap()
            .set_viewing_status(WATCHING);
        let _ = shell.update(msg(Action::Open(id)));
        for n in [12, 12345678, u32::MAX] {
            let t = shell.cinema.data.titles.get_mut(&id).unwrap();
            t.set_series_progress(n - 1, Some(n));
            let rects = measure(shell.cinema_overlay());
            let art = rects["cinema-cover-art"];
            let ring = rects["cinema-watch-ring"];
            let count = rects["episode-counter"];
            let universe = rects["cover-universe"];
            assert!((universe.center_x() - art.center_x()).abs() < 0.5);
            assert!((110. ..160.).contains(&universe.width));
            assert_eq!(universe.y, art.y + art.height + 8.);
            assert_eq!(universe.height, COVER_ACTION_HEIGHT);
            assert!(universe.y + universe.height <= shell.size.height);
            assert!(count.x + count.width < ring.x);
            assert!(ring.x + ring.width < art.x + art.width - COVER_ZOOM_SIZE - COVER_ZOOM_INSET);
        }
        let film = shell.cinema.data.titles.get_mut(&id).unwrap();
        film.film = true;
        film.set_viewing_status(WATCHED);
        let rects = measure(shell.cinema_overlay());
        assert!(!rects.contains_key("episode-counter"));
        assert!(!rects.contains_key("cinema-watch-ring"));
        let entry = rects["cover-universe"];
        let art = rects["cinema-cover-art"];
        assert!((entry.center_x() - art.center_x()).abs() < 0.5);
        assert!((110. ..160.).contains(&entry.width));
        assert_eq!(entry.y, art.y + art.height + 12.);
        assert_eq!(entry.height, COVER_ACTION_HEIGHT);
        let _ = shell.update(msg(Action::Edit));
        assert!(!measure(shell.cinema_overlay()).contains_key("cover-universe"));
    }

    #[test]
    fn hovering_the_quick_control_pauses_only_its_tile_and_resumes_on_exit() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let id = Uuid::from_u128(100);
        shell.cinema.hover_tile(id, true, false);
        shell.cinema.tick(0.03);
        let initial = shell.cinema.tile_motion[&id].value();
        let _ = shell.update(msg(Action::HoverQuickWatch(id, true)));
        shell.cinema.tick(0.5);
        assert_eq!(shell.cinema.tile_motion[&id].value(), initial);
        assert!(!shell.cinema.animating());
        let _ = shell.update(msg(Action::HoverQuickWatch(id, false)));
        shell.cinema.tick(0.5);
        assert_eq!(shell.cinema.tile_motion[&id].value(), 1.);
    }

    fn click_events(shell: &Shell, mut view: Element<'_, Message>, target: &str) -> Vec<Message> {
        use iced::mouse::{Button, Cursor, Event};
        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let mut tree = Tree::new(view.as_widget());
        let node =
            view.as_widget_mut()
                .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, shell.size));
        let mut measured = super::super::visual_tests::Bounds::default();
        view.as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &renderer, &mut measured);
        let center = measured.0[target].center();
        let mut events = vec![];
        for event in [
            Event::ButtonPressed(Button::Left),
            Event::ButtonReleased(Button::Left),
        ] {
            view.as_widget_mut().update(
                &mut tree,
                &iced::Event::Mouse(event),
                Layout::new(&node),
                Cursor::Available(center),
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut iced::advanced::Shell::new(&mut events),
                &iced::Rectangle::with_size(shell.size),
            );
        }
        events
    }

    fn click_target(shell: &Shell, view: Element<'_, Message>, target: &str) -> Message {
        let mut events = click_events(shell, view, target);
        assert_eq!(events.len(), 1, "{events:?}");
        events.pop().unwrap()
    }

    #[test]
    fn cover_universe_opens_the_current_title_with_either_rail_state() {
        let mut shell = Shell::with_demo(true);
        shell.size = Size::new(1120., 760.);
        shell.nav.page = Page::Cinema;
        shell.reduce = true;
        let id = Uuid::from_u128(100);
        let _ = shell.update(msg(Action::Open(id)));
        for hidden in [false, true] {
            if shell.cinema.rail_hidden != hidden {
                let _ = shell.update(msg(Action::ToggleRail));
            }
            assert_eq!(shell.cinema.rail_hidden, hidden);
            let click = click_target(&shell, shell.cinema_overlay(), "cover-universe");
            assert!(
                matches!(click, Message::Cinema(Action::Atlas(atlas::Command::Enter(key))) if key == id)
            );
            let _ = shell.update(click);
            assert!(shell.browsing_universes());
            let _ = shell.update(msg(Action::Atlas(atlas::Command::Back)));
            assert_eq!(shell.cinema.current, Some(id));
        }
        let _ = shell.update(msg(Action::EpisodePanel(true)));
        shell.cinema.tick(1.);
        assert!(shell.cinema.episode_panel);
        let events = click_events(&shell, shell.cinema_overlay(), "cover-universe");
        assert!(
            !events
                .iter()
                .any(|m| matches!(m, Message::Cinema(Action::Atlas(_))))
        );
    }

    #[test]
    fn quick_watch_badge_advances_one_step_and_cover_ring_finishes() {
        let mut shell = Shell::with_demo(true);
        shell.size = Size::new(1120., 760.);
        shell.nav.page = Page::Cinema;
        shell.reduce = true;
        shell.system_reduce = false;
        let mut t = Title::new("Аниме".into());
        t.name = "Сезон".into();
        t.film = false;
        t.set_series_progress(0, Some(11));
        t.set_viewing_status(PLANNED);
        let id = t.id;
        shell.cinema.data.titles.insert(id, t);
        shell.cinema.data.catalog.ids.push(id);

        let check = |shell: &Shell, view: Element<'_, Message>, target: &str| {
            let event = click_target(shell, view, target);
            if target == "cinema-mark-watched" && shell.cinema.data.titles[&id].status == PLANNED {
                assert!(matches!(event, Message::Cinema(Action::StartWatching(key)) if key==id));
            } else {
                assert!(matches!(event, Message::Cinema(Action::MarkWatched(key)) if key==id));
            }
            event
        };

        let mark = "cinema-mark-watched";
        let ring = "cinema-watch-ring";
        for status in [PLANNED, WATCHING] {
            let t = shell.cinema.data.titles.get_mut(&id).unwrap();
            t.set_series_progress(if status == WATCHING { 4 } else { 0 }, Some(11));
            t.set_viewing_status(status);
            t.description = "Описание".into();
            shell.cinema.hover_tile(id, true, true);
            let t = &shell.cinema.data.titles[&id];
            check(&shell, shell.cinema_tile(t), mark);
            check(&shell, shell.cinema_block(t, 340.), mark);
            check(&shell, shell.cinema_entry(t, 840., true, true), mark);
            let _ = shell.update(msg(Action::Open(id)));
            let click = check(&shell, shell.cinema_overlay(), mark);
            check(&shell, shell.cinema_overlay(), ring);
            if status == PLANNED {
                let _ = shell.update(msg(Action::Close));
            }
            let _ = shell.update(click);
            assert_eq!(shell.cinema.current, (status == WATCHING).then_some(id));
            let t = &shell.cinema.data.titles[&id];
            if status == PLANNED {
                assert_eq!((t.status, t.seen), (WATCHING, 0));
                assert!(shell.quick_watch_ring(t).is_some());
            } else {
                assert_eq!((t.status, t.seen), (WATCHED, 11));
                assert!(shell.quick_watch_ring(t).is_none());
            }
        }
        let _ = shell.update(msg(Action::Status(3)));
        let _ = shell.update(msg(Action::MarkWatched(id)));
        assert_eq!(shell.cinema.data.titles[&id].status, 3);
    }

    #[test]
    fn quick_watch_start_preserves_progress_and_rejects_late_clicks() {
        for (film, total) in [(true, Some(1)), (false, Some(12)), (false, None)] {
            let mut shell = Shell::with_demo(true);
            shell.nav.page = Page::Cinema;
            let id = Uuid::from_u128(100);
            let t = shell.cinema.data.titles.get_mut(&id).unwrap();
            t.film = film;
            if !film {
                t.set_series_progress(5, total);
                assert!(t.toggle_episode(2));
            }
            t.set_viewing_status(PLANNED);
            let _ = shell.update(msg(Action::Open(id)));
            let _ = shell.update(msg(Action::StartWatching(id)));
            let t = &shell.cinema.data.titles[&id];
            assert_eq!(shell.cinema.current, Some(id));
            assert_eq!(
                (t.status, t.seen, t.episodes),
                (WATCHING, if film { 0 } else { 4 }, total)
            );
            if !film {
                assert!(!t.watched_episode(2));
                assert!(t.watched_episode(5));
            }
            let _ = shell.update(msg(Action::Status(WATCHED)));
            let _ = shell.update(msg(Action::StartWatching(id)));
            assert_eq!(shell.cinema.data.titles[&id].status, WATCHED);
        }
    }

    #[test]
    fn quick_watch_does_not_invent_episode_totals() {
        for film in [true, false] {
            let mut shell = Shell::with_demo(true);
            shell.nav.page = Page::Cinema;
            let id = Uuid::from_u128(100);
            let t = shell.cinema.data.titles.get_mut(&id).unwrap();
            t.film = film;
            t.set_viewing_status(WATCHING);
            if !film {
                t.set_series_progress(5, None);
                assert!(t.toggle_episode(2));
            }
            let _ = shell.update(msg(Action::MarkWatched(id)));
            let t = &shell.cinema.data.titles[&id];
            assert_eq!(t.status, WATCHED);
            assert_eq!(
                (t.seen, t.episodes),
                if film { (1, Some(1)) } else { (4, None) }
            );
            if !film {
                assert!(!t.watched_episode(2));
                assert!(t.watched_episode(5));
            }
        }
    }

    #[test]
    fn cinema_episode_panel_captures_cover_clicks_and_keeps_the_card_open() {
        use iced::mouse::{Button, Cursor, Event};
        let mut shell = Shell::with_demo(true);
        shell.size = Size::new(1120., 760.);
        shell.nav.page = Page::Cinema;
        shell.reduce = false;
        shell.system_reduce = false;
        let mut t = Title::new("Аниме".into());
        t.name = "Сезон".into();
        t.film = false;
        t.set_series_progress(0, Some(11));
        let id = t.id;
        shell.cinema.data.titles.insert(id, t);
        shell.cinema.data.catalog.ids.push(id);
        let _ = shell.update(msg(Action::Open(id)));
        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let click_view = |shell: &Shell, mut view: Element<'_, Message>, x, y| {
            let mut tree = Tree::new(view.as_widget());
            let node = view.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &Limits::new(Size::ZERO, shell.size),
            );
            let mut events = vec![];
            for event in [
                Event::ButtonPressed(Button::Left),
                Event::ButtonReleased(Button::Left),
            ] {
                view.as_widget_mut().update(
                    &mut tree,
                    &iced::Event::Mouse(event),
                    Layout::new(&node),
                    Cursor::Available(iced::Point::new(x, y)),
                    &renderer,
                    &mut iced::advanced::clipboard::Null,
                    &mut iced::advanced::Shell::new(&mut events),
                    &iced::Rectangle::with_size(shell.size),
                );
            }
            assert_eq!(events.len(), 1, "{events:?}");
            events.remove(0)
        };
        let click = |shell: &Shell, x, y| click_view(shell, shell.cinema_overlay(), x, y);
        // Target the counter and the first episode relative to the actual artwork.
        let mut view = shell.cinema_overlay();
        let mut tree = Tree::new(view.as_widget());
        let node =
            view.as_widget_mut()
                .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, shell.size));
        let mut measured = super::super::visual_tests::Bounds::default();
        view.as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &renderer, &mut measured);
        let art = measured.0["cinema-cover-art"];
        assert!(!measured.0.contains_key("cover-universe"));
        let x = art.x + 33.;
        let y = art.y + art.height - 31.;
        drop(view);
        let hit = click(&shell, x, y);
        assert!(matches!(hit, Message::Cinema(Action::EpisodePanel(true))));
        let _ = shell.update(hit);
        shell.cinema.tick(0.08);
        let mid = shell.cinema.episode_motion.value();
        assert!(mid > 0. && mid < 1.);
        shell.cinema.tick(1.);
        let hit = click(&shell, x, y);
        assert!(matches!(hit, Message::Cinema(Action::ToggleEpisode(key, 1)) if key == id));
        let _ = shell.update(hit);
        assert!(shell.cinema.episode_panel);
        assert_eq!(shell.cinema.data.titles[&id].seen, 1);
        // With an unknown total the same rightmost area always adds the next episode.
        shell
            .cinema
            .data
            .titles
            .get_mut(&id)
            .unwrap()
            .set_series_progress(10, None);
        for n in [11, 12] {
            let hit = click(&shell, art.x + 802., y);
            assert!(
                matches!(hit,Message::Cinema(Action::ToggleEpisode(key,ep)) if key==id && ep==n),
                "{hit:?}"
            );
            let _ = shell.update(hit);
            let t = &shell.cinema.data.titles[&id];
            assert_eq!(
                (t.seen, t.episodes, t.next_episode()),
                (n, None, Some(n + 1))
            );
            assert!(shell.cinema.episode_panel);
        }
        let outside = click(&shell, 195., 400.);
        assert!(matches!(
            outside,
            Message::Cinema(Action::EpisodePanel(false))
        ));
        let _ = shell.update(outside);
        shell.cinema.tick(0.06);
        assert!(shell.cinema.episode_motion.active());
        shell.cinema.tick(1.);
        shell
            .cinema
            .data
            .titles
            .get_mut(&id)
            .unwrap()
            .set_series_progress(34, Some(130));
        let _ = shell.update(msg(Action::EpisodePanel(true)));
        shell.cinema.tick(1.);
        for (x, direction) in [(art.x + 33., -1.), (art.x + 822., 1.)] {
            let arrow = click(&shell, x, y - 10.);
            assert!(
                matches!(arrow, Message::Cinema(Action::ScrollEpisodes(dx)) if dx.signum() == direction),
                "{arrow:?}"
            );
        }
        shell.last = Some(Instant::now());
        let _ = shell.update(Message::Dismiss);
        assert!(shell.last.is_none());
        shell.cinema.tick(1.);
        shell.reduce = true;
        let _ = shell.update(msg(Action::EpisodePanel(true)));
        assert_eq!(shell.cinema.episode_motion.value(), 1.);
        let _ = shell.update(Message::Dismiss);
        assert_eq!(shell.cinema.episode_motion.value(), 0.);
        assert_eq!(shell.cinema.current, Some(id));
        let _ = shell.update(msg(Action::EpisodePanel(true)));
        // A backdrop click closes both layers in one exit, even during the reveal.
        for reduce in [true, false] {
            shell.reduce = reduce;
            let _ = shell.update(msg(Action::Open(id)));
            let _ = shell.update(msg(Action::EpisodePanel(true)));
            shell.cinema.tick(0.08);
            shell.cinema.saving = true;
            let blocked = click_view(&shell, shell.view(), 12., 12.);
            let _ = shell.update(blocked);
            assert!(shell.pending_motion.is_none());
            assert!(shell.cinema.episode_panel);
            shell.cinema.saving = false;
            let background = click_view(&shell, shell.view(), 12., 12.);
            let _ = shell.update(background);
            if !reduce {
                let end = shell.pending_motion.as_ref().unwrap().end;
                assert!(shell.cinema.episode_panel);
                let _ = shell.update(Message::Tick(end));
            }
            assert!(shell.cinema.current.is_none());
            assert!(!shell.cinema.episode_panel);
            assert_eq!(shell.cinema.episode_motion.value(), 0.);
            assert!(shell.pending_motion.is_none());
        }
        let _ = shell.update(msg(Action::Open(id)));
        let _ = shell.update(msg(Action::EpisodePanel(true)));
        let _ = shell.update(msg(Action::Edit));
        assert!(!shell.cinema.episode_panel);
    }

    #[test]
    fn cinema_episode_rail_has_stable_width_and_settles_after_show() {
        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let size = Size::new(428., 100.);
        let viewport = iced::Rectangle::with_size(size);
        let mut title = Title::new("Аниме".into());
        title.film = false;
        for (total, step) in [(15, 30.), (130, 34.), (10_000, 48.)] {
            title.episodes = Some(total);
            let width = total as f32 * step - 3.;
            for offset in [0., width / 2., width - 380.] {
                let state = State {
                    episode_offset: offset,
                    ..Default::default()
                };
                let mut rail = episodes::strip(&state, &title, total, Some(0), false, 410.).0;
                let mut tree = Tree::new(rail.as_widget());
                let node = rail.as_widget_mut().layout(
                    &mut tree,
                    &renderer,
                    &Limits::new(Size::ZERO, size),
                );
                let layout = Layout::new(&node);
                let mut geometry = ScrollGeometry {
                    target: Some(Id::new(episodes::STRIP)),
                    ..Default::default()
                };
                rail.as_widget_mut()
                    .operate(&mut tree, layout, &renderer, &mut geometry);
                assert_eq!(geometry.content.width, width);
                for frame in 0..8 {
                    let mut messages = vec![];
                    let mut shell = iced::advanced::Shell::new(&mut messages);
                    rail.as_widget_mut().update(
                        &mut tree,
                        &iced::Event::Window(iced::window::Event::RedrawRequested(
                            iced::time::Instant::now(),
                        )),
                        layout,
                        iced::mouse::Cursor::Unavailable,
                        &renderer,
                        &mut iced::advanced::clipboard::Null,
                        &mut shell,
                        &viewport,
                    );
                    if frame > 1 {
                        assert_eq!(shell.redraw_request(), iced::window::RedrawRequest::Wait);
                        assert!(messages.is_empty());
                    }
                }
            }
        }
    }

    #[test]
    fn cinema_panel_animation_does_not_feed_resize_events_back_into_the_view() {
        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let mut title = Title::new("Аниме".into());
        title.film = false;
        title.episodes = Some(130);
        let mut state = State::default();
        state.rail_motion.target(1., 0.23, false);
        let mut tree = Tree::empty();
        for _ in 0..=15 {
            let moving = state.rail_motion.active();
            state.tick(1. / 60.);
            let size = Size::new(428. + 144. * state.rail_motion.value(), 100.);
            let mut rail = episodes::strip(&state, &title, 130, None, false, size.width).0;
            tree.diff(rail.as_widget());
            let node =
                rail.as_widget_mut()
                    .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, size));
            let mut messages = vec![];
            rail.as_widget_mut().update(
                &mut tree,
                &iced::Event::Window(iced::window::Event::RedrawRequested(
                    iced::time::Instant::now(),
                )),
                Layout::new(&node),
                iced::mouse::Cursor::Unavailable,
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut iced::advanced::Shell::new(&mut messages),
                &iced::Rectangle::with_size(size),
            );
            let offsets = messages
                .iter()
                .filter(|m| matches!(m, Message::Cinema(Action::EpisodeOffset(_))))
                .count();
            assert_eq!(offsets, usize::from(moving && !state.rail_motion.active()));
        }
        assert!(!state.rail_motion.active());
    }

    #[test]
    fn cinema_seasons_scroll_horizontally_to_the_last_clickable_part() {
        for count in [7, 12] {
            check_season_scroll(count);
        }
    }

    fn check_season_scroll(count: u128) {
        let parts: Vec<_> = (1..=count).map(Uuid::from_u128).collect();
        let width = 134.;
        let mut data = Cinema::default();
        for id in &parts {
            let mut title = Title::new("Аниме".into());
            title.id = *id;
            title.name = format!("Сезон {}", id.as_u128());
            data.titles.insert(*id, title);
        }
        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let viewport = iced::Rectangle::with_size(Size::new(width, 38.));
        let mut strip = season_strip(&data, parts[0], &parts);
        let mut tree = Tree::new(strip.as_widget());
        let node = strip.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &Limits::new(Size::ZERO, viewport.size()),
        );
        let layout = Layout::new(&node);
        let mut bounds = ScrollGeometry::default();
        strip
            .as_widget_mut()
            .operate(&mut tree, layout, &renderer, &mut bounds);
        assert_eq!(bounds.viewport.width, width);
        assert_eq!(
            bounds.content.width,
            PART_BUTTON_SIZE * parts.len() as f32 + PART_BUTTON_GAP * (parts.len() - 1) as f32
        );
        assert_eq!(bounds.offset.x, 0.);

        let mut messages = Vec::new();
        let mut dispatch = |strip: &mut Element<'_, Message>, tree: &mut Tree, event, point| {
            strip.as_widget_mut().update(
                tree,
                &iced::Event::Mouse(event),
                layout,
                iced::mouse::Cursor::Available(point),
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut iced::advanced::Shell::new(&mut messages),
                &viewport,
            );
        };
        dispatch(
            &mut strip,
            &mut tree,
            iced::mouse::Event::WheelScrolled {
                delta: iced::mouse::ScrollDelta::Pixels { x: -1000., y: 0. },
            },
            bounds.viewport.center(),
        );
        strip
            .as_widget_mut()
            .operate(&mut tree, layout, &renderer, &mut bounds);
        assert_eq!(
            bounds.offset.x,
            bounds.content.width - bounds.viewport.width
        );
        let last = iced::Point::new(
            bounds.viewport.width - PART_BUTTON_SIZE / 2.,
            bounds.viewport.center_y(),
        );
        for event in [
            iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left),
            iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left),
        ] {
            dispatch(&mut strip, &mut tree, event, last);
        }
        assert!(
            messages.iter().any(
                |m| matches!(m, Message::Cinema(Action::Open(id)) if Some(id) == parts.last())
            )
        );
    }

    #[test]
    fn multiline_description_keeps_paragraphs_on_save_and_discards_cancelled_edits() {
        use text_editor::{Action as Text, Edit};
        let mut shell = Shell::with_demo(true);
        let id = Uuid::from_u128(100);
        let _ = shell.update(msg(Action::Open(id)));
        let _ = shell.update(msg(Action::Edit));
        for action in [
            Text::SelectAll,
            Text::Edit(Edit::Paste("Первая строка".to_owned().into())),
            Text::Edit(Edit::Enter),
            Text::Edit(Edit::Enter),
            Text::Edit(Edit::Paste("Вторая строка".to_owned().into())),
        ] {
            let _ = shell.update(msg(Action::EditDescription(action)));
        }
        let _ = shell.update(msg(Action::Save));
        let expected = "Первая строка\n\nВторая строка";
        assert_eq!(shell.cinema.data.titles[&id].description, expected);
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::EditDescription(Text::Edit(Edit::Insert('!')))));
        let _ = shell.update(msg(Action::Discard));
        assert_eq!(shell.cinema.description_editor.text(), expected);
    }

    #[test]
    fn crossover_picker_limits_results_and_releases_its_draft() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let anchor = Uuid::from_u128(100);
        for i in 0..1200 {
            let mut title = Title::new("Аниме".into());
            title.name = format!("Демонстрационный тайтл {i}");
            shell.cinema.data.catalog.ids.push(title.id);
            shell.cinema.data.titles.insert(title.id, title);
        }
        let baseline = shell.cinema.data.catalog.links.clone();
        for action in [
            Action::Open(anchor),
            Action::Edit,
            Action::Links,
            Action::CrossoverTab,
            Action::CrossoverPicker(true),
            Action::CrossoverQuery("демонстрационный".into()),
        ] {
            let _ = shell.cinema_update(action);
        }
        let picker = shell
            .cinema
            .link_settings
            .as_ref()
            .unwrap()
            .picker
            .as_ref()
            .unwrap();
        assert_eq!(picker.matches.len(), 31); // 30 rows and the overflow indicator
        let target = picker.matches[0].1;
        let _ = shell.cinema_update(Action::AddCrossover(target));
        assert!(
            shell
                .cinema
                .link_settings
                .as_ref()
                .unwrap()
                .picker
                .is_none()
        );
        let owner = shell.cinema.draft_links.find(anchor).unwrap().0.id;
        assert_eq!(shell.cinema.draft_links.related(owner).count(), 1);
        let _ = shell.cinema_update(Action::CrossoverPicker(true));
        let _ = shell.cinema_update(Action::Close);
        assert!(
            shell
                .cinema
                .link_settings
                .as_ref()
                .unwrap()
                .picker
                .is_none()
        );
        let _ = shell.cinema_update(Action::FinishLinks(false));
        assert_eq!(shell.cinema.draft_links, baseline);
        let _ = shell.cinema_update(Action::Discard);
        assert!(shell.cinema.draft_links.is_empty());
        assert_eq!(shell.cinema.data.catalog.links, baseline);
    }

    #[test]
    fn rail_label_reverses_without_jumping_and_respects_reduced_motion() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        shell.reduce = false;
        shell.system_reduce = false;
        let _ = shell.update(msg(Action::Open(Uuid::from_u128(100))));
        let _ = shell.update(msg(Action::HoverRail(true)));
        shell.cinema.tick(0.05);
        let mid = shell.cinema.rail_label.value();
        assert!(mid > 0. && mid < 1.);
        let _ = shell.update(msg(Action::HoverRail(false)));
        assert_eq!(mid, shell.cinema.rail_label.value());
        shell.cinema.tick(0.25);
        assert_eq!(shell.cinema.rail_label.value(), 0.);
        assert!(!shell.cinema.rail_label.active());
        shell.reduce = true;
        let _ = shell.update(msg(Action::HoverRail(true)));
        assert_eq!(shell.cinema.rail_label.value(), 1.);
        shell.cinema.close();
        assert_eq!(shell.cinema.rail_label.value(), 0.);
    }
    #[test]
    fn crossover_animation_stops_after_reversal_and_close() {
        let mut c = State::default();
        for i in 0..100 {
            c.related_motion
                .target(if i % 2 == 0 { 1. } else { 0. }, 0.26, false);
            c.tick(0.02);
        }
        c.tick(0.3);
        assert!(!c.animating());
        assert_eq!(c.related_motion.value(), 0.);
        c.related_motion.target(1., 0.26, false);
        c.close();
        assert!(!c.animating());
    }

    #[test]
    fn cinema_link_editor_commits_only_with_the_card_and_restores_drafts_on_cancel() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let [a1, a2, p1, p2] = [105, 100, 101, 104].map(Uuid::from_u128);
        let data = &mut shell.cinema.data;
        data.catalog.links.add_work(a1, "Аватар", p1);
        data.catalog.links.add_part(p1, "Пави", p2);
        let baseline = data.catalog.links.clone();
        let _ = shell.update(msg(Action::Open(a2)));
        let _ = shell.update(msg(Action::Links));
        assert!(shell.cinema.link_settings.is_none());
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::ShortName("Аанг".into())));
        let _ = shell.update(msg(Action::Links));
        let pavi = shell.cinema.draft_links.find(p1).unwrap().1.id;
        let _ = shell.update(msg(Action::UnlinkWork(pavi)));
        assert_eq!(shell.cinema.draft_links.find(p2).unwrap().0.order, [p1, p2]);
        let _ = shell.update(msg(Action::FinishLinks(false)));
        assert_eq!(
            shell.cinema.draft_links.find(a2).unwrap().0.id,
            shell.cinema.draft_links.find(p1).unwrap().0.id
        );
        assert_eq!(shell.cinema.draft_links.find(a2).unwrap().1.short, "Аанг");
        let _ = shell.update(msg(Action::Links));
        let _ = shell.update(msg(Action::UnlinkPart(p2)));
        let _ = shell.update(msg(Action::FinishLinks(true)));
        assert_eq!(shell.cinema.data.catalog.links, baseline);
        let _ = shell.update(msg(Action::Save));
        assert_eq!(shell.cinema.data.visible_parts(p1), [p1]);
        assert_eq!(shell.cinema.data.visible_parts(p2), [p2]);
        assert_eq!(shell.cinema.data.links().find(a2).unwrap().1.short, "Аанг");
        assert!(shell.cinema.data.titles.contains_key(&p2));
    }

    #[test]
    fn cinema_manual_watch_order_interleaves_groups_and_preserves_them_on_save() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let [a, b, special] = [105, 100, 101].map(Uuid::from_u128);
        let data = &mut shell.cinema.data;
        data.catalog.links = Links::default();
        data.catalog.links.add_part(a, "Сериал", b);
        data.catalog.links.add_work(a, "Сериал", special);
        let original = data.catalog.links.clone();

        let _ = shell.update(msg(Action::Open(b)));
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::Links));
        let _ = shell.update(msg(Action::MoveInOrder(special, true)));
        assert_eq!(shell.cinema.draft_links, original);
        let _ = shell.update(msg(Action::ShowLinkOrder(true)));
        let _ = shell.update(msg(Action::MoveInOrder(a, true)));
        let _ = shell.update(msg(Action::MoveInOrder(special, false)));
        assert_eq!(shell.cinema.draft_links, original);
        let _ = shell.update(msg(Action::MoveInOrder(special, true)));
        assert_eq!(
            shell.cinema.draft_links.find(a).unwrap().0.order,
            [a, special, b]
        );
        let _ = shell.update(msg(Action::FinishLinks(false)));
        assert_eq!(shell.cinema.draft_links, original);

        let _ = shell.update(msg(Action::Links));
        let _ = shell.update(msg(Action::ShowLinkOrder(true)));
        let _ = shell.update(msg(Action::MoveInOrder(special, true)));
        let _ = shell.update(msg(Action::MoveInOrder(a, true)));
        let _ = shell.update(msg(Action::FinishLinks(true)));
        assert!(shell.cinema.dirty);
        assert_eq!(shell.cinema.data.catalog.links, original);
        let _ = shell.update(msg(Action::Save));

        let data = &shell.cinema.data;
        assert_eq!(data.visible_parts(b), [a, b]);
        assert_eq!(data.visible_parts(special), [special]);
        let (_, runs, selected) = chronology_runs(data, b).unwrap();
        assert_eq!(
            runs.iter().map(|(_, id)| *id).collect::<Vec<_>>(),
            [a, special, b]
        );
        assert_eq!(selected, 2);
    }

    #[test]
    fn cinema_chronology_scrolls_vertically_to_work_22() {
        use iced::mouse::{Button, Cursor, Event as Mouse, ScrollDelta};

        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let mut data = Cinema::default();
        let ids: Vec<_> = (1..=22).map(Uuid::from_u128).collect();
        for id in &ids {
            let mut title = Title::new("Аниме".into());
            title.id = *id;
            title.name = format!("Тестовая связь {}", id.as_u128());
            title.film = false;
            data.titles.insert(*id, title);
        }
        data.catalog.ids.clone_from(&ids);
        for &id in &ids[1..] {
            data.catalog
                .links
                .add_work(ids[0], "Длинная хронология", id);
        }
        shell.cinema.data = data;
        let _ = shell.update(msg(Action::Open(ids[0])));

        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        for size in [Size::new(900., 640.), Size::new(1280., 880.)] {
            shell.size = size;
            let viewport = iced::Rectangle::with_size(size);
            let mut viewer = shell.view();
            let mut tree = Tree::new(viewer.as_widget());
            let node =
                viewer
                    .as_widget_mut()
                    .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, size));
            let layout = Layout::new(&node);
            let mut rail = ScrollGeometry {
                target: Some(Id::new("cinema-card-links")),
                ..ScrollGeometry::default()
            };
            viewer
                .as_widget_mut()
                .operate(&mut tree, layout, &renderer, &mut rail);
            assert_eq!(rail.viewport.width - rail.content.width, 14.);
            assert!(rail.content.height >= 22. * PART_BUTTON_SIZE);
            let limit = rail.content.height - rail.viewport.height;
            assert!(limit > 0.);

            let mut messages = Vec::new();
            let mut dispatch =
                |viewer: &mut Element<'_, Message>, tree: &mut Tree, event, point| {
                    viewer.as_widget_mut().update(
                        tree,
                        &iced::Event::Mouse(event),
                        layout,
                        Cursor::Available(point),
                        &renderer,
                        &mut iced::advanced::clipboard::Null,
                        &mut iced::advanced::Shell::new(&mut messages),
                        &viewport,
                    );
                };
            dispatch(
                &mut viewer,
                &mut tree,
                Mouse::WheelScrolled {
                    delta: ScrollDelta::Pixels { x: 0., y: -10000. },
                },
                rail.viewport.center(),
            );
            viewer
                .as_widget_mut()
                .operate(&mut tree, layout, &renderer, &mut rail);
            assert!(
                (rail.offset.y - limit).abs() <= 1.,
                "window {size:?}, viewport {:?}, content {:?}, offset {:?}, expected {limit}",
                rail.viewport,
                rail.content,
                rail.offset,
            );

            let last = iced::Point::new(
                rail.viewport.center_x(),
                rail.viewport.y + rail.viewport.height - PART_BUTTON_SIZE / 2.,
            );
            dispatch(
                &mut viewer,
                &mut tree,
                Mouse::ButtonPressed(Button::Left),
                last,
            );
            dispatch(
                &mut viewer,
                &mut tree,
                Mouse::ButtonReleased(Button::Left),
                last,
            );
            let [action] = messages.as_slice() else {
                panic!("Expected exactly one click, got {messages:?}");
            };
            let action = match action {
                Message::PressResponse(_, message) => message.as_ref(),
                direct => direct,
            };
            assert!(matches!(action, Message::Cinema(Action::Open(id)) if *id == ids[21]));
        }
    }

    #[test]
    fn cinema_virtualizes_a_1200_title_grid_with_equal_scroll_extent() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        shell.size = Size::new(1280., 880.);
        shell.cinema.data = Cinema::default();
        for index in 0..1200 {
            let mut title = Title::new("Аниме".into());
            title.name = format!("Тайтл {index:04}");
            shell.cinema.data.catalog.ids.push(title.id);
            shell.cinema.data.titles.insert(title.id, title);
        }
        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let layout_height = |shell: &Shell| {
            let mut view = shell.view();
            let mut tree = Tree::new(view.as_widget());
            let layout = view.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &Limits::new(Size::ZERO, shell.size),
            );
            let mut geometry = ScrollGeometry {
                target: Some(Id::new("cinema-list")),
                ..Default::default()
            };
            view.as_widget_mut()
                .operate(&mut tree, Layout::new(&layout), &renderer, &mut geometry);
            (geometry.content.height, geometry.viewport.height)
        };
        for mode in ViewMode::ALL {
            shell.cinema_view = mode;
            let _ = shell.reset_cinema_view();
            let (columns, gap) = mode.grid(
                shell.size.width - shell.catalog_padding(tokens::PAGE_PADDING).x(),
                tokens::GAP,
            );
            let (stride, row_gap) = match mode {
                ViewMode::Cards => (
                    shell.cinema_tile_height() + tokens::SECTION_GAP,
                    tokens::SECTION_GAP,
                ),
                ViewMode::Compact => (118. + gap, gap),
                ViewMode::List => (76., 0.),
            };
            let rows = 1200_usize.div_ceil(columns);
            let first = crate::ui::virtual_rows::visible(rows, 0., 0., shell.size.height, stride);
            assert!((first.end - first.start) * columns < 50);
            let opened = std::time::Instant::now();
            let (height, viewport) = layout_height(&shell);
            let open_time = opened.elapsed();

            let header = height - tokens::PAGE_PADDING - (rows as f32 * stride - row_gap);
            assert!(
                (0.0..shell.size.height).contains(&header),
                "{mode:?}: {header}"
            );
            let last =
                crate::ui::virtual_rows::visible(rows, header, height - viewport, viewport, stride);
            assert_eq!(last.end, rows);
            assert!((last.end - last.start) * columns < 50 && last.start > first.end);
            let _ = shell.update(msg(Action::ListScrolled(height - viewport, header)));
            assert_eq!(layout_height(&shell), (height, viewport));
            if std::env::var_os("DREAMLIST_SCROLL_TIMING").is_some() {
                let mut times = Vec::new();
                for i in 0..240 {
                    let start = std::time::Instant::now();
                    let _ = shell.update(msg(Action::ListScrolled(
                        (height - viewport) * i as f32 / 239.,
                        header,
                    )));
                    std::hint::black_box(layout_height(&shell));
                    times.push(start.elapsed());
                }
                times.sort();
                eprintln!(
                    "1200 titles: first layout {open_time:?}, scroll p50 {:?}, p95 {:?}",
                    times[120], times[228]
                );
            }
        }
    }

    #[test]
    fn cinema_view_reserves_scrollbar_space_only_for_overflowing_content() {
        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let measure = |shell: &Shell| {
            let mut viewer = shell.view();
            let mut tree = Tree::new(viewer.as_widget());
            let node = viewer.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &Limits::new(Size::ZERO, shell.size),
            );
            let mut geometry = ScrollGeometry {
                target: Some(Id::new("cinema-card-fields")),
                ..ScrollGeometry::default()
            };
            viewer
                .as_widget_mut()
                .operate(&mut tree, Layout::new(&node), &renderer, &mut geometry);
            geometry
        };
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        for size in [Size::new(900., 640.), Size::new(1280., 880.)] {
            shell.size = size;
            for id in [100, 101].map(Uuid::from_u128) {
                shell.cinema.data.titles.get_mut(&id).unwrap().description =
                    "Короткое описание.".into();
                shell.cinema.show(id);
                let short = measure(&shell);
                assert!(short.viewport.width > 0.);
                assert!(short.content.height <= short.viewport.height);
                assert_eq!(short.viewport.width, short.content.width);

                shell.cinema.data.titles.get_mut(&id).unwrap().description =
                    "Длинное описание тайтла. ".repeat(80);
                shell.cinema.show(id);
                let long = measure(&shell);
                assert!(long.content.height > long.viewport.height);
                assert_eq!(long.viewport.width - long.content.width, 6. + 8.);
            }
        }
    }

    #[test]
    #[ignore = "render the configured library with the application widgets"]
    fn render_cinema_chronology_library() {
        use super::super::visual_tests::render;
        let Some(path) = std::env::var_os("DREAMLIST_CHRONOLOGY_LIBRARY") else {
            return;
        };
        let settings = tempfile::tempdir().unwrap();
        let root = std::path::Path::new(&path);
        if let Some(offer) = crate::storage::compatibility::recovery_offer(root).unwrap() {
            let mut shell = Shell::with_demo(false);
            shell.size = Size::new(1280., 880.);
            let _ = shell.update(Message::LibraryOpened(Ok(
                super::super::super::session::LibraryOpen::Restore(offer),
            )));
            render(&shell, "cinema-chronology-recovery");
            return;
        }
        let session =
            super::super::super::session::Session::connect(settings.path(), root, false, true)
                .unwrap();
        let session = if std::env::var_os("DREAMLIST_HOME_SCREENSHOT").is_some() {
            Session::finish_scan(session).unwrap()
        } else {
            session
        };
        let mut shell = Shell::with_demo(false);
        let _ = shell.update(Message::Connected(Ok(session)));
        shell.size = Size::new(1280., 880.);
        if std::env::var_os("DREAMLIST_HOME_SCREENSHOT").is_some() {
            shell.nav.page = Page::Home;
            let card = shell
                .cards
                .iter()
                .filter(|card| card.manifest.title.is_some() && !card.manifest.media.is_empty())
                .max_by_key(|card| card.description.plain_preview(160).len())
                .unwrap();
            let id = card.manifest.id;
            let item = card
                .manifest
                .media
                .iter()
                .find(|item| Some(item.id) == card.manifest.cover)
                .unwrap_or(&card.manifest.media[0]);
            let LoadState::Ready(session) = &shell.loader.state else {
                unreachable!()
            };
            let cover = super::super::super::media_state::stored_poster(
                &session.path,
                &session.library,
                id,
                item,
            )
            .unwrap();
            shell.covers.insert(id, cover);
            shell.featured = Some(id);
            render(&shell, "home-library-layout");
            shell.size = Size::new(900., 640.);
            render(&shell, "home-library-layout");
            return;
        }
        shell.nav.page = Page::Cinema;
        if shell.cinema.data.needs_link_upgrade() {
            render(&shell, "cinema-chronology-migration");
            return;
        }
        let target = shell
            .cinema
            .data
            .titles
            .values()
            .find(|title| title.name.contains("Аанге — книга 2"))
            .unwrap()
            .id;
        let _ = shell.update(msg(Action::Query("Легенда об Аанге".into())));
        let _ = shell.update(msg(Action::Sort(CinemaSort::Premiere)));
        if std::env::var_os("DREAMLIST_LONG_DESCRIPTION_SCREENSHOT").is_some() {
            shell.cinema.data.titles.get_mut(&target).unwrap().description = concat!(
                "Аанг и его друзья продолжают путешествие по Царству Земли. Чтобы овладеть новой стихией, ",
                "Аангу предстоит найти учителя, который научит его стоять на своём и чувствовать землю под ногами. ",
                "На пути друзья встречают Тоф, которая соглашается стать его наставницей и отправиться с ними.\n\n",
                "Вместе они добираются до Ба-Синг-Се. За стенами огромного города друзья пытаются предупредить ",
                "его жителей о войне и найти пропавшего Аппу. Но у города свои правила, а ответы оказываются ",
                "не там, где их искали. Каждому из героев приходится решить, кому можно доверять.\n\n",
                "Пока Аанг учится управлять землёй, Зуко и Айро пытаются начать новую жизнь. Их пути пересекаются ",
                "в самый неожиданный момент. Встреча заставляет героев вспомнить решения, которые привели их ",
                "в город, и выбрать, куда идти дальше."
            ).into();
            let _ = shell.update(msg(Action::Open(target)));
            render(&shell, "cinema-view-scrollbar-gap");
            return;
        }
        render(&shell, "cinema-chronology-list");
        let _ = shell.update(msg(Action::Open(target)));
        render(&shell, "cinema-chronology-view");
        let _ = shell.update(msg(Action::Edit));
        render(&shell, "cinema-chronology-edit");
        let _ = shell.update(msg(Action::Links));
        let (chronology, work) = shell.cinema.draft_links.find(target).unwrap();
        let work = work.id;
        let korra = chronology
            .works
            .iter()
            .find(|work| work.short == "Корра")
            .map(|work| work.id);
        if let Some(korra) = korra {
            let _ = shell.update(msg(Action::ExpandWork(korra)));
        }
        render(&shell, "cinema-chronology-settings");
        let _ = shell.update(msg(Action::UnlinkWork(work)));
        render(&shell, "cinema-chronology-independent");
        let _ = shell.update(msg(Action::FinishLinks(false)));
        let _ = shell.update(msg(Action::Close));
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Settings)));
        let _ = shell.update(Message::SettingsFrame(shell.settings_capture, None));
        render(&shell, "cinema-chronology-version");
    }

    #[test]
    fn dirty_title_requires_confirmation_and_reports_trash_and_restore() {
        let mut shell = Shell::with_demo(true);
        let id = shell.cinema.data.catalog.ids[0];
        let _ = shell.cinema_update(Action::Open(id));
        let _ = shell.cinema_update(Action::Edit);
        let request = Uuid::new_v4();
        shell.cinema.cover_request = Some(CoverRequest::Loading(request));
        let _ = shell.cinema_update(Action::CoverPrepared(
            request,
            Ok(DraftCover {
                bytes: Bytes::new(),
                preview: Shell::default_poster(id),
            }),
        ));
        assert!(shell.cinema.dirty && shell.cinema.draft_cover.is_some());
        let _ = shell.cinema_update(Action::Trash(id, true));
        assert!(!shell.cinema.data.catalog.trash.contains(&id));
        let _ = shell.cinema_update(Action::RequestTrash(id));
        assert_eq!(shell.cinema.trash_confirmation, Some(id));
        let _ = shell.cinema_update(Action::CancelTrash);
        assert!(shell.cinema.dirty && shell.cinema.draft_cover.is_some());
        let _ = shell.cinema_update(Action::RequestTrash(id));
        let _ = shell.cinema_update(Action::Trash(id, true));
        assert!(shell.cinema.data.catalog.trash.contains(&id));
        assert!(shell.cinema.current.is_none());
        assert!(
            matches!(&shell.activity_notice, Some((message, false, _)) if message.contains("находится в корзине"))
        );
        let _ = shell.cinema_update(Action::Trash(id, false));
        assert!(!shell.cinema.data.catalog.trash.contains(&id));
        assert!(
            matches!(&shell.activity_notice, Some((message, false, _)) if message.contains("восстановлен"))
        );
    }

    #[test]
    fn cinema_search_combines_chronology_name_with_exact_rating_comparisons() {
        let mut shell = Shell::with_demo(true);
        let [first, second] = [100, 101].map(Uuid::from_u128);
        let data = &mut shell.cinema.data;
        data.catalog.links = Links::default();
        data.catalog
            .links
            .add_work(first, "Скрытая хронология", second);
        data.titles.get_mut(&first).unwrap().ratings = [8, 4, 0, 0, 0];
        data.titles.get_mut(&second).unwrap().ratings = [7, 0, 0, 0, 0];
        let _ = shell.update(msg(Action::Query("СКРЫТАЯ ХРОНОЛОГИЯ".into())));
        assert_eq!(shell.cinema.sorted_ids().len(), 2);
        let _ = shell.update(msg(Action::RatingQuery("8,5".into())));
        assert_eq!(shell.cinema.sorted_ids(), &[first]);
        let _ = shell.update(msg(Action::RatingOperator(RatingOperator::Less)));
        assert_eq!(shell.cinema.sorted_ids(), &[second]);
        let _ = shell.update(msg(Action::RatingOperator(RatingOperator::LessOrEqual)));
        assert_eq!(shell.cinema.sorted_ids(), &[first, second]);
        assert!(
            shell
                .cinema
                .exchange_conditions()
                .contains(&"Оценка ≤ 8,5".to_owned())
        );
        let _ = shell.update(msg(Action::RatingOperator(RatingOperator::GreaterOrEqual)));
        assert_eq!(shell.cinema.sorted_ids(), &[first]);
        let _ = shell.update(msg(Action::RatingOperator(RatingOperator::Greater)));
        assert!(shell.cinema.sorted_ids().is_empty());
        let _ = shell.update(msg(Action::RatingQuery("7".into())));
        assert_eq!(shell.cinema.sorted_ids(), &[first]);
        let _ = shell.update(msg(Action::RatingOperator(RatingOperator::GreaterOrEqual)));
        assert_eq!(shell.cinema.sorted_ids(), &[first, second]);
        let _ = shell.update(msg(Action::RatingOperator(RatingOperator::LessOrEqual)));
        assert_eq!(shell.cinema.sorted_ids(), &[second]);
        let _ = shell.update(msg(Action::ResetFilters));
        assert!(shell.cinema.sorted_ids().len() > 2);
    }

    #[test]
    #[ignore = "render recommendation titles and both bottom labels"]
    fn render_home_suggestion_titles() {
        let mut shell = Shell::with_demo(true);
        shell.size = Shell::MIN_WINDOW_SIZE;
        let ids: Vec<_> = shell.cinema_suggestions().map(|(t, _)| t.id).collect();
        assert_eq!(ids.len(), 2);
        for (id, name) in ids.iter().zip([
            "Волшебник ледяного клинка правит миром 2",
            "Разгадывание тайн после ужина",
        ]) {
            shell.cinema.data.titles.get_mut(id).unwrap().name = name.into();
        }
        for long in [false, true] {
            if long {
                shell.cinema.data.titles.get_mut(&ids[0]).unwrap().name =
                    "Очень длинное название ".repeat(8);
            }
            let bounds = super::super::visual_tests::render(
                &shell,
                if long {
                    "home-title-long"
                } else {
                    "home-titles"
                },
            )
            .0;
            let progress = bounds["home-watching-progress"];
            let date = bounds["home-planned-date"];
            assert_eq!(progress.y, date.y);
            let group = bounds["home-recommendations"];
            assert!((group.y + group.height - progress.y - progress.height - 8.).abs() < 1.);
            assert_eq!(
                shell.cinema.home_captions[0].borrow().shortened.is_some(),
                long
            );
        }
    }

    #[test]
    fn home_metrics_follow_replaced_catalog_and_reuse_selection() {
        let mut shell = Shell::with_demo(true);
        drop(shell.cinema_summary());
        let first: Vec<_> = shell.cinema_suggestions().map(|(t, _)| t.id).collect();
        assert!(!first.is_empty());
        assert_eq!(
            first,
            shell
                .cinema_suggestions()
                .map(|(t, _)| t.id)
                .collect::<Vec<_>>()
        );
        shell.refresh_cinema_suggestions();
        assert!(shell.cinema.home_choices.get().is_none());
        assert!(shell.cinema.home_counts.get().is_some());
        shell.cinema.replace_data(Cinema::default());
        assert!(shell.cinema.home_counts.get().is_none());
        assert!(shell.cinema_suggestions().next().is_none());
        drop(shell.cinema_summary());
        assert_eq!(shell.cinema.home_counts.get(), Some(&[0; 5]));
    }

    #[test]
    fn cached_cinema_results_follow_persisted_edits_trash_and_catalog_changes() {
        let mut shell = Shell::with_demo(true);
        let id = Uuid::from_u128(100);
        let original_category = shell.cinema.data.titles[&id].category.clone();
        let original_count = shell.cinema.category_counts()[&original_category];
        let _ = shell.update(msg(Action::Query("cache-regression".into())));
        assert!(shell.cinema.sorted_ids().is_empty());

        let mut data = shell.cinema.data.clone();
        data.titles.get_mut(&id).unwrap().name = "Cache-regression".into();
        let _ = shell.update(msg(Action::Saved(Ok(Box::new(data.clone())))));
        assert_eq!(shell.cinema.sorted_ids(), &[id]);

        data.catalog.trash.push(id);
        let _ = shell.update(msg(Action::Saved(Ok(Box::new(data.clone())))));
        assert!(shell.cinema.sorted_ids().is_empty());
        assert_eq!(
            shell
                .cinema
                .category_counts()
                .get(&original_category)
                .copied()
                .unwrap_or_default(),
            original_count - 1
        );
        data.catalog.trash.clear();
        let _ = shell.update(msg(Action::Saved(Ok(Box::new(data.clone())))));
        assert_eq!(shell.cinema.sorted_ids(), &[id]);

        let category = "Новая коллекция".to_owned();
        let _ = shell.update(msg(Action::Category(Some(category.clone()))));
        assert!(shell.cinema.sorted_ids().is_empty());
        data.catalog.categories.push(category.clone());
        data.titles.get_mut(&id).unwrap().category = category.clone();
        shell.apply_cinema_catalog(CatalogUpdate {
            data: Box::new(data),
            selection: None,
            category: Some(category),
        });
        assert_eq!(shell.cinema.sorted_ids(), &[id]);
        assert_eq!(shell.cinema.category_counts()["Новая коллекция"], 1);
    }

    #[test]
    fn cinema_sort_defaults_to_recent_changes_and_reverses_without_promoting_missing_values() {
        let mut shell = Shell::with_demo(true);
        let ids = |shell: &Shell| {
            shell
                .cinema
                .sorted_ids()
                .iter()
                .map(|id| id.as_u128())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&shell), [100, 101, 102, 103, 104, 105, 106]);
        let _ = shell.update(msg(Action::ReverseSort));
        assert_eq!(ids(&shell), [106, 105, 104, 103, 102, 101, 100]);

        shell
            .cinema
            .data
            .titles
            .get_mut(&Uuid::from_u128(104))
            .unwrap()
            .premiere
            .clear();
        let _ = shell.update(msg(Action::Sort(CinemaSort::Premiere)));
        assert_eq!(ids(&shell), [103, 106, 100, 101, 105, 102, 104]);
        let _ = shell.update(msg(Action::ReverseSort));
        assert_eq!(ids(&shell), [102, 105, 101, 100, 106, 103, 104]);

        let _ = shell.update(msg(Action::Sort(CinemaSort::Rating)));
        assert_eq!(ids(&shell)[0], 100);
        assert_eq!(ids(&shell)[5..], [103, 106]);
        let _ = shell.update(msg(Action::ReverseSort));
        assert_eq!(ids(&shell)[0], 102);
        assert_eq!(ids(&shell)[5..], [103, 106]);

        let _ = shell.update(msg(Action::Sort(CinemaSort::Title)));
        assert_eq!(ids(&shell)[0], 101);
        let _ = shell.update(msg(Action::Filter(Some(WATCHED))));
        assert_eq!(ids(&shell), [101, 105]);
        let _ = shell.update(msg(Action::ResetFilters));
        assert_eq!(shell.cinema.sort, CinemaSort::Title);
        assert_eq!(ids(&shell).len(), 7);
    }

    #[test]
    fn announcement_bookmark_keeps_intent_and_only_blocks_its_own_start() {
        let mut t = Title::new("Сериалы".into());
        t.film = false;
        t.episodes = Some(12);
        t.upcoming = true;
        let mut filter = StatusFilter::default();
        for status in [3, 4, PLANNED] {
            t.set_viewing_status(status);
            filter.select(Some(status));
            assert!(filter.matches(&t, true));
            assert!(t.upcoming);
            assert!(!t.can_start_watching());
        }
        t.upcoming = false;
        assert!(filter.matches(&t, true));
        assert!(t.can_start_watching());
        t.upcoming = true;
        assert!(t.toggle_episode(1));
        assert!(!t.upcoming);
        assert_eq!(t.status, WATCHING);
        t.upcoming = true;
        t.set_series_progress(2, Some(12));
        assert!(!t.upcoming);
        for status in [WATCHING, WATCHED] {
            t.upcoming = true;
            t.set_viewing_status(status);
            assert!(!t.upcoming);
        }
    }

    #[test]
    fn filtering_announcements_keeps_released_parts_when_upcoming_titles_are_excluded() {
        let mut shell = Shell::with_demo(true);
        let a = Uuid::from_u128(100);
        let b = Uuid::from_u128(101);
        shell.cinema.data.join(a, b);
        shell.cinema.data.titles.get_mut(&b).unwrap().upcoming = true;
        let ids = |s: &Shell| s.cinema.filtered_titles().map(|t| t.id).collect::<Vec<_>>();
        let _ = shell.update(msg(Action::Announcement(1, Some(true))));
        assert!(ids(&shell).contains(&a) && ids(&shell).contains(&b));
        let _ = shell.update(msg(Action::StatusExclusion(true)));
        let _ = shell.update(msg(Action::Announcement(1, Some(false))));
        assert!(!ids(&shell).contains(&a) && !ids(&shell).contains(&b));
        let _ = shell.update(msg(Action::Announcement(1, None)));
        let _ = shell.update(msg(Action::Announcement(0, Some(false))));
        shell.cinema.data.titles.get_mut(&a).unwrap().upcoming = false;
        assert!(ids(&shell).contains(&a) && !ids(&shell).contains(&b));
        let _ = shell.update(msg(Action::ResetFilters));
        assert_eq!(ids(&shell).len(), 7);
    }

    #[test]
    fn cinema_filters_overlap_year_and_independent_announcements() {
        let mut shell = Shell::with_demo(true);
        let a = Uuid::from_u128(100);
        let b = Uuid::from_u128(101);
        shell.cinema.data.join(a, b);
        let t = shell.cinema.data.titles.get_mut(&a).unwrap();
        t.film = false;
        t.premiere = "2023-12-31".into();
        t.end = "2025".into();
        t.status = WATCHED;
        t.upcoming = false;
        shell.cinema.data.titles.get_mut(&b).unwrap().upcoming = true;
        let has = |s: &Shell| s.cinema.filtered_titles().any(|t| t.id == a);
        for action in [
            Action::Filter(Some(WATCHED)),
            Action::Announcement(1, Some(true)),
            Action::Announcement(0, Some(false)),
        ] {
            let _ = shell.update(msg(action));
        }
        for y in 2022..=2026 {
            let _ = shell.update(msg(Action::Year(Some(y))));
            assert_eq!(has(&shell), (2023..=2025).contains(&y));
        }
        let _ = shell.update(msg(Action::Year(None)));
        assert!(has(&shell));
        let _ = shell.update(msg(Action::Announcement(0, Some(true))));
        assert!(!has(&shell));
        let _ = shell.update(msg(Action::ResetFilters));
        assert!(has(&shell));
        assert!(!shell.cinema.filter.has_selection());
    }

    #[test]
    fn inactive_filter_options_preserve_grid_and_scroll() {
        let mut shell = Shell::with_demo(true);
        shell.cinema.list_offset = 123.;
        let before = shell.cinema.grid_transition_key();
        let _ = shell.cinema.sorted_ids();
        for a in [
            Action::MultiStatus(true),
            Action::StatusExclusion(true),
            Action::WholeSeries(true),
            Action::FilterCover(None),
            Action::RatingOperator(RatingOperator::Greater),
        ] {
            let _ = shell.update(msg(a));
            assert_eq!(shell.cinema.grid_transition_key(), before);
            assert_eq!(shell.cinema.list_offset, 123.);
            assert!(shell.cinema.ordered_ids.get().is_some());
        }
        let _ = shell.update(msg(Action::Filter(Some(WATCHED))));
        assert_ne!(shell.cinema.grid_transition_key(), before);
        assert_eq!(shell.cinema.list_offset, 0.);
    }
    #[test]
    fn atlas_keyboard_routes_to_visible_controls_only() {
        use atlas::Command as Cmd;
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        shell.focus = Some(Focus::New);
        let _ = shell.update(msg(Action::Atlas(Cmd::Directory)));
        assert_eq!(shell.focus, Some(Focus::Cinema));
        assert!(!shell.targets().contains(&Focus::New));
        assert!(shell.targets().contains(&Focus::Search));
        shell.focus = Some(Focus::New);
        let _ = shell.activate();
        let _ = shell.update(msg(Action::New));
        let _ = shell.update(msg(Action::ToggleFilters));
        assert!(!shell.cinema_present());
        assert!(!shell.cinema.filters_open);
        let id = Uuid::from_u128(100);
        let _ = shell.update(msg(Action::Atlas(Cmd::Enter(id))));
        assert!(shell.browsing_universes());
        assert!(!shell.targets().contains(&Focus::Search));
        let _ = shell.update(Message::Dismiss);
        assert!(shell.atlas_directory());
        let _ = shell.update(Message::Dismiss);
        assert!(!shell.browsing_universes());
        assert!(shell.targets().contains(&Focus::New));
    }

    #[test]
    fn atlas_membership_is_only_available_in_settings_and_supports_save_shortcut() {
        use atlas::Command as Cmd;
        use iced::keyboard::{Key, Location, Modifiers, key};
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let id = Uuid::from_u128(100);
        let _ = shell.update(msg(Action::Open(id)));
        let key = shell.cinema.universe_of(id).unwrap().key;
        for cmd in [Cmd::Configure(key), Cmd::Chronologies, Cmd::Membership(id)] {
            let _ = shell.update(msg(Action::Atlas(cmd)));
            assert!(!shell.atlas_popup());
            assert_eq!(shell.cinema.current, Some(id));
        }
        let _ = shell.update(msg(Action::Atlas(Cmd::Enter(id))));
        for cmd in [Cmd::Configure(key), Cmd::Chronologies, Cmd::Membership(id)] {
            let _ = shell.update(msg(Action::Atlas(cmd)));
        }
        assert!(shell.atlas_popup());
        let _ = shell.update(Message::Dismiss);
        assert!(!shell.atlas_popup());
        for cmd in [
            Cmd::Configure(key),
            Cmd::Rename("Космос".into()),
            Cmd::Chronologies,
            Cmd::Membership(id),
        ] {
            let _ = shell.update(msg(Action::Atlas(cmd)));
        }
        let s = Key::Character("s".into());
        let _ = shell.update(Message::Key(iced::keyboard::Event::KeyPressed {
            key: s.clone(),
            modified_key: s,
            physical_key: key::Physical::Code(key::Code::KeyS),
            location: Location::Standard,
            modifiers: Modifiers::COMMAND,
            text: None,
            repeat: false,
        }));
        assert!(!shell.atlas_popup());
        assert_eq!(shell.cinema.universe_of(id).unwrap().name, "Космос");
    }

    #[test]
    fn keyboard_filter_targets_follow_visible_controls() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let status = Focus::CinemaSection(FilterSection::Status);
        assert!(!shell.targets().contains(&status));
        let _ = shell.update(msg(Action::ToggleFilters));
        let activate = |shell: &mut Shell, target| {
            assert!(shell.targets().contains(&target), "{target:?}");
            shell.focus = Some(target);
            let _ = shell.activate();
        };
        activate(&mut shell, status);
        activate(&mut shell, Focus::StatusMulti);
        assert!(shell.cinema.filter.selection().multi);
        activate(&mut shell, Focus::StatusChoice(PLANNED));
        assert!(shell.cinema.filter.selected(PLANNED));
        assert!(!shell.targets().contains(&Focus::WholeSeries));
        activate(&mut shell, Focus::StatusMode);
        assert!(shell.cinema.filter.excluding);
        activate(&mut shell, Focus::WholeSeries);
        assert!(shell.cinema.filter.whole_series);
        let _ = shell.update(msg(Action::Section(FilterSection::Rating)));
        assert!(!shell.targets().contains(&Focus::WholeSeries));
        assert_eq!(
            shell.focus,
            Some(Focus::CinemaSection(FilterSection::Rating))
        );
        let _ = shell.update(msg(Action::WholeSeries(false)));
        assert_eq!(
            shell.focus,
            Some(Focus::CinemaSection(FilterSection::Rating))
        );
        let _ = shell.activate();
        assert_eq!(shell.cinema.section, FilterSection::Rating);
        assert!(!shell.targets().contains(&Focus::StatusMulti));
        for value in COVER_OPTIONS {
            activate(&mut shell, Focus::CinemaCover(value));
            assert_eq!(shell.cinema.filter.cover, value);
        }
        for op in RatingOperator::ALL {
            activate(&mut shell, Focus::CinemaRating(op));
            assert_eq!(shell.cinema.rating_operator, op);
        }
        assert!(shell.targets().contains(&Focus::RatingInput));
        let _ = shell.update(msg(Action::RatingQuery("8,5".into())));
        assert_eq!(shell.focus, Some(Focus::RatingInput));
        let _ = shell.update(msg(Action::ToggleFilters));
        assert!(!shell.targets().contains(&Focus::CinemaCover(None)));
        assert!(!shell.targets().contains(&Focus::RatingInput));
        assert_eq!(shell.focus, Some(Focus::Filters));
        let _ = shell.activate();
        assert!(shell.cinema.filters_open);
        let _ = shell.update(msg(Action::ResetFilters));
        assert_eq!(shell.focus, Some(Focus::FilterReset));
    }

    #[test]
    fn status_modes_keep_independent_selections_and_latest_choice() {
        let mut shell = Shell::with_demo(true);
        let mut apply = |a| {
            let _ = shell.update(msg(a));
        };
        apply(Action::Filter(Some(PLANNED)));
        apply(Action::Sort(CinemaSort::Priority));
        apply(Action::MultiStatus(true));
        apply(Action::Filter(Some(WATCHED)));
        assert_eq!(shell.cinema.filtered_titles().count(), 4);
        assert_eq!(shell.cinema.sort, CinemaSort::Updated);
        let _ = shell.update(msg(Action::Filter(Some(WATCHED))));
        assert!(shell.cinema.planned_only());
        let _ = shell.update(msg(Action::Filter(Some(WATCHING))));
        let _ = shell.update(msg(Action::StatusExclusion(true)));
        assert!(shell.cinema.filter.selection().multi);
        for i in [WATCHED, PLANNED] {
            let _ = shell.update(msg(Action::Filter(Some(i))));
        }
        let _ = shell.update(msg(Action::MultiStatus(false)));
        assert_eq!(shell.cinema.filter.selection().items, [PLANNED]);
        let _ = shell.update(msg(Action::Filter(Some(WATCHED))));
        assert_eq!(shell.cinema.filter.selection().items, [WATCHED]);
        let _ = shell.update(msg(Action::StatusExclusion(false)));
        assert_eq!(shell.cinema.filter.selection().items, [PLANNED, WATCHING]);
        let _ = shell.update(msg(Action::MultiStatus(false)));
        assert_eq!(shell.cinema.filter.selection().items, [WATCHING]);
        let _ = shell.update(msg(Action::Filter(Some(WATCHING))));
        assert_eq!(shell.cinema.filtered_titles().count(), 7);
    }
    #[test]
    fn cinema_excludes_entire_work_before_filtering_by_cover() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let [first, second, special] = [105, 100, 101].map(Uuid::from_u128);
        let data = &mut shell.cinema.data;
        data.catalog.links = Links::default();
        assert!(data.catalog.links.add_part(first, "Сериал", second));
        assert!(data.catalog.links.add_work(first, "Сериал", special));
        let root = tempfile::tempdir().unwrap();
        for id in [first, special] {
            let t = data.titles.get_mut(&id).unwrap();
            t.cover = true;
            t.status = WATCHED;
            let dir = root.path().join(format!("titles/{id}"));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("cover.png"),
                include_bytes!("../../../assets/cinema/backgrounds/city.png"),
            )
            .unwrap();
        }
        let t = data.titles.get_mut(&second).unwrap();
        t.cover = true; // missing file
        t.status = PLANNED;
        data.preview_covers(root.path());
        let visible = |s: &Shell, id| s.cinema.sorted_ids().contains(&id);
        let _ = shell.update(msg(Action::FilterCover(Some(false))));
        assert!(visible(&shell, second) && !visible(&shell, first));
        let _ = shell.update(msg(Action::FilterCover(Some(true))));
        let _ = shell.update(msg(Action::StatusExclusion(true)));
        let _ = shell.update(msg(Action::Filter(Some(WATCHING))));
        let _ = shell.update(msg(Action::Filter(Some(PLANNED))));
        assert!(visible(&shell, first) && !visible(&shell, second));
        let _ = shell.update(msg(Action::WholeSeries(true)));
        assert!(!visible(&shell, first) && visible(&shell, special));
        let _ = shell.update(msg(Action::Query("Первый сигнал".into())));
        assert!(!visible(&shell, first));
        let mut trashed = shell.cinema.data.clone();
        trashed.catalog.trash.push(second);
        let original = shell.cinema.data.clone();
        shell.cinema.replace_data(trashed);
        assert!(visible(&shell, first));
        shell.cinema.replace_data(original);
        assert!(!visible(&shell, first));
        let _ = shell.update(msg(Action::StatusExclusion(false)));
        assert!(visible(&shell, first) && !visible(&shell, second));
        let _ = shell.update(msg(Action::ResetFilters));
        assert!(visible(&shell, first) && visible(&shell, second));
        assert!(!shell.cinema.filter.whole_series);
        assert_eq!(shell.cinema.filter.cover, None);
    }

    #[test]
    fn cinema_excludes_multiple_statuses_and_combines_with_the_other_filters() {
        let mut shell = Shell::with_demo(true);
        let statuses = |shell: &Shell| {
            let mut statuses: Vec<_> = shell.cinema.filtered_titles().map(|t| t.status).collect();
            statuses.sort_unstable();
            statuses
        };

        let _ = shell.update(msg(Action::Filter(Some(WATCHED))));
        assert_eq!(statuses(&shell), [WATCHED, WATCHED]);
        let _ = shell.update(msg(Action::StatusExclusion(true)));
        let _ = shell.update(msg(Action::Filter(Some(WATCHED))));
        let _ = shell.update(msg(Action::Filter(Some(PLANNED))));
        assert_eq!(statuses(&shell), [1, 3, 4]);

        let _ = shell.update(msg(Action::StatusExclusion(false)));
        assert_eq!(statuses(&shell), [WATCHED, WATCHED]);
        let _ = shell.update(msg(Action::StatusExclusion(true)));
        assert_eq!(statuses(&shell), [1, 3, 4]);

        let first = Uuid::from_u128(100);
        shell.cinema.data.titles.get_mut(&first).unwrap().downloaded = true;
        let _ = shell.update(msg(Action::FilterDownloaded(true)));
        let _ = shell.update(msg(Action::Category(Some("Аниме".into()))));
        let _ = shell.update(msg(Action::Query("орбита".into())));
        assert_eq!(
            shell
                .cinema
                .filtered_titles()
                .map(|t| t.id)
                .collect::<Vec<_>>(),
            [first]
        );

        let _ = shell.update(msg(Action::ResetFilters));
        let _ = shell.update(msg(Action::Category(None)));
        assert!(!shell.cinema.filter.excluding);
        assert!(!shell.cinema.filter.has_selection());
        assert_eq!(statuses(&shell).len(), 7);
    }

    #[test]
    fn status_menu_only_offers_other_available_statuses() {
        for current in 0..STATUSES.len() {
            for ready in [false, true] {
                let options = status_choices(current, ready);
                for index in 0..STATUSES.len() {
                    assert_eq!(
                        options.contains(&StatusChoice(index)),
                        index != current && (ready || index != REWATCHING)
                    );
                }
            }
        }
    }

    #[test]
    fn every_status_icon_centers_in_the_list_and_the_interactive_picker() {
        use iced::advanced::{Layout, layout::Limits, widget::Tree};

        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let viewport = iced::Rectangle::with_size(Size::new(300., 300.));
        let limits = Limits::new(Size::ZERO, viewport.size());

        for (i, status) in STATUSES.iter().enumerate() {
            let mut badge = status_badge(i);
            let mut tree = Tree::new(badge.as_widget());
            let node = badge.as_widget_mut().layout(&mut tree, &renderer, &limits);
            let badge_layout = Layout::new(&node);
            let mut content = badge_layout.children().next().unwrap().children();
            let icon = content.next().unwrap().bounds();
            let label = content.next().unwrap().bounds();
            assert!(
                (icon.center_y() - label.center_y()).abs() < 0.01,
                "{status}"
            );

            let mut picker = status_picker(i, true);
            let mut tree = Tree::new(picker.as_widget());
            let node = picker.as_widget_mut().layout(&mut tree, &renderer, &limits);
            let picker_layout = Layout::new(&node);
            let icon = picker_layout
                .children()
                .nth(1)
                .unwrap()
                .children()
                .next()
                .unwrap()
                .bounds();
            assert!(
                (icon.center_y() - picker_layout.bounds().center_y()).abs() < 0.01,
                "{status}"
            );

            let mut messages = Vec::new();
            for event in [
                iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(
                    iced::keyboard::Modifiers::COMMAND,
                )),
                iced::Event::Mouse(iced::mouse::Event::WheelScrolled {
                    delta: iced::mouse::ScrollDelta::Lines { x: 0., y: -1. },
                }),
            ] {
                picker.as_widget_mut().update(
                    &mut tree,
                    &event,
                    picker_layout,
                    iced::mouse::Cursor::Available(icon.center()),
                    &renderer,
                    &mut iced::advanced::clipboard::Null,
                    &mut iced::advanced::Shell::new(&mut messages),
                    &viewport,
                );
            }
            if i + 1 < STATUSES.len() {
                assert!(
                    matches!(messages.as_slice(), [Message::Cinema(Action::Status(n))] if *n == i + 1)
                );
            } else {
                assert!(messages.is_empty());
            }
            picker.as_widget_mut().update(
                &mut tree,
                &iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)),
                picker_layout,
                iced::mouse::Cursor::Available(icon.center()),
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut iced::advanced::Shell::new(&mut Vec::new()),
                &viewport,
            );
            assert!(
                picker
                    .as_widget_mut()
                    .overlay(
                        &mut tree,
                        picker_layout,
                        &renderer,
                        &viewport,
                        iced::Vector::ZERO,
                    )
                    .is_some(),
                "{status}"
            );
        }
    }

    fn reused_cover_fixture() -> Shell {
        let directory = tempfile::tempdir().unwrap();
        let library_dir = tempfile::tempdir().unwrap();
        let library = crate::storage::library::Library::create_for_ui(library_dir.path()).unwrap();
        let source = directory.path().join("600x900.png");
        let mut persisted = library.cinema().unwrap();
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let mut previews = Vec::new();

        for (id, photo) in [
            (
                100,
                &include_bytes!("../../../assets/cinema/backgrounds/city.png")[..],
            ),
            (
                101,
                &include_bytes!("../../../assets/cinema/backgrounds/orbit.png")[..],
            ),
        ] {
            let id = Uuid::from_u128(id);
            let _ = shell.update(msg(Action::Open(id)));
            let _ = shell.update(msg(Action::Edit));
            std::fs::write(&source, photo).unwrap();
            let prepared = DraftCover::read(&source).unwrap();
            let request = Uuid::new_v4();
            shell.cinema.cover_request = Some(CoverRequest::Loading(request));
            let _ = shell.update(msg(Action::CoverPrepared(request, Ok(prepared.clone()))));
            std::fs::remove_file(&source).unwrap();

            let draft = shell.cinema.draft.as_ref().unwrap();
            assert_eq!(shell.selected_cover(draft), Some(&prepared.preview));
            let mut next = persisted.clone();
            next.catalog.ids.push(id);
            next.titles.insert(id, draft.clone());
            persisted = library
                .save_cinema(&persisted, next, Some((id, prepared.bytes.to_vec())))
                .unwrap();
            previews.push(prepared);
            if id == Uuid::from_u128(100) {
                let _ = shell.update(msg(Action::Discard));
            }
        }

        assert_ne!(previews[0].preview.id(), previews[1].preview.id());
        assert_ne!(previews[0].bytes, previews[1].bytes);
        for (id, cover) in persisted.catalog.ids.iter().zip(&previews) {
            let digest = persisted.titles[id].cover_digest.as_ref().unwrap();
            let path = library
                .root()
                .join(format!("titles/{id}/cover-{digest}.webp"));
            assert_eq!(persisted.cover_path(*id), Some(path.as_path()));
            assert_eq!(std::fs::read(path).unwrap(), cover.bytes.as_ref(),);
        }
        shell
    }

    #[test]
    #[ignore = "render cinema trash screenshots"]
    fn render_cinema_trash_flow() {
        use super::super::visual_tests::render;
        let mut shell = reused_cover_fixture();
        shell.size = Size::new(1280., 880.);
        let id = shell.cinema.current.unwrap();
        render(&shell, "cinema-trash-header");
        let _ = shell.update(msg(Action::RequestTrash(id)));
        assert_eq!(shell.cinema.trash_confirmation, Some(id));
        render(&shell, "cinema-trash-confirm");
        let _ = shell.update(msg(Action::Trash(id, true)));
        assert!(shell.cinema.data.catalog.trash.contains(&id));
        render(&shell, "cinema-trash-toast");
    }

    #[test]
    fn reused_filename_keeps_preview_and_saved_cover_bound_to_selected_bytes() {
        drop(reused_cover_fixture());
    }

    #[test]
    fn saved_cover_path_follows_trash_and_restore() {
        let root = tempfile::tempdir().unwrap();
        let library = crate::storage::library::Library::create_for_ui(root.path()).unwrap();
        let initial = library.cinema().unwrap();
        let mut next = initial.clone();
        let mut title = Title::new("Фильмы".into());
        title.name = "Тест обложки".into();
        let id = title.id;
        next.catalog.ids.push(id);
        next.titles.insert(id, title);
        let png = include_bytes!("../../../assets/cinema/backgrounds/tide.png");
        let saved = library
            .save_cinema(&initial, next, Some((id, png.to_vec())))
            .unwrap();
        let path = saved.cover_path(id).unwrap().to_owned();
        assert_eq!(
            library.cinema().unwrap().cover_path(id),
            Some(path.as_path())
        );

        let mut next = saved.clone();
        next.catalog.trash.push(id);
        let trashed = library.save_cinema(&saved, next, None).unwrap();
        assert!(trashed.cover_path(id).is_none());
        assert!(!path.exists());

        let mut next = trashed.clone();
        next.catalog.trash.clear();
        let restored = library.save_cinema(&trashed, next, None).unwrap();
        assert_eq!(restored.cover_path(id), Some(path.as_path()));
        assert_eq!(std::fs::read(&path).unwrap(), png);

        std::fs::write(&path, b"external replacement").unwrap();
        assert!(
            library
                .save_cinema(&restored, restored.clone(), Some((id, png.to_vec())))
                .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"external replacement");
        std::fs::remove_file(&path).unwrap();
        assert!(library.cinema().unwrap().cover_path(id).is_none());
    }

    #[test]
    fn saving_during_cover_loading_reports_pending_work_and_waits_for_completion() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let id = Uuid::from_u128(100);
        let request = Uuid::new_v4();
        let _ = shell.update(msg(Action::Open(id)));
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::Field(Field::Name, "Новая обложка".into())));
        shell.cinema.cover_request = Some(CoverRequest::Loading(request));

        shell.cinema.tick(1.); // Finish the mode switch before checking the local spinner.
        // The spinner is local and must not keep the whole view ticking.
        assert!(!shell.cinema.animating());
        let _ = shell.update(msg(Action::Save));
        assert_eq!(
            shell.cinema.cover_request,
            Some(CoverRequest::Loading(request))
        );
        assert_ne!(shell.cinema.data.titles[&id].name, "Новая обложка");
        assert!(
            matches!(&shell.activity_notice, Some((message, _, _)) if message == labels::COVER_STILL_LOADING)
        );

        let fixture = tempfile::tempdir().unwrap();
        let path = if let Some(path) = std::env::var_os("DREAMLIST_TEST_COVER") {
            PathBuf::from(path)
        } else {
            let path = fixture.path().join("cover.png");
            std::fs::write(
                &path,
                include_bytes!("../../../assets/cinema/backgrounds/orbit.png"),
            )
            .unwrap();
            path
        };
        let cover = DraftCover::read(&path).unwrap();
        assert!(!cover.bytes.is_empty());
        let _ = shell.update(msg(Action::CoverPrepared(request, Ok(cover))));
        assert!(!shell.cinema.loading_cover());
        let _ = shell.update(msg(Action::Save));
        assert_eq!(shell.cinema.data.titles[&id].name, "Новая обложка");
    }

    #[test]
    fn late_picker_and_decoder_results_do_not_cross_cinema_drafts() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let first = Uuid::from_u128(100);
        let second = Uuid::from_u128(101);
        let old_request = Uuid::new_v4();
        let new_request = Uuid::new_v4();
        let _ = shell.update(msg(Action::Open(first)));
        let _ = shell.update(msg(Action::Edit));
        shell.cinema.cover_request = Some(CoverRequest::Picking(old_request));
        let _ = shell.update(msg(Action::Discard));
        let _ = shell.update(msg(Action::Open(second)));
        let _ = shell.update(msg(Action::Edit));
        shell.cinema.cover_request = Some(CoverRequest::Picking(new_request));
        let _ = shell.update(msg(Action::Picked(old_request, Some("old.png".into()))));
        let _ = shell.update(msg(Action::CoverPrepared(
            old_request,
            Err("obsolete".into()),
        )));
        assert_eq!(shell.cinema.draft.as_ref().unwrap().id, second);
        assert_eq!(
            shell.cinema.cover_request,
            Some(CoverRequest::Picking(new_request))
        );
        assert!(shell.cinema.draft_cover.is_none());
        assert!(shell.cinema.error.is_empty());
        let _ = shell.update(msg(Action::Picked(new_request, None)));
        assert!(shell.cinema.cover_request.is_none());
    }

    #[test]
    #[ignore = "render the second cover selected under a reused filename"]
    fn render_reused_cover_filename() {
        let shell = reused_cover_fixture();
        super::super::visual_tests::render(&shell, "cinema-reused-cover");
    }

    #[test]
    fn cover_uses_the_media_dialog_and_returns_to_the_same_draft() {
        let mut shell = Shell::with_demo(true);
        let id = Uuid::from_u128(100);
        let _ = shell.update(msg(Action::Open(id)));
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::Field(Field::Name, "Черновик".into())));
        let _ = shell.update(msg(Action::Cover));
        assert_eq!(shell.nav.dialog, Some(Dialog::Media));
        assert!(shell.viewer_photo.is_some());
        assert_eq!(shell.viewer_media, None);
        assert!(shell.targets().contains(&Focus::MediaZoomIn));
        assert!(!shell.targets().contains(&Focus::MediaNext));
        let _ = shell.update(Message::MediaZoom(0.5));
        assert_eq!(shell.viewer_zoom, 1.5);

        let _ = shell.update(Message::Dismiss);
        assert!(shell.nav.dialog.is_none());
        assert!(shell.viewer_photo.is_none());
        assert_eq!(shell.cinema.current, Some(id));
        assert_eq!(shell.cinema.draft.as_ref().unwrap().name, "Черновик");
        assert!(shell.cinema.dirty);
    }

    #[test]
    fn category_management_keeps_notes_and_updates_assignments_in_trash() {
        let root = tempfile::tempdir().unwrap();
        let library = crate::storage::library::Library::create_for_ui(root.path()).unwrap();
        let note_collections = library.catalog().tabs.clone();
        let empty = library.cinema().unwrap();
        let mut data = empty.clone();
        let mut title = Title::new("Аниме".into());
        title.name = "Первый сезон".into();
        let id = title.id;
        data.catalog.ids.push(id);
        data.titles.insert(id, title);
        let data = library.save_cinema(&empty, data, None).unwrap();
        let mut trashed = data.clone();
        trashed.catalog.trash.push(id);
        let mut state = State {
            data: library.save_cinema(&data, trashed, None).unwrap(),
            category: Some("Аниме".into()),
            ..State::default()
        };

        let renamed = state
            .change_catalog(CatalogCommand::Name {
                index: Some(2),
                name: " Анимация ".into(),
            })
            .unwrap();
        assert_eq!(renamed.category.as_deref(), Some("Анимация"));
        assert_eq!(renamed.data.titles[&id].category, "Анимация");
        assert_eq!(
            renamed.data.titles[&id].project_style(),
            ProjectStyle::Anime
        );
        state.data = library
            .save_cinema(&state.data, *renamed.data, None)
            .unwrap();
        state.category = renamed.category;

        let shifted = state
            .change_catalog(CatalogCommand::Shift {
                index: 2,
                earlier: true,
            })
            .unwrap();
        assert_eq!(shifted.selection, Some(1));
        state.data = library
            .save_cinema(&state.data, *shifted.data, None)
            .unwrap();
        let removed = state.change_catalog(CatalogCommand::Delete(1)).unwrap();
        assert!(removed.category.is_none());
        library
            .save_cinema(&state.data, *removed.data, None)
            .unwrap();
        let saved = library.cinema().unwrap();
        assert!(saved.titles[&id].category.is_empty());
        assert_eq!(saved.catalog.trash, [id]);
        assert_eq!(library.catalog().tabs, note_collections);
    }

    #[test]
    fn format_transition_reverses_and_respects_reduced_motion() {
        let mut shell = Shell::with_demo(true);
        let _ = shell.update(msg(Action::New));
        let _ = shell.update(msg(Action::Film(false)));
        assert!(shell.animating());
        assert_eq!(shell.cinema.format_motion.value(), 0.);

        let start = std::time::Instant::now();
        let _ = shell.update(Message::Tick(start));
        let _ = shell.update(Message::Tick(start + std::time::Duration::from_millis(90)));
        let height = shell.cinema.format_motion.value();
        assert!(height > 0. && height < 1.);
        let _ = shell.update(msg(Action::Film(true)));
        assert_eq!(shell.cinema.format_motion.value(), height);
        let _ = shell.update(Message::Tick(start + std::time::Duration::from_millis(400)));
        assert_eq!(shell.cinema.format_motion.value(), 0.);
        assert!(!shell.cinema.format_motion.active());

        shell.system_reduce = true;
        let _ = shell.update(msg(Action::Film(false)));
        assert_eq!(shell.cinema.format_motion.value(), 1.);
        assert!(!shell.cinema.format_motion.active());
    }

    #[test]
    fn new_title_dates_default_to_today_and_save_in_iso_format() {
        let mut shell = Shell::with_demo(true);
        let _ = shell.update(msg(Action::New));
        let id = shell.cinema.current.unwrap();
        let today = Local::now().date_naive();
        assert_eq!(parse_release_day(&shell.cinema.dates[0]), Some(today));
        let _ = shell.update(msg(Action::Film(false)));
        assert_eq!(parse_release_day(&shell.cinema.dates[1]), Some(today));

        let _ = shell.update(msg(Action::Field(Field::Name, "Новый сериал".into())));
        let _ = shell.update(msg(Action::Field(
            Field::Date(ReleaseDate::Premiere),
            "20.02.2024".into(),
        )));
        let _ = shell.update(msg(Action::Calendar(ReleaseDate::End)));
        let _ = shell.update(msg(Action::CalendarDay("2024-02-29".parse().unwrap())));
        let _ = shell.update(msg(Action::Save));
        let title = &shell.cinema.data.titles[&id];
        assert_eq!(title.premiere, "2024-02-20");
        assert_eq!(title.end, "2024-02-29");
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::Film(true)));
        let _ = shell.update(msg(Action::Field(
            Field::Date(ReleaseDate::Premiere),
            "30.02.2024".into(),
        )));
        let _ = shell.update(msg(Action::Save));
        assert!(shell.cinema.error.contains("Премьера"));
        let _ = shell.update(msg(Action::Field(
            Field::Date(ReleaseDate::Premiere),
            "2025".into(),
        )));
        let _ = shell.update(msg(Action::Save));
        assert_eq!(shell.cinema.data.titles[&id].premiere, "2025");
    }

    #[test]
    fn style_and_series_progress_survive_switching_formats_in_a_draft() {
        let mut shell = Shell::with_demo(true);
        let _ = shell.update(msg(Action::New));
        let id = shell.cinema.current.unwrap();
        let _ = shell.update(msg(Action::Style(ProjectStyle::Animation)));
        let _ = shell.update(msg(Action::Film(false)));
        let _ = shell.update(msg(Action::Field(Field::Name, "Мультсериал".into())));
        let _ = shell.update(msg(Action::Field(Field::Seen, "3".into())));
        let _ = shell.update(msg(Action::Field(Field::Episodes, "12".into())));
        let _ = shell.update(msg(Action::Film(true)));
        let _ = shell.update(msg(Action::Film(false)));
        let _ = shell.update(msg(Action::Save));
        let title = &shell.cinema.data.titles[&id];
        assert_eq!(title.project_style(), ProjectStyle::Animation);
        assert_eq!(title.category, "Сериалы");
        assert_eq!(progress(title), "3 / 12");

        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::Film(true)));
        let _ = shell.update(msg(Action::Save));
        let title = &shell.cinema.data.titles[&id];
        assert_eq!(title.category, "Фильмы");
        assert_eq!(title.format_label(), "Мультфильм");
        assert_eq!(title.episodes, Some(1));
        assert_eq!(progress(title), "0 / 1");

        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::FilmWatched(true)));
        assert_eq!(progress(&shell.cinema.data.titles[&id]), "0 / 1");
        let _ = shell.update(msg(Action::Save));
        assert_eq!(shell.cinema.data.titles[&id].status, WATCHED);
        assert_eq!(progress(&shell.cinema.data.titles[&id]), "1 / 1");
        let _ = shell.update(msg(Action::Status(0)));
        assert_eq!(progress(&shell.cinema.data.titles[&id]), "0 / 1");
    }

    #[test]
    fn universe_hover_reverses_and_settles_without_moving_the_card() {
        let mut shell = Shell::with_demo(true);
        shell.reduce = false;
        shell.system_reduce = false;
        shell.window_focused = true;
        let id = Uuid::from_u128(100);
        let _ = shell.cinema_update(Action::Open(id));
        let _ = shell.cinema_update(Action::HoverUniverse(id, true));
        shell.cinema.tick(0.08);
        let mid = shell.cinema.universe_hover.value();
        assert!(mid > 0. && mid < 1.);
        let _ = shell.cinema_update(Action::HoverUniverse(id, false));
        assert_eq!(shell.cinema.universe_hover.value(), mid);
        shell.cinema.tick(0.5);
        assert!(!shell.cinema.universe_hover.active());
        assert_eq!(shell.cinema.universe_hover.value(), 0.);
        shell.reduce = true;
        let _ = shell.cinema_update(Action::HoverUniverse(id, true));
        assert_eq!(shell.cinema.universe_hover.value(), 1.);
        assert!(!shell.cinema.universe_hover.active());
        let _ = shell.cinema_update(Action::Edit);
        assert_eq!(shell.cinema.universe_hover.value(), 0.);
    }

    #[test]
    fn cover_hover_survives_a_save_and_stops_on_close() {
        let mut shell = Shell::with_demo(true);
        shell.reduce = false;
        shell.system_reduce = false;
        let id = Uuid::from_u128(106);
        let _ = shell.cinema_update(Action::Open(id));
        shell.cinema.saving = true;
        let _ = shell.cinema_update(Action::HoverAnnouncement(id, true));
        shell.cinema.tick(0.3);
        let saved = Box::new(shell.cinema.data.clone());
        let _ = shell.cinema_update(Action::Saved(Ok(saved)));
        assert_eq!(shell.cinema.announcement_reveal.value(), 1.);
        let _ = shell.cinema_update(Action::HoverAnnouncement(id, false));
        assert!(shell.cinema.announcement_reveal.active());
        let _ = shell.cinema_update(Action::Close);
        assert!(!shell.cinema.announcement_reveal.active());
        assert_eq!(shell.cinema.announcement_reveal.value(), 0.);
    }

    #[test]
    fn favorite_ticket_pins_only_in_view_and_refreshes_filtered_results() {
        let mut shell = Shell::with_demo(true);
        let id = Uuid::from_u128(100);
        let _ = shell.update(msg(Action::FilterFavorite(true)));
        assert!(shell.cinema.sorted_ids().is_empty());
        let _ = shell.update(msg(Action::Open(id)));
        let _ = shell.update(msg(Action::HoverTicket(id, true)));
        shell.cinema.tick(0.3);
        assert_eq!(shell.cinema.ticket_reveal.value(), 1.);
        let _ = shell.update(msg(Action::HoverTicket(id, false)));
        shell.cinema.tick(0.3);
        assert_eq!(shell.cinema.ticket_reveal.value(), 0.);
        let _ = shell.update(msg(Action::Favorite(id, true)));
        shell.cinema.tick(0.4);
        assert_eq!(shell.cinema.ticket_star.value(), 1.);
        assert_eq!(shell.cinema.sorted_ids(), &[id]);
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::Favorite(id, false)));
        assert!(shell.cinema.data.titles[&id].favorite);
        let _ = shell.update(msg(Action::Close));
        let _ = shell.update(msg(Action::Favorite(id, false)));
        assert!(shell.cinema.sorted_ids().is_empty());
        let _ = shell.update(msg(Action::ResetFilters));
        assert!(shell.cinema.sorted_ids().contains(&id));
    }

    #[test]
    fn replay_status_and_episode_toggle_share_one_round() {
        let mut shell = Shell::with_demo(true);
        let id = Uuid::from_u128(105);
        let _ = shell.update(msg(Action::Open(id)));
        let _ = shell.update(msg(Action::Status(REWATCHING)));
        assert!(shell.cinema.replay(id).unwrap().is_empty());
        let _ = shell.update(msg(Action::EpisodePanel(true)));
        let _ = shell.update(msg(Action::ToggleEpisode(id, 2)));
        let c = &shell.cinema;
        assert_eq!(c.data.titles[&id].seen, 12);
        assert_eq!(c.viewing_progress(&c.data.titles[&id]), "1 / 12");
        let round = c.data.journal[&id].replay;
        let _ = shell.update(msg(Action::ToggleReplay));
        assert_eq!(shell.cinema.data.titles[&id].status, WATCHED);
        assert!(shell.cinema.replay(id).is_none());
        let _ = shell.update(msg(Action::ToggleReplay));
        assert_eq!(shell.cinema.data.titles[&id].status, REWATCHING);
        assert!(shell.cinema.replay(id).unwrap().contains(&2));
        let _ = shell.update(msg(Action::Status(3)));
        assert!(shell.cinema.replay(id).is_none());
        let _ = shell.update(msg(Action::Status(REWATCHING)));
        assert_eq!(shell.cinema.data.journal[&id].replay, round);
        assert!(shell.cinema.replay(id).unwrap().contains(&2));
        let _ = shell.update(msg(Action::Close));
        let _ = shell.update(msg(Action::Close));
        let _ = shell.update(msg(Action::Filter(Some(REWATCHING))));
        assert_eq!(shell.cinema.sorted_ids(), &[id]);
    }

    #[test]
    fn replay_undo_restores_round_and_invalidates_preview() {
        let mut shell = Shell::with_demo(true);
        let id = Uuid::from_u128(105);
        for action in [
            Action::Open(id),
            Action::Status(REWATCHING),
            Action::EpisodePanel(true),
            Action::HoverReplay(true),
        ] {
            let _ = shell.update(msg(action));
        }
        assert!(!shell.cinema.replay_hint.active());
        let count = |c: &State| c.viewing_progress(&c.data.titles[&id]);
        assert_eq!(count(&shell.cinema), "0 / 12");
        let _ = shell.update(msg(Action::ToggleEpisode(id, 3)));
        assert_eq!(count(&shell.cinema), "1 / 12");
        let _ = shell.update(msg(Action::ToggleReplay));
        assert_eq!(count(&shell.cinema), "12 / 12");
        shell.cinema.episode_offset = 200.;
        let _ = shell.update(msg(Action::Journal(journal::Command::Undo)));
        assert_eq!(shell.cinema.episode_offset, 0.);
        assert!(shell.cinema.replay(id).unwrap().contains(&3));
        assert_eq!(count(&shell.cinema), "1 / 12");
    }

    #[test]
    fn linked_episode_cannot_cancel_another_titles_replay() {
        let mut shell = Shell::with_demo(true);
        let season = Uuid::from_u128(100);
        let source = Uuid::from_u128(105);
        shell
            .cinema
            .data
            .catalog
            .links
            .episodes
            .push(crate::storage::cinema::EpisodeLink {
                season,
                source,
                anchor: 1,
                episode: 2,
            });
        for action in [
            Action::Open(source),
            Action::Status(REWATCHING),
            Action::Open(season),
            Action::ToggleEpisode(source, 2),
        ] {
            let _ = shell.update(msg(action));
        }
        assert_eq!(shell.cinema.current, Some(season));
        assert_eq!(shell.cinema.data.titles[&source].status, REWATCHING);
        assert_eq!(shell.cinema.data.titles[&source].seen, 12);
        assert!(shell.cinema.data.journal[&source].replay_active);
    }

    #[test]
    fn replay_does_not_complete_unwatched_episodes_or_films() {
        let mut shell = Shell::with_demo(true);
        for id in [Uuid::from_u128(100), Uuid::from_u128(101)] {
            let before = shell.cinema.data.titles[&id].clone();
            let _ = shell.update(msg(Action::Open(id)));
            let _ = shell.update(msg(Action::Status(REWATCHING)));
            assert_eq!(shell.cinema.data.titles[&id], before);
            assert!(shell.cinema.replay(id).is_none());
            let _ = shell.update(msg(Action::Close));
        }
    }

    #[test]
    fn watched_series_syncs_both_ways_and_downloads_change_in_view() {
        let mut shell = Shell::with_demo(true);
        let id = Uuid::from_u128(100);
        let _ = shell.update(msg(Action::Open(id)));
        let _ = shell.update(msg(Action::Status(WATCHED)));
        assert_eq!(progress(&shell.cinema.data.titles[&id]), "12 / 12");
        let _ = shell.update(msg(Action::Status(PLANNED)));
        assert_eq!(progress(&shell.cinema.data.titles[&id]), "12 / 12");

        for initial in 0..STATUSES.len() {
            let _ = shell.update(msg(Action::Status(initial)));
            let _ = shell.update(msg(Action::Edit));
            let _ = shell.update(msg(Action::Field(Field::Seen, "12".into())));
            let _ = shell.update(msg(Action::Save));
            assert_eq!(
                shell.cinema.data.titles[&id].status,
                if initial == REWATCHING {
                    REWATCHING
                } else {
                    WATCHED
                }
            );
        }
        for count in ["10", "0"] {
            let _ = shell.update(msg(Action::Status(WATCHED)));
            let _ = shell.update(msg(Action::Edit));
            let _ = shell.update(msg(Action::Field(Field::Seen, count.into())));
            let _ = shell.update(msg(Action::Save));
            assert_eq!(shell.cinema.data.titles[&id].status, WATCHING);
        }
        let _ = shell.update(msg(Action::Downloaded(true)));
        assert!(shell.cinema.data.titles[&id].downloaded);
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::Downloaded(false)));
        let _ = shell.update(msg(Action::Field(Field::Seen, "11".into())));
        let _ = shell.update(msg(Action::Save));
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::Field(Field::Seen, "12".into())));
        let _ = shell.update(msg(Action::Save));
        assert_eq!(shell.cinema.data.titles[&id].status, WATCHED);
        assert!(shell.cinema.data.titles[&id].downloaded);
    }

    #[test]
    #[ignore = "render reversible cinema mode change"]
    fn render_title_transition() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        shell.reduce = false;
        shell.system_reduce = false;
        shell.window_focused = true;
        let id = Uuid::from_u128(100);
        let _ = shell.update(msg(Action::Open(id)));
        for (light, w, h) in [(false, 1280., 850.), (true, 900., 640.)] {
            shell.size = Size::new(w, h);
            shell.light_theme = light;
            let render = |shell: &Shell, n: usize| {
                super::super::visual_tests::render(shell, &format!("mode-{n}")).0["cinema-cover-art"]
            };
            let cover = render(&shell, 0);
            let _ = shell.update(msg(Action::Edit));
            for i in 1..=5 {
                shell.cinema.tick(0.169);
                assert_eq!(cover, render(&shell, i));
            }
            let _ = shell.update(msg(Action::Close));
            shell.cinema.tick(0.42);
            assert_eq!(cover, render(&shell, 6));
            shell.cinema.tick(0.43);
            assert_eq!(cover, render(&shell, 7));
        }
    }

    #[test]
    fn existing_title_cancel_keeps_the_modal_open() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        shell.reduce = false;
        shell.system_reduce = false;
        shell.window_focused = true;
        let id = Uuid::from_u128(100);
        let _ = shell.update(msg(Action::Open(id)));
        for close in [msg(Action::Close), Message::Dismiss] {
            let _ = shell.update(msg(Action::Edit));
            assert!(shell.editing_existing_title());
            assert_eq!(shell.cinema.mode_progress, Some(0.));
            shell.cinema.tick(0.35);
            let halfway = shell.cinema.mode_progress.unwrap();
            let _ = shell.update(Message::Animate(Box::new(close), false));
            assert_eq!(shell.cinema.mode_progress, Some(halfway));
            shell.cinema.tick(0.36);
            assert!(shell.cinema.mode_progress.is_none());
            assert!(shell.pending_motion.is_none());
            assert_eq!(shell.cinema.current, Some(id));
            assert!(shell.cinema.draft.is_none());
        }
    }

    #[test]
    fn cancelling_cinema_editor_returns_to_saved_title_with_navigation_history() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let [previous, current] = [100, 101].map(Uuid::from_u128);
        let _ = shell.update(msg(Action::Open(previous)));
        let _ = shell.update(msg(Action::Open(current)));
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::Close));
        assert_eq!(shell.cinema.current, Some(current));
        assert!(shell.cinema.draft.is_none());

        let original = shell.cinema.data.titles[&current].name.clone();
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::Field(Field::Name, "Черновик".into())));
        let _ = shell.update(msg(Action::Close));
        assert_eq!(shell.cinema.pending_exit, Some(Intent::Close));
        let _ = shell.update(msg(Action::Discard));
        assert_eq!(shell.cinema.current, Some(current));
        assert_eq!(shell.cinema.viewed_title.text().trim_end(), original);
        assert!(shell.cinema.draft.is_none());
        let _ = shell.update(msg(Action::Back));
        assert_eq!(shell.cinema.current, Some(previous));

        let _ = shell.update(msg(Action::Close));
        let _ = shell.update(msg(Action::New));
        assert!(shell.cinema.draft.is_some());
        let _ = shell.update(msg(Action::Close));
        assert!(shell.cinema.current.is_none());
        assert!(shell.cinema.draft.is_none());
    }

    #[test]
    fn season_backtracks_actual_route_and_new_open_starts_fresh() {
        let mut shell = Shell::with_demo(true);
        let [a, b, c] = [105, 100, 106].map(Uuid::from_u128);
        let _ = shell.update(msg(Action::Open(b)));
        assert!(shell.cinema.trail.is_empty());
        for id in [c, a, a] {
            let _ = shell.update(msg(Action::Open(id)));
        }
        assert_eq!(shell.cinema.trail, [b, c]);
        let _ = shell.update(msg(Action::Back));
        assert_eq!(shell.cinema.current, Some(c));
        let _ = shell.update(msg(Action::Back));
        assert_eq!(shell.cinema.current, Some(b));
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::Field(Field::Name, "Черновик".into())));
        let _ = shell.update(Message::Navigate(Intent::Page(Page::Home)));
        assert_eq!(shell.cinema.pending_exit, Some(Intent::Page(Page::Home)));
        assert_ne!(shell.cinema.data.titles[&b].name, "Черновик");
        let _ = shell.update(msg(Action::Stay));
        let _ = shell.update(msg(Action::Save));
        assert_eq!(shell.cinema.data.titles[&b].name, "Черновик");
        let _ = shell.update(msg(Action::Close));
        let _ = shell.update(msg(Action::Open(a)));
        assert!(shell.cinema.trail.is_empty());
    }
}
