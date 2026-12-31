//! Universes are a projection of the current catalog, not a second library.
use super::*;
use crate::storage::cinema::universes::Branch;
use iced::{
    Alignment::Center,
    Color,
    widget::{pin, slider},
};
use std::{
    cell::OnceCell,
    collections::{BTreeMap, BTreeSet, HashSet},
};
mod directory;
mod graph;
pub(super) mod model;
mod planets;
mod progress;
pub(super) mod view;
use crate::ui::effects::atlas::{Inspector, Slide as ModeSlide};
use model::Universe;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Story,
    Release,
    Manual,
}
impl Order {
    fn label(self) -> &'static str {
        match self {
            Self::Story => "По сюжету",
            Self::Release => "По премьере",
            Self::Manual => "Мой порядок",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Mode,
    Order,
    Scope,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SearchScope {
    #[default]
    All,
    Universes,
    Titles,
}
#[derive(Debug, Clone)]
pub enum Command {
    Menu(Option<Menu>),
    Catalog,
    ModeSettled(Instant),
    Directory,
    Enter(Uuid),
    Overview(Uuid),
    Back,
    Select(Uuid),
    ExpandSeries(Uuid, iced::Point, f32),
    AllLinks(Uuid),
    Mark(Uuid, u32),
    EpisodeScroll(Uuid, progress::Position),
    DirectoryScroll(f32),
    Find(String),
    Scope(SearchScope),
    Order(Order),
    Zoom(i8),
    Scroll(f32),
    Center,
    Slide(bool),
    Move(bool),
    Highlight(usize),
    Covers,
    Legend(bool, bool),
    PageLegend(bool),
    Fold,
    Branch(usize),
    Chapter(Uuid),
    Expand,
    Configure(Uuid),
    EditBranches,
    Chronologies,
    MoreResults,
    Membership(Uuid),
    Tab(usize),
    Name(String),
    Rename(String),
    Paint(usize),
    Add,
    Remove,
    Chain(Uuid),
    Work(Uuid),
    Title(Uuid),
    Join(Uuid),
    Save,
    Cancel,
}
fn send(c: Command) -> Message {
    msg(Action::Atlas(c))
}

#[derive(PartialEq, Eq)]
struct ChapterChoice {
    key: Uuid,
    name: String,
    search: String,
    primary: bool,
}

#[derive(PartialEq, Eq)]
enum SettingsPage {
    Branches,
    Titles,
    Membership(Uuid, Vec<ChapterChoice>),
}

enum Sheet {
    Branches {
        key: Uuid,
        scope: BTreeSet<Uuid>,
        unavailable: Vec<Branch>,
        name: String,
        items: Vec<Branch>,
        tab: usize,
        page: SettingsPage,
        extra: BTreeMap<Uuid, BTreeSet<Uuid>>,
        edited: bool,
        limit: usize,
    },
    Fold,
}

struct Origin {
    title: Uuid,
    trail: Vec<Uuid>,
    panel: Option<journal::Panel>,
}

#[derive(Default)]
pub(super) struct Atlas {
    pub(super) active: bool,
    slide: Option<ModeSlide>,
    expansion: Option<graph::Transition>,
    // Only restore a pan in the same overview geometry (width, offset).
    overview_offset: Option<(f32, f32)>,
    cache: OnceCell<Vec<Universe>>,
    selection: Option<Uuid>,
    // Keep the anchor for universe identity and navigation after dismissing details.
    overview: bool,
    all_links: bool,
    last_season: HashMap<Uuid, Uuid>,
    episode_scroll: Option<progress::Position>,
    season_labels: OnceCell<HashMap<Uuid, seasons::Label>>,
    replay_cache: OnceCell<HashMap<Uuid, BTreeSet<u32>>>,
    origin: Option<Origin>,
    order: Order,
    highlight: Option<usize>,
    hidden: BTreeSet<usize>,
    folded: BTreeSet<Uuid>,
    zoom: i8,
    hide_covers: bool,
    legend: (bool, bool),
    // None follows the selected title, also on resize.
    offset: Option<f32>,
    menu: Option<Menu>,
    sheet: Option<Sheet>,
    directory_offset: f32,
    query: String,
    scope: SearchScope,
    search: String,
    error: String,
    pending: bool,
}
impl Atlas {
    fn map_width(&self, width: f32) -> f32 {
        if self.detail().is_some() {
            Inspector::available_width(width)
        } else {
            width
        }
    }
    fn detail(&self) -> Option<Uuid> {
        self.selection.filter(|_| !self.overview)
    }
    fn select(&mut self, data: &Cinema, id: Uuid) {
        self.all_links = false;
        self.expansion = None;
        if self.selection != Some(id) {
            self.episode_scroll = None;
        }
        self.selection = Some(id);
        if !data.titles[&id].film
            && let Some((_, work)) = data.links().find(id)
        {
            self.last_season.insert(work.id, id);
        }
    }

    pub(super) fn failed(&mut self) {
        self.pending = false;
    }
    fn reset(&mut self) {
        self.highlight = None;
        self.hidden.clear();
        self.folded.clear();
        self.recenter();
    }
    fn recenter(&mut self) {
        self.offset = None;
        self.overview_offset = None;
        self.expansion = None;
    }
    pub(super) fn changed(&mut self, data: &Cinema) {
        self.season_labels.take();
        self.replay_cache.take();
        let previous = self.cache.take();
        // Keep the viewport on unrelated edits (rating, favorite, episode count).
        let same_map = self.selection.is_some_and(|id| {
            let Some(old) = previous
                .as_ref()
                .and_then(|list| list.iter().find(|u| u.ids.contains(&id)))
            else {
                return false;
            };
            let current = self
                .cache
                .get_or_init(|| model::index(data))
                .iter()
                .find(|u| u.ids.contains(&id));
            current.is_some_and(|u| {
                u.ids == old.ids
                    && u.branches == old.branches
                    && u.chapters
                        .iter()
                        .map(|c| c.id)
                        .eq(old.chapters.iter().map(|c| c.id))
            })
        });
        if self.pending {
            self.sheet = None;
            self.pending = false;
        }
        if self.selection.is_some_and(|id| {
            !self
                .cache
                .get_or_init(|| model::index(data))
                .iter()
                .any(|u| u.ids.contains(&id))
        }) {
            self.selection = None;
            self.origin = None;
        }
        if !same_map {
            self.reset();
        }
    }
}
impl State {
    fn reveal_title(&mut self, id: Uuid) {
        if let Some(u) = self.universe_of(id) {
            let mut folded = self.atlas.folded.clone();
            for ch in &u.chapters {
                if ch.ids.contains(&id) {
                    folded.remove(&ch.id);
                }
            }
            self.atlas.select(&self.data, id);
            self.atlas.folded = folded;
            self.atlas.recenter();
        }
    }
    fn universes(&self) -> &[Universe] {
        self.atlas.cache.get_or_init(|| model::index(&self.data))
    }
    pub(super) fn universe_of(&self, id: Uuid) -> Option<&Universe> {
        self.universes().iter().find(|u| u.ids.contains(&id))
    }
    fn universe(&self) -> Option<&Universe> {
        self.universe_of(self.atlas.selection?)
    }
}
fn season_window(len: usize, selected: usize, count: usize) -> std::ops::Range<usize> {
    let start = selected
        .saturating_sub(count / 2)
        .min(len.saturating_sub(count));
    start..(start + count).min(len)
}

// Resolve numbers once from the full chronology. Filtering, sorting or
// hiding a branch must not renumber the remaining seasons.
impl State {
    fn atlas_season(&self, id: Uuid) -> Option<seasons::Label> {
        self.atlas
            .season_labels
            .get_or_init(|| {
                let mut labels = HashMap::new();
                for ch in &self.data.links().chronologies {
                    for work in &ch.works {
                        if work.titles.len() < 2 {
                            continue;
                        }
                        let all: Vec<_> = ch
                            .ordered_parts(work)
                            .filter(|id| self.data.titles.contains_key(id))
                            .collect();
                        let numbers = seasons::labels_for(&self.data, &all);
                        labels.extend(all.into_iter().zip(numbers));
                    }
                }
                labels
            })
            .get(&id)
            .copied()
    }
}

fn season_chips(c: &State, ids: &[Uuid], pick: Uuid, count: usize) -> Vec<(Uuid, seasons::Label)> {
    let selected = ids.iter().position(|i| *i == pick).unwrap_or(0);
    ids[season_window(ids.len(), selected, count)]
        .iter()
        .filter_map(|&id| Some((id, c.atlas_season(id)?)))
        .collect()
}

const TITLE_BATCH: usize = 60;

// For a title already on this map, allow appearances in other chronologies.
// A title found elsewhere in the catalog can be added to this map only.
fn membership_choices(
    data: &Cinema,
    scope: &BTreeSet<Uuid>,
    extra: &BTreeMap<Uuid, BTreeSet<Uuid>>,
    id: Uuid,
) -> Vec<ChapterChoice> {
    let assigned = |key: &Uuid| extra.get(key).is_some_and(|ids| ids.contains(&id));
    let saved = |key: &Uuid| {
        data.universes
            .extra
            .get(key)
            .is_some_and(|ids| ids.contains(&id))
    };
    let local = data
        .links()
        .find(id)
        .is_some_and(|(ch, _)| scope.contains(&ch.id))
        || scope.iter().any(|key| assigned(key) || saved(key));
    let mut choices = Vec::new();
    for ch in &data.links().chronologies {
        if !(local || scope.contains(&ch.id) || (assigned(&ch.id) && !saved(&ch.id))) {
            continue;
        }
        if !saved(&ch.id) && !ch.order.iter().any(|i| !data.catalog.trash.contains(i)) {
            continue;
        }
        let name = if ch.name.trim().is_empty() {
            ch.order
                .iter()
                .find_map(|i| data.titles.get(i))
                .map_or("Без названия", |t| t.name_in_links())
        } else {
            &ch.name
        };
        choices.push(ChapterChoice {
            key: ch.id,
            name: name.to_owned(),
            search: name.to_lowercase(),
            primary: ch.order.contains(&id),
        });
    }
    // Keep order and scroll position stable while toggling or filtering.
    choices.sort_by(|a, b| {
        (!a.primary, !assigned(&a.key), &a.search).cmp(&(!b.primary, !assigned(&b.key), &b.search))
    });
    choices
}

fn toggle<T: Ord + Copy>(set: &mut BTreeSet<T>, id: T) {
    if !set.remove(&id) {
        set.insert(id);
    }
}
fn restore_scroll(list: &'static str, y: f32) -> Task<Message> {
    iced::widget::operation::scroll_to(list, iced::widget::scrollable::AbsoluteOffset { x: 0., y })
}

impl Shell {
    pub(in crate::app::shell) fn atlas_directory(&self) -> bool {
        self.browsing_universes() && self.cinema.atlas.selection.is_none()
    }
    pub(in crate::app::shell) fn returning_to_catalog(&self) -> bool {
        self.nav.page == Page::Cinema
            && self
                .cinema
                .atlas
                .slide
                .is_some_and(|s| s.split && !s.to_atlas)
    }
    pub(in crate::app::shell) fn atlas_mode_menu(&self) -> bool {
        self.nav.page == Page::Cinema
            && !self.cinema.atlas.active
            && self.cinema.atlas.menu == Some(Menu::Mode)
    }
    pub(in crate::app::shell) fn atlas_menu_open(&self) -> bool {
        self.cinema.atlas.menu.is_some()
    }
    pub(in crate::app::shell) fn atlas_save(&mut self) -> Task<Message> {
        self.cinema_update(Action::Atlas(Command::Save))
    }
    pub(in crate::app::shell) fn browsing_universes(&self) -> bool {
        self.nav.page == Page::Cinema && self.cinema.atlas.active
    }
    pub(in crate::app::shell) fn atlas_popup(&self) -> bool {
        let a = &self.cinema.atlas;
        a.sheet.is_some() || a.menu.is_some()
    }
    pub(in crate::app::shell) fn atlas_dismiss(&mut self) -> Task<Message> {
        self.cinema_update(Action::Atlas(Command::Cancel))
    }
    pub(in crate::app::shell) fn leave_atlas(&mut self) {
        let a = &mut self.cinema.atlas;
        a.menu = None;
        a.sheet = None;
        a.active = false;
        a.slide = None;
        a.selection = None;
        a.origin = None;
    }
    pub(in crate::app::shell) fn settle_atlas_motion(&mut self) {
        let a = &mut self.cinema.atlas;
        if a.slide.take().is_some() && !a.active {
            a.selection = None;
            a.reset();
        }
        a.expansion = None;
    }
    pub(super) fn atlas_update(&mut self, action: Command) -> Task<Message> {
        use Command::*;
        let animate = self.motion_enabled();
        let width = self.size.width;
        let c = &mut self.cinema;
        if let ModeSettled(start) = action {
            if c.atlas.slide.is_some_and(|s| s.start == start) {
                c.atlas.slide = None;
                if !c.atlas.active {
                    c.atlas.selection = None;
                    c.atlas.reset();
                }
            }
            return Task::none();
        }
        // Viewport notifications can arrive while a mark is being saved.
        if let EpisodeScroll(id, pos) = action {
            if c.atlas.active && c.atlas.detail() == Some(id) && pos.offset.is_finite() {
                c.atlas.episode_scroll = Some(pos);
            }
            return Task::none();
        }
        if c.saving
            || c.draft.is_some()
            || c.panel.is_some()
            || c.trash_confirmation.is_some()
            || self.nav.page != Page::Cinema
            || self.nav.overlay.is_some()
            || self.nav.dialog.is_some()
        {
            return Task::none();
        }
        let directory = c.atlas.active && c.atlas.selection.is_none();
        if let Menu(menu) = action {
            if c.atlas.sheet.is_none()
                && c.current.is_none()
                && (menu != Some(self::Menu::Order) || c.universe().is_some())
                && (menu != Some(self::Menu::Scope) || directory)
            {
                c.atlas.menu = menu;
            }
            return Task::none();
        }
        c.atlas.menu = None;
        if matches!(action, Cancel) {
            c.atlas.sheet = None;
            c.atlas.error.clear();
            return Task::none();
        }
        if matches!(action, Configure(_) | Move(_) | Save | Mark(..)) && c.data.needs_link_upgrade()
        {
            return self.cinema_update(Action::ShowLinkUpgrade(true));
        }
        if c.atlas.sheet.is_some() {
            return self.atlas_sheet_update(action);
        }
        if c.current.is_some() && !matches!(action, Enter(_)) {
            return Task::none();
        }
        let action = match action {
            Back if c.atlas.active && c.atlas.selection.is_none() => Catalog,
            Find(_) | Scope(_) | DirectoryScroll(_) if !directory => return Task::none(),
            Catalog | Directory | Enter(_) | Find(_) | Scope(_) | DirectoryScroll(_) => action,
            Configure(_) if c.atlas.active => action,
            _ if !c.atlas.active || c.universe().is_none() => return Task::none(),
            _ => action,
        };
        let mut save = None;
        match action {
            Catalog | Directory => {
                let to_atlas = matches!(action, Directory);
                let slide = (animate && c.atlas.active != to_atlas).then(|| {
                    ModeSlide::new(
                        c.atlas.slide,
                        to_atlas,
                        to_atlas || c.atlas.selection.is_none(),
                        Instant::now(),
                    )
                });
                c.atlas.slide = slide;
                c.atlas.active = to_atlas;
                // Keep the actual constellation visible while it slides away.
                if to_atlas || slide.is_none() {
                    c.atlas.selection = None;
                    c.atlas.reset();
                }
                c.atlas.origin = None;
                c.clear_tile_hover();
                let task = if c.atlas.active {
                    restore_scroll("universes", c.atlas.directory_offset)
                } else {
                    restore_scroll("cinema-list", c.list_offset)
                };
                self.close_sort_menu();
                if let Some(slide) = slide {
                    // Discard the outgoing widget tree once. The renderer drives all intermediate frames.
                    let finish = Task::perform(
                        async move {
                            async_io::Timer::at(slide.start + slide.duration()).await;
                            slide.start
                        },
                        |start| send(ModeSettled(start)),
                    );
                    return Task::batch([task, finish]);
                }
                return task;
            }
            Enter(id) if c.current.is_none_or(|from| from == id) && c.universe_of(id).is_some() => {
                c.atlas.overview = directory && c.current.is_none();
                c.atlas.hide_covers = false;
                c.atlas.slide = None;
                if let Some(from) = c.current {
                    if !c.atlas.active || c.atlas.selection.is_none() {
                        c.atlas.origin = Some(Origin {
                            title: from,
                            trail: std::mem::take(&mut c.trail),
                            panel: c.return_panel.take(),
                        })
                    }
                    c.close();
                }
                c.atlas.active = true;
                c.atlas.select(&c.data, id);
                c.atlas.legend = (false, false);
                c.atlas.reset();
                c.clear_tile_hover();
            }
            Back => {
                c.atlas.selection = None;
                if let Some(mut origin) = c.atlas.origin.take() {
                    let id = origin.title;
                    let live = |i: &Uuid| {
                        c.data.titles.contains_key(i) && !c.data.catalog.trash.contains(i)
                    };
                    if !live(&id) {
                        return restore_scroll("universes", c.atlas.directory_offset);
                    }
                    origin.trail.retain(live);
                    c.trail = origin.trail;
                    if let Some(p) = &mut origin.panel {
                        p.invalidate_views();
                    }
                    c.return_panel = origin.panel;
                    c.atlas.active = false;
                    return Task::batch([
                        restore_scroll("cinema-list", c.list_offset),
                        self.cinema_update(Action::Open(id)),
                    ]);
                }
                return restore_scroll("universes", c.atlas.directory_offset);
            }
            DirectoryScroll(y) if y.is_finite() => c.atlas.directory_offset = y.max(0.),
            Scope(scope) => {
                let focus = iced::widget::operation::focus("search");
                if c.atlas.scope == scope {
                    return focus;
                }
                c.atlas.scope = scope;
                c.atlas.directory_offset = 0.;
                return Task::batch([restore_scroll("universes", 0.), focus]);
            }
            Find(q) => {
                c.atlas.query = q;
                c.atlas.directory_offset = 0.;
                return restore_scroll("universes", 0.);
            }
            Overview(id) if c.atlas.detail() == Some(id) => {
                if let Some(u) = c.universe() {
                    let layout = graph::Layout::new(c, u, width);
                    c.atlas.expansion = animate
                        .then(|| graph::Transition::capture(c, &layout, self.size, id, None, true));
                    if c.atlas.overview_offset.is_some() || layout.seasons(id).is_some() {
                        c.atlas.offset = c
                            .atlas
                            .overview_offset
                            .take()
                            .and_then(|(w, x)| (w == width).then_some(x));
                    }
                }
                c.atlas.overview = true;
                c.atlas.highlight = None;
                c.atlas.all_links = false;
                c.atlas.episode_scroll = None;
            }
            Mark(id, n)
                if c.atlas.detail() == Some(id)
                    && !c.upgrade_prompt
                    && !c.data.catalog.trash.contains(&id) =>
            {
                let Some(p) = progress::Progress::new(c, &c.data.titles[&id]) else {
                    return Task::none();
                };
                let replay = p.is_replay();
                if !p.contains(n) {
                    return Task::none();
                }
                if !self.reserve_optimization_item(OptimizationItem::Title(id)) {
                    return Task::none();
                }
                return self.save_episode(id, n, replay);
            }
            AllLinks(id) if c.atlas.detail() == Some(id) => {
                c.atlas.expansion = None;
                c.atlas.all_links = !c.atlas.all_links;
            }
            Select(i) | ExpandSeries(i, _, _)
                if c.universe().is_some_and(|u| u.ids.contains(&i)) =>
            {
                let Some(u) = c.universe() else {
                    return Task::none();
                };
                let layout = graph::Layout::new(c, u, width);
                let off = layout.selection_offset(i, Inspector::available_width(width));
                let groups = u.memberships.get(&i);
                if groups
                    .is_some_and(|g| !g.is_empty() && g.iter().all(|k| c.atlas.hidden.contains(k)))
                {
                    return Task::none();
                }
                if c.atlas
                    .highlight
                    .is_some_and(|k| !groups.is_some_and(|g| g.contains(&k)))
                {
                    c.atlas.highlight = None;
                }
                let click = match action {
                    ExpandSeries(_, p, d) => Some((p, d)),
                    _ => None,
                };
                let series = layout.seasons(i);
                let same =
                    series.is_some_and(|ids| c.atlas.detail().is_some_and(|id| ids.contains(&id)));
                if !same {
                    c.atlas.overview_offset = if c.atlas.overview {
                        Some((width, layout.offset))
                    } else {
                        None
                    };
                }
                let transition = (animate
                    && !same
                    && (click.is_some()
                        || series.is_some()
                        || c.atlas.overview
                        || c.atlas.detail().and_then(|id| layout.seasons(id)).is_some()))
                .then(|| graph::Transition::capture(c, &layout, self.size, i, click, false));
                c.atlas.overview = false;
                c.atlas.select(&c.data, i);
                c.atlas.expansion = transition;
                c.atlas.offset = off;
            }
            Order(order) => {
                c.atlas.recenter();
                c.atlas.order = order;
            }
            Center => {
                if let Some(id) = c.atlas.selection {
                    c.reveal_title(id);
                }
            }
            Zoom(d) => {
                c.atlas.overview_offset = None;
                c.atlas.expansion = None;
                if let Some(u) = c.universe() {
                    let l = graph::Layout::new(c, u, width);
                    let z = if d == 0 {
                        0
                    } else {
                        (c.atlas.zoom + d).clamp(-1, 3)
                    };
                    let width = c.atlas.map_width(width);
                    let next = (l.offset + width / 2.) * graph::scale(z)
                        / graph::scale(c.atlas.zoom)
                        - width / 2.;
                    c.atlas.zoom = z;
                    if c.atlas.offset.is_some() {
                        c.atlas.offset = Some(next.max(0.))
                    }
                }
            }
            Scroll(x) if x.is_finite() => c.atlas.offset = Some(x.max(0.)),
            Slide(right) => {
                if let Some(u) = c.universe() {
                    let l = graph::Layout::new(c, u, width);
                    let width = c.atlas.map_width(width);
                    c.atlas.offset = Some(
                        (l.offset + if right { width * 0.65 } else { -width * 0.65 })
                            .clamp(0., l.max),
                    )
                }
            }
            Move(later) if !c.atlas.overview && c.atlas.order == self::Order::Manual => {
                if let (Some(u), Some(id)) = (c.universe(), c.atlas.selection) {
                    let mut order = u.ordered(&c.data, c.atlas.order);
                    if let Some(j) = order.iter().position(|x| *x == id)
                        && let Some(k) = j
                            .checked_add_signed(if later { 1 } else { -1 })
                            .filter(|n| *n < order.len())
                    {
                        order.swap(j, k);
                        let mut next = c.data.clone();
                        let saved = &mut next.universes.views.entry(u.key).or_default().order;
                        let live: HashSet<_> = order.iter().copied().collect();
                        // Leave positions of trashed or temporarily detached titles intact.
                        let mut replacement = order.into_iter();
                        for slot in saved.iter_mut().filter(|i| live.contains(*i)) {
                            if let Some(i) = replacement.next() {
                                *slot = i;
                            }
                        }
                        saved.extend(replacement);
                        c.atlas.recenter();
                        save = Some(next);
                    }
                }
            }
            Covers => c.atlas.hide_covers = !c.atlas.hide_covers,
            Legend(left, right) => c.atlas.legend = (left, right),
            PageLegend(right) => {
                return iced::widget::operation::scroll_by(
                    "atlas-legend",
                    iced::widget::scrollable::AbsoluteOffset {
                        x: (width - 210.).max(120.) * if right { 1. } else { -1. },
                        y: 0.,
                    },
                );
            }
            Highlight(k) => {
                if let Some(u) = c.universe()
                    && let Some(b) = u.branches.get(k)
                {
                    let members = u.members(b);
                    let active = c.atlas.highlight != Some(k);
                    let position = u
                        .ids
                        .iter()
                        .position(|id| Some(*id) == c.atlas.selection)
                        .unwrap_or(0);
                    let pick = u
                        .ids
                        .iter()
                        .enumerate()
                        .filter(|(_, id)| members.contains(id))
                        .min_by_key(|(n, _)| n.abs_diff(position))
                        .map(|(_, id)| *id);
                    c.atlas.highlight = active.then_some(k);
                    c.atlas.hidden.remove(&k);
                    if active && let Some(i) = pick {
                        c.reveal_title(i);
                    }
                }
            }
            Fold => c.atlas.sheet = Some(Sheet::Fold),
            Chapter(id) => {
                c.atlas.folded.remove(&id);
                c.atlas.recenter();
            }
            Configure(key) => {
                if let Some(u) = c.universes().iter().find(|u| u.key == key) {
                    let mut items = u.branches.clone();
                    let mut used = HashSet::new();
                    for b in &mut items {
                        let base = b.name.trim().to_owned();
                        let mut n = 1;
                        while !used.insert(b.name.trim().to_lowercase()) {
                            n += 1;
                            b.name = format!("{base} · {n}");
                        }
                    }
                    c.atlas.sheet = Some(Sheet::Branches {
                        key,
                        scope: u.chapters.iter().map(|ch| ch.id).collect(),
                        unavailable: u.unavailable.clone(),
                        name: u.name.clone(),
                        items,
                        tab: 0,
                        page: SettingsPage::Branches,
                        extra: c.data.universes.extra.clone(),
                        edited: false,
                        limit: TITLE_BATCH,
                    });
                    c.atlas.search.clear();
                }
            }
            _ => {}
        }
        if let Some(next) = save {
            return self.persist_cinema(next, None, "Порядок сохранён");
        }
        Task::none()
    }
    fn atlas_sheet_update(&mut self, a: Command) -> Task<Message> {
        use Command::*;
        let c = &mut self.cinema;
        if matches!(c.atlas.sheet, Some(Sheet::Fold)) {
            let Some(u) = c.universe() else {
                return self.atlas_dismiss();
            };
            let mut hidden = c.atlas.hidden.clone();
            let mut folded = c.atlas.folded.clone();
            match a {
                Branch(k) if k < u.branches.len() => toggle(&mut hidden, k),
                Chapter(id) if u.chapters.iter().any(|ch| ch.id == id) => toggle(&mut folded, id),
                Expand => {
                    folded.clear();
                    hidden.clear();
                }
                _ => return Task::none(),
            }
            let current = u
                .ids
                .iter()
                .position(|i| Some(*i) == c.atlas.selection)
                .unwrap_or(0);
            let visible = |id: &Uuid| {
                u.memberships
                    .get(id)
                    .is_none_or(|v| v.is_empty() || v.iter().any(|k| !hidden.contains(k)))
            };
            let next = u
                .ids
                .iter()
                .enumerate()
                .filter(|(_, i)| visible(i))
                .min_by_key(|(j, _)| j.abs_diff(current))
                .map(|(_, i)| *i);
            if next.is_none() || hidden.len() == u.branches.len() {
                c.atlas.error = "Оставьте видимой хотя бы одну ветку".into();
            } else {
                c.atlas.error.clear();
                if let Some(id) = next {
                    c.atlas.select(&c.data, id);
                } else {
                    c.atlas.selection = None;
                }
                c.atlas.highlight = None;
                c.atlas.hidden = hidden;
                c.atlas.folded = folded;
                c.atlas.recenter();
            }
            return Task::none();
        }
        if let Some(Sheet::Branches {
            key,
            items,
            tab,
            page: SettingsPage::Branches,
            ..
        }) = &c.atlas.sheet
            && matches!(a, Chain(_) | Work(_) | Title(_))
        {
            let Some(u) = c.universes().iter().find(|u| u.key == *key) else {
                return Task::none();
            };
            let mut branch = items[*tab].clone();
            // The map excludes the trash. Expand whole works using canonical IDs,
            // so unchecking a visible season does not forget temporarily hidden ones.
            let expand = |branch: &mut self::Branch, selected: &BTreeSet<Uuid>| {
                for work in c.data.links().chronologies.iter().flat_map(|ch| &ch.works) {
                    if branch.works.contains(&work.id)
                        && work.titles.iter().any(|id| selected.contains(id))
                    {
                        branch.works.remove(&work.id);
                        branch.titles.extend(&work.titles);
                    }
                }
            };
            match a {
                Chain(id) => {
                    let Some(ch) = u.chapters.iter().find(|ch| ch.id == id) else {
                        return Task::none();
                    };
                    let members = u.members(&branch);
                    let remove = ch.ids.iter().all(|i| members.contains(i));
                    let mut rest: BTreeSet<_> = ch.ids.iter().copied().collect();
                    if remove {
                        expand(&mut branch, &rest);
                    }
                    for (work, _, parts) in &ch.works {
                        branch.works.remove(work);
                        if !remove {
                            branch.works.insert(*work);
                        }
                        for i in parts {
                            rest.remove(i);
                        }
                    }
                    for i in &ch.ids {
                        branch.titles.remove(i);
                    }
                    if !remove {
                        branch.titles.extend(rest);
                    }
                }
                Work(id) => {
                    let Some((_, _, parts)) = u
                        .chapters
                        .iter()
                        .flat_map(|ch| &ch.works)
                        .find(|w| w.0 == id)
                    else {
                        return Task::none();
                    };
                    let remove = branch.works.contains(&id)
                        || parts.iter().all(|i| branch.titles.contains(i));
                    if remove {
                        expand(&mut branch, &parts.iter().copied().collect());
                    }
                    for i in parts {
                        branch.titles.remove(i);
                    }
                    if !remove {
                        branch.works.insert(id);
                    }
                }
                Title(id) if u.ids.contains(&id) => {
                    expand(&mut branch, &BTreeSet::from([id]));
                    toggle(&mut branch.titles, id);
                }
                _ => return Task::none(),
            }
            if let Some(Sheet::Branches {
                items, tab, edited, ..
            }) = &mut c.atlas.sheet
            {
                *edited |= items[*tab] != branch;
                items[*tab] = branch;
            }
            c.atlas.error.clear();
            return Task::none();
        }
        let state = &mut c.atlas;
        state.error.clear();
        let Some(sheet) = &mut state.sheet else {
            return Task::none();
        };
        if let Find(value) = a {
            state.search = value;
            if let Sheet::Branches { limit, .. } = sheet {
                *limit = TITLE_BATCH;
            }
            return restore_scroll("atlas-settings-list", 0.);
        }
        match sheet {
            Sheet::Fold => return Task::none(),
            Sheet::Branches {
                key,
                scope,
                unavailable,
                name,
                items,
                tab,
                page,
                extra,
                edited,
                limit,
            } => {
                if matches!(a, MoreResults) && *page != SettingsPage::Branches {
                    *limit = limit.saturating_add(TITLE_BATCH);
                    return Task::none();
                }
                let go = match a {
                    EditBranches => Some(SettingsPage::Branches),
                    Chronologies => Some(SettingsPage::Titles),
                    Membership(id)
                        if *page == SettingsPage::Titles
                            && c.data.titles.contains_key(&id)
                            && !c.data.catalog.trash.contains(&id) =>
                    {
                        Some(SettingsPage::Membership(
                            id,
                            membership_choices(&c.data, scope, extra, id),
                        ))
                    }
                    _ => None,
                };
                if let Some(next) = go {
                    *page = next;
                    *limit = TITLE_BATCH;
                    state.search.clear();
                    return restore_scroll("atlas-settings-list", 0.);
                }
                if let SettingsPage::Membership(id, choices) = page
                    && let Join(chapter) = a
                    && choices.iter().any(|ch| ch.key == chapter && !ch.primary)
                {
                    let ids = extra.entry(chapter).or_default();
                    toggle(ids, *id);
                    if ids.is_empty() {
                        extra.remove(&chapter);
                    }
                    return Task::none();
                }
                if *page != SettingsPage::Branches && !matches!(a, Save) {
                    return Task::none();
                }
                let len = items.len();
                let b = &mut items[*tab];
                *edited |= matches!(a, Rename(_) | Name(_) | Paint(_) | Add | Remove);
                match a {
                    Rename(v) => *name = v.chars().take(100).collect(),
                    Tab(n) if n < len => {
                        *tab = n;
                        state.search.clear();
                    }
                    Name(v) => b.name = v.chars().take(100).collect(),
                    Paint(k) => b.color = k,

                    Add => {
                        *tab = items.len();
                        items.push(self::Branch {
                            name: format!("Ветка {}", *tab + 1),
                            color: *tab,
                            ..Default::default()
                        });
                        state.search.clear();
                        return iced::widget::operation::snap_to(
                            "atlas-tabs",
                            iced::widget::scrollable::RelativeOffset { x: 1., y: 0. },
                        );
                    }
                    Remove if len > 1 => {
                        items.remove(*tab);
                        *tab = (*tab).min(items.len() - 1)
                    }
                    Save => {
                        // Membership alone must not freeze automatically generated branches.
                        if !*edited {
                            if *extra == c.data.universes.extra {
                                state.sheet = None;
                                return Task::none();
                            }
                            let mut next = c.data.clone();
                            next.universes.extra.clone_from(extra);
                            state.pending = true;
                            return self.persist_cinema(next, None, "Хронологии обновлены");
                        }
                        if name.trim().is_empty() {
                            *page = SettingsPage::Branches;
                            state.error = "Введите название вселенной".into();
                            return Task::none();
                        }
                        let mut names = HashSet::new();
                        if let Some(n) = items.iter().position(|b| {
                            !names.insert(b.name.trim().to_lowercase())
                                || b.name.trim().is_empty()
                                || b.works.is_empty() && b.titles.is_empty()
                        }) {
                            *tab = n;
                            *page = SettingsPage::Branches;
                            state.search.clear();
                            state.error =
                                "Укажите уникальное название и выберите хотя бы один тайтл".into();
                            return Task::none();
                        }
                        let mut next = c.data.clone();
                        next.universes.extra.clone_from(extra);
                        let view = next.universes.views.entry(*key).or_default();
                        // A temporarily detached chapter may still have branches in
                        // unavailable. Keep their scope so rejoining cannot duplicate them.
                        view.scope.extend(scope.iter().copied());
                        view.name = name.trim().to_owned();
                        view.branches = items.clone();
                        for branch in &mut view.branches {
                            branch.name = branch.name.trim().to_owned();
                        }
                        view.branches.extend(unavailable.iter().cloned());
                        state.pending = true;
                        return self.persist_cinema(next, None, "Настройки вселенной сохранены");
                    }
                    _ => {}
                }
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests;
