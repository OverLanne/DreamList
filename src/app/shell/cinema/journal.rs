use super::*;
use crate::storage::cinema::Runtime;
use crate::storage::cinema::{IssueKind, Profile, Visit};
use chrono::Months;
use iced::widget::column;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Premiere {
    #[default]
    All,
    Due,
    Soon,
    Unknown,
    Year,
}
impl Premiere {
    pub const ALL: [Self; 5] = [Self::All, Self::Due, Self::Soon, Self::Unknown, Self::Year];
    pub(super) fn matches(self, t: &Title) -> bool {
        if self == Self::All {
            return true;
        }
        if !t.upcoming {
            return false;
        }
        let today = Local::now().date_naive();
        match self {
            Self::All => true,
            Self::Due => t.premiere_due(today),
            Self::Soon => {
                t.premiere.len() > 4
                    && t.premiere_date()
                        .is_some_and(|d| (1..=30).contains(&(d - today).num_days()))
            }
            Self::Unknown => t.premiere_date().is_none(),
            Self::Year => t.premiere.len() == 4 && t.premiere_date().is_some(),
        }
    }
}
impl std::fmt::Display for Premiere {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::All => "Любая дата",
            Self::Due => "Пора проверить",
            Self::Soon => "В ближайшие 30 дней",
            Self::Unknown => "Дата неизвестна",
            Self::Year => "Известен только год",
        })
    }
}

#[derive(Clone, Debug)]
pub enum Command {
    Details,
    History,
    Correct(usize),
    Filter(Option<IssueKind>),
    Select(usize),
    Stats,
    Audit,
    Close,
    Discard,
    Stay,
    Undo,
    Save,
    RequestRemove(usize),
    Remove(usize),
    Open(Uuid),
    Note(text_editor::Action),
    ClearNote,
    Minutes(String),
    Date(String),
    Episode(u32),
    AllEpisodes(bool),
    EpisodePage(u32),

    Yearly(bool),
    Shift(i32),
    Page(usize),
    StatsScroll(f32),
}
impl From<Command> for Action {
    fn from(c: Command) -> Self {
        Action::Journal(c)
    }
}
fn send(c: Command) -> Message {
    msg(c.into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Entry,
    Details,
    History,
    Stats,
    Audit,
}
struct StatsSnapshot {
    films: u64,
    episodes: u64,
    repeats: u64,
    time: u64,
    missing: u64,
    rows: Vec<(Uuid, usize)>,
}

pub(super) struct Panel {
    stats: std::cell::OnceCell<StatsSnapshot>,
    history_order: std::cell::OnceCell<Vec<usize>>,
    tab: Tab,

    note: text_editor::Content,
    minutes: String,
    date: String,
    excluded: BTreeSet<u32>,
    select_all: bool,
    offset: u32,
    time_edited: bool,
    repeat: bool,
    undated: Vec<(u32, u32)>,
    correction: Option<(usize, u32, u32, bool)>,
    period: NaiveDate,
    yearly: bool,
    page: usize,
    stats_offset: f32,
    issues: Vec<(Uuid, IssueKind, String)>,
    filter: Option<IssueKind>,
    selected: usize,
    pub(super) dirty: bool,
    pub(super) confirm: bool,
    deleting: Option<usize>,
}
// Older profiles stored comma-separated names. A trailing newline marks
// row-based entries even when there is only one title containing a comma.
pub(super) fn alias_rows(s: &str) -> Vec<String> {
    if s.contains('\n') {
        s.lines().map(str::to_owned).collect()
    } else {
        s.split(',').map(|a| a.trim().to_owned()).collect()
    }
}
pub(super) fn encode_aliases(rows: &[String]) -> String {
    rows.iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .fold(String::new(), |mut out, name| {
            out.push_str(name);
            out.push('\n');
            out
        })
}
fn parse_minutes(input: &str) -> Result<Option<Runtime>, &'static str> {
    if input.trim().is_empty() {
        Ok(None)
    } else {
        input.parse().map(Some)
    }
}
type Lengths = (Option<Runtime>, BTreeMap<u32, Runtime>);
pub(super) fn parse_lengths(
    input: &str,
    rows: &BTreeMap<u32, String>,
    t: &Title,
) -> Result<Lengths, (Option<u32>, &'static str)> {
    let minutes = parse_minutes(input).map_err(|e| (None, e))?;
    let mut lengths = BTreeMap::new();
    if !t.film {
        for (&n, value) in rows {
            if n == 0 || t.episodes.is_some_and(|total| n > total) {
                return Err((
                    Some(n),
                    "Серия за пределами сезона. Сбросьте её длительность или исправьте число серий.",
                ));
            }
            let duration = value.parse::<Runtime>().map_err(|e| (Some(n), e))?;
            lengths.insert(n, duration);
        }
    }
    Ok((minutes, lengths))
}
const STRIP_SIZE: u32 = 8;
impl Panel {
    pub(super) fn invalidate_views(&mut self) {
        self.stats.take();
        self.history_order.take();
    }

    fn reset_feed(&mut self) -> Task<Message> {
        self.stats.take();
        self.stats_offset = 0.;
        iced::widget::operation::snap_to(
            iced::widget::Id::new(STATS_FEED),
            iced::widget::scrollable::RelativeOffset::START,
        )
    }

    fn stats(&self, data: &Cinema) -> &StatsSnapshot {
        self.stats.get_or_init(|| {
            let mut rows = vec![];
            let (mut films, mut episodes, mut repeats, mut time, mut missing) =
                (0u64, 0u64, 0u64, 0u64, 0u64);
            for (id, profile) in &data.journal {
                if data.catalog.trash.contains(id) || !data.titles.contains_key(id) {
                    continue;
                }
                for (index, v) in profile.history.iter().enumerate() {
                    if v.date.year() != self.period.year()
                        || !self.yearly && v.date.month() != self.period.month()
                    {
                        continue;
                    }
                    if v.film {
                        films += 1
                    } else {
                        episodes += v.count()
                    }
                    if v.repeat {
                        repeats += v.count()
                    }
                    let (ticks, unknown) = v.timing(profile);
                    time += ticks;
                    missing += unknown;
                    rows.push((*id, index));
                }
            }

            rows.sort_by_cached_key(|(id, index)| {
                std::cmp::Reverse(data.journal[id].history[*index].date)
            });
            StatsSnapshot {
                films,
                episodes,
                repeats,
                time,
                missing,
                rows,
            }
        })
    }

    pub(super) fn restore(mut self, c: &mut State) -> Task<Message> {
        let mut task = Task::none();
        if self.tab == Tab::Audit {
            self.issues = c.data.check_titles(Local::now().date_naive());
            if !self.issues.iter().any(|(_, k, _)| Some(*k) == self.filter) {
                self.filter = None;
            }
            self.selected = self.selected.min(self.filtered().count().saturating_sub(1));
            self.page = self.selected / PAGE;
        } else if self.tab == Tab::Stats && self.stats_offset > 0. {
            // Opening a card unmounts the scrollable. Restore its physical offset
            // along with the virtual window, even when returning mid-row.
            let count = self.stats(&c.data).rows.len();
            self.stats_offset = self
                .stats_offset
                .min(count.saturating_sub(1) as f32 * FEED_ROW);
            task = iced::widget::operation::scroll_to(
                STATS_FEED,
                iced::widget::scrollable::AbsoluteOffset {
                    x: 0.,
                    y: self.stats_offset,
                },
            );
        }
        c.panel = Some(self);
        task
    }
    fn filtered(&self) -> impl Iterator<Item = &(Uuid, IssueKind, String)> {
        self.issues
            .iter()
            .filter(|(_, k, _)| self.filter.is_none_or(|v| v == *k))
    }
    fn new(tab: Tab, c: &State) -> Self {
        let today = Local::now().date_naive();
        let t = c.current.and_then(|id| c.data.titles.get(&id));
        let profile = t.and_then(|t| c.data.journal.get(&t.id));
        let undated = if tab == Tab::History
            && let Some(t) = t
        {
            Profile::undated(t, profile.map_or(&[], |p| p.history.as_slice()))
        } else {
            Vec::new()
        };
        Self {
            tab,
            stats: Default::default(),
            history_order: Default::default(),

            note: text_editor::Content::with_text(profile.map_or("", |p| &p.note)),
            minutes: profile
                .and_then(|p| p.minutes)
                .map(|v| v.to_string())
                .unwrap_or_default(),
            date: today.format("%d.%m.%Y").to_string(),
            excluded: BTreeSet::new(),
            select_all: true,
            offset: 0,
            time_edited: false,
            undated,
            correction: None,
            repeat: true,
            period: today.with_day(1).unwrap(),
            yearly: false,
            page: 0,
            stats_offset: 0.,
            filter: None,
            selected: 0,
            issues: if tab == Tab::Audit {
                c.data.check_titles(today)
            } else {
                vec![]
            },
            dirty: false,
            confirm: false,
            deleting: None,
        }
    }
    // Only store deviations from the current all/none selection. The cost is
    // independent of season length, including for the unbounded progress counter.
    fn spans(&self, lo: u32, hi: u32) -> Vec<(u32, u32, bool)> {
        let mut spans: Vec<(u32, u32, bool)> = Vec::new();
        let mut push = |a: u32, b: u32, on: bool| {
            if let Some((_, end, selected)) = spans.last_mut()
                && *selected == on
            {
                *end = b
            } else {
                spans.push((a, b, on));
            }
        };
        let mut cursor = lo;
        for &n in self.excluded.range(lo..=hi) {
            if cursor < n {
                push(cursor, n - 1, self.select_all);
            }
            push(n, n, !self.select_all);
            if n == hi {
                return spans;
            }
            cursor = n + 1;
        }
        push(cursor, hi, self.select_all);
        spans
    }
    fn changes(&self, profile: &Profile) -> Result<Vec<(Visit, bool)>, &'static str> {
        let (index, lo, hi, film) = self.correction.ok_or("Выберите запись")?;
        let source = profile.history.get(index);
        let mut updated = source.cloned().unwrap_or_else(|| Visit {
            replay: None,
            first: lo,
            last: hi,
            film,
            date: Local::now().date_naive(),
            repeat: false,
            minutes: profile.minutes,
            custom_time: false,
        });
        if self.time_edited {
            updated.minutes = parse_minutes(&self.minutes)?;
            updated.custom_time = updated.minutes.is_some();
            if !updated.custom_time {
                updated.minutes = profile.minutes;
            }
        }
        let mut entries = Vec::new();
        for (first, last, on) in self.spans(lo, hi) {
            let v = if on {
                &updated
            } else if let Some(old) = source {
                old
            } else {
                continue;
            };
            entries.push((
                Visit {
                    first,
                    last,
                    ..v.clone()
                },
                on,
            ));
        }
        if !entries.iter().any(|(_, on)| *on) {
            return Err("Выберите хотя бы одну серию");
        }
        Ok(entries)
    }
    fn save(&self, profile: &mut Profile) -> Result<(), &'static str> {
        match self.tab {
            Tab::Details => {
                profile.note = self.note.text().trim_end().into();
            }
            Tab::Entry => {
                let date = NaiveDate::parse_from_str(self.date.trim(), "%d.%m.%Y")
                    .ok()
                    .filter(|d| d.year() > 0 && *d <= Local::now().date_naive())
                    .ok_or("Нужна дата просмотра не позднее сегодняшней в формате ДД.ММ.ГГГГ")?;
                let index = self.correction.ok_or("Выберите запись")?.0;
                let changes = self.changes(profile)?;
                if !self.time_edited && profile.history.get(index).is_some_and(|v| v.date == date) {
                    return Ok(());
                }
                let entries = changes.into_iter().map(|(mut v, selected)| {
                    if selected {
                        v.date = date;
                    }
                    v
                });
                if index < profile.history.len() {
                    profile.history.splice(index..=index, entries);
                } else {
                    profile.history.extend(entries);
                }
            }
            _ => return Err("Выберите карточку"),
        }
        Ok(())
    }
}

pub(super) struct Undo {
    pub(super) owner: Uuid,
    title: Title,
    profile: Option<Profile>,
}
pub(super) fn undo_button(c: &State, size: u16) -> Element<'static, Message> {
    let name = &c.undo.as_ref().unwrap().title.name;
    toolbar_icon(
        format!("Отменить последнее изменение · {name}"),
        Icon::Undo,
        Command::Undo.into(),
        false,
        size,
    )
}
impl State {
    pub(super) fn prepare_change(&mut self, next: &mut Cinema, cover: bool) {
        self.pending_undo = None;
        if self.undoing {
            return;
        }
        let simple = !cover
            && next.catalog == self.data.catalog
            && next.season_numbers == self.data.season_numbers;
        for (&id, t) in &next.titles {
            let Some(old) = self.data.titles.get(&id) else {
                if t.seen > 0 || t.watched_films() > 0 && t.film {
                    let mut empty = t.clone();
                    empty.set_viewing_status(PLANNED);
                    if !t.film {
                        empty.set_series_progress(0, t.episodes);
                    }
                    next.journal.entry(id).or_default().progress(&empty, t);
                }
                continue;
            };
            if t == old && next.journal.get(&id) == self.data.journal.get(&id) {
                continue;
            }
            if !t.replay_ready()
                && let Some(p) = next.journal.get_mut(&id)
            {
                p.replay_active = false;
            }
            if t.viewing_changed(old) {
                let p = next.journal.entry(id).or_default();
                p.progress(old, t);
                if *p == Profile::default() {
                    next.journal.remove(&id);
                }
            }
            if simple {
                self.pending_undo = Some(Undo {
                    owner: self.current.unwrap_or(id),
                    title: old.clone(),
                    profile: self.data.journal.get(&id).cloned(),
                });
            }
        }
    }
    pub(super) fn saved_panel(&mut self) {
        if let Some(p) = self.panel.take()
            && matches!(p.tab, Tab::History | Tab::Entry)
        {
            self.panel = Some(Panel::new(Tab::History, self));
        }
    }
}

impl Shell {
    pub(super) fn journal_action(&mut self, cmd: Command) -> Task<Message> {
        use Command::*;
        let c = &mut self.cinema;
        if c.draft.is_some() || c.trash_confirmation.is_some() {
            return Task::none();
        }
        if matches!(cmd, Details | History | Stats | Audit | Close | Discard) {
            c.error.clear();
        }
        if let Some(i) = c.panel.as_ref().and_then(|p| p.deleting) {
            match cmd {
                Close | Stay => {
                    c.panel.as_mut().unwrap().deleting = None;
                    c.error.clear();
                    return Task::none();
                }
                Remove(index) if index == i => {}
                _ => return Task::none(),
            }
        } else if matches!(cmd, Remove(_)) {
            return Task::none();
        }
        if matches!(cmd, Save)
            && !c
                .panel
                .as_ref()
                .is_some_and(|p| matches!(p.tab, Tab::Entry | Tab::Details))
        {
            return Task::none();
        }
        if matches!(cmd, Save | Remove(_) | Undo) {
            let id = if matches!(cmd, Undo) {
                c.undo.as_ref().map(|u| u.title.id)
            } else {
                c.current
            };
            let Some(id) = id else { return Task::none() };
            if c.data.needs_link_upgrade()
                || !self.reserve_optimization_item(OptimizationItem::Title(id))
            {
                return Task::none();
            }
            let c = &mut self.cinema;
            let mut next = c.data.clone();
            let Some(t) = next.titles.get_mut(&id) else {
                return Task::none();
            };
            if matches!(cmd, Undo) {
                let u = c.undo.as_ref().unwrap();
                *t = u.title.clone();
                if let Some(p) = &u.profile {
                    next.journal.insert(id, p.clone());
                } else {
                    next.journal.remove(&id);
                }
                c.undoing = true;
                return self.persist_cinema(next, None, "Последнее изменение отменено");
            }
            let Some(panel) = &c.panel else {
                return Task::none();
            };
            let profile = next.journal.entry(id).or_default();
            if let Remove(i) = cmd {
                if panel.deleting != Some(i) || i >= profile.history.len() {
                    return Task::none();
                }
                profile.history.remove(i);
            } else if let Err(e) = panel.save(profile) {
                c.panel.as_mut().unwrap().confirm = false;
                return self.cinema_form_error(e);
            }
            if profile == &Profile::default() {
                next.journal.remove(&id);
            }
            if next.journal.get(&id) == c.data.journal.get(&id) {
                c.saved_panel();
                c.error.clear();
                return Task::none();
            }
            return self.persist_cinema(
                next,
                None,
                if matches!(cmd, Remove(_)) {
                    "Запись удалена"
                } else {
                    "Запись сохранена"
                },
            );
        }
        match cmd {
            Audit => {
                if self.nav.saving || self.nav.dirty {
                    return Task::none();
                }
                self.nav.request(Intent::Close);
                self.settings_backdrop = None;
                c.panel = Some(Panel::new(Tab::Audit, c));
            }
            Stats => c.panel = Some(Panel::new(Tab::Stats, c)),
            Details | History if c.current.is_some() => {
                c.reset_episode_panel();
                c.panel = Some(Panel::new(
                    if matches!(cmd, Details) {
                        Tab::Details
                    } else {
                        Tab::History
                    },
                    c,
                ));
            }
            Open(id) => {
                if matches!(
                    c.panel.as_ref().map(|p| p.tab),
                    Some(Tab::Stats | Tab::Audit)
                ) {
                    c.return_panel = c.panel.take();
                } else {
                    c.panel = None;
                }
                self.nav.request(Intent::Page(super::Page::Cinema));
                return self.update(Message::Cinema(Action::Open(id)));
            }
            RequestRemove(i) => {
                if let Some(p) = &mut c.panel
                    && !p.confirm
                    && (p.tab == Tab::History
                        || p.tab == Tab::Entry && p.correction.is_some_and(|entry| entry.0 == i))
                    && c.current
                        .and_then(|id| c.data.journal.get(&id))
                        .is_some_and(|profile| i < profile.history.len())
                {
                    p.deleting = Some(i);
                    c.error.clear();
                }
            }
            Correct(i) if c.panel.as_ref().is_some_and(|p| p.tab == Tab::History) => {
                let Some(t) = c.current.and_then(|id| c.data.titles.get(&id)) else {
                    return Task::none();
                };
                let history = c
                    .data
                    .journal
                    .get(&t.id)
                    .map_or(&[][..], |p| p.history.as_slice());
                let mut form = Panel::new(Tab::Entry, c);
                let (first, last, film) = if let Some(v) = history.get(i) {
                    form.date = v.date.format("%d.%m.%Y").to_string();
                    form.minutes = v.minutes.map(|n| n.to_string()).unwrap_or_default();
                    form.repeat = v.repeat;
                    (v.first, v.last, v.film)
                } else if let Some(&(a, b)) = c
                    .panel
                    .as_ref()
                    .and_then(|p| p.undated.get(i - history.len()))
                {
                    form.repeat = false;
                    form.date.clear();
                    (a, b, t.film)
                } else {
                    return Task::none();
                };
                form.correction = Some((i, first, last, film));
                if !film
                    && !history.get(i).is_some_and(|v| v.custom_time)
                    && let Some(profile) = c.data.journal.get(&t.id)
                    && profile.episode_minutes.range(first..=last).next().is_some()
                {
                    form.minutes = if first == last {
                        profile.episode_minutes[&first].to_string()
                    } else {
                        String::new()
                    };
                }
                c.panel = Some(form);
            }
            Discard => {
                c.panel = c
                    .panel
                    .as_ref()
                    .filter(|p| p.tab == Tab::Entry)
                    .map(|_| Panel::new(Tab::History, c))
            }
            _ => {
                let Some(p) = &mut c.panel else {
                    return Task::none();
                };
                match cmd {
                    Close if p.confirm => p.confirm = false,
                    Close if p.dirty => p.confirm = true,
                    Close if p.tab == Tab::Entry => c.panel = Some(Panel::new(Tab::History, c)),
                    Close => c.panel = None,
                    Filter(v) => {
                        p.filter = v;
                        p.selected = 0;
                        p.page = 0;
                    }
                    Select(i) => {
                        p.selected = i;
                        p.page = i / PAGE;
                    }
                    Stay => p.confirm = false,
                    Note(a) => {
                        p.dirty |= a.is_edit();
                        p.note.perform(a);
                    }
                    Minutes(v) => {
                        p.minutes = v;
                        p.time_edited = true;
                        p.dirty = true;
                    }
                    ClearNote => {
                        p.note = text_editor::Content::new();
                        p.dirty = true;
                    }
                    Date(v) => {
                        p.date = v;
                        p.dirty = true;
                    }
                    Episode(n) => {
                        if let Some((_, lo, hi, false)) = p.correction
                            && (lo..=hi).contains(&n)
                            && !p.excluded.remove(&n)
                        {
                            p.excluded.insert(n);
                        }
                    }
                    AllEpisodes(on) => {
                        p.select_all = on;
                        p.excluded.clear();
                    }
                    EpisodePage(offset) => {
                        if let Some((_, lo, hi, _)) = p.correction
                            && offset <= hi - lo
                        {
                            p.offset = offset;
                        }
                    }
                    StatsScroll(y) if p.tab == Tab::Stats => p.stats_offset = y,
                    Yearly(v) if p.yearly != v => {
                        p.period = p.period.min(Local::now().date_naive().with_day(1).unwrap());
                        p.yearly = v;
                        return p.reset_feed();
                    }
                    Shift(dir) => {
                        let step = Months::new(if p.yearly { 12 } else { 1 });
                        if let Some(d) = if dir < 0 {
                            p.period.checked_sub_months(step)
                        } else {
                            p.period.checked_add_months(step)
                        } {
                            let today = Local::now().date_naive();
                            if d.year() > 0 && (d <= today || p.yearly && d.year() == today.year())
                            {
                                p.period = d;
                                return p.reset_feed();
                            }
                        }
                    }
                    Page(v) => {
                        p.page = v;
                        p.selected = v * PAGE;
                    }
                    _ => {}
                }
            }
        }
        Task::none()
    }
}

const STATS_FEED: &str = "journal-stats-feed";
const FEED_ROW: f32 = 80.;

// Keep the full scroll extent while mounting only the visible rows and a buffer.
// The feed is always shorter than the 548 px statistics panel.
fn feed_window(count: usize, row: usize) -> crate::ui::virtual_rows::Rows {
    let offset = row.min(count.saturating_sub(1)) as f32 * FEED_ROW;
    crate::ui::virtual_rows::visible(count, 0., offset, 548. + FEED_ROW, FEED_ROW)
}

const PAGE: usize = 12;
fn action(label: impl Into<String>, cmd: Command, on: bool) -> Element<'static, Message> {
    btn(label, cmd.into(), on)
}
fn hint(s: impl Into<String>, light: bool) -> Element<'static, Message> {
    text(s.into()).size(13).color(tokens::muted(light)).into()
}
fn duration(ticks: u64) -> String {
    let seconds = ticks * 6;
    let mut parts = Vec::new();
    if seconds >= 3600 {
        parts.push(format!("{} ч", seconds / 3600));
    }
    if !(seconds / 60).is_multiple_of(60) || seconds == 0 {
        parts.push(format!("{} мин", seconds / 60 % 60));
    }
    if !seconds.is_multiple_of(60) {
        parts.push(format!("{} с", seconds % 60));
    }
    parts.join(" ")
}
fn item(v: &Visit) -> String {
    if v.film {
        "Фильм".into()
    } else if v.first == v.last {
        format!("Серия {}", v.first)
    } else {
        format!("Серии {}–{}", v.first, v.last)
    }
}
fn delete_button(cmd: Command) -> Element<'static, Message> {
    button(
        row![
            Icon::Discard
                .view()
                .width(15)
                .height(15)
                .style(|theme: &iced::Theme, _| iced::widget::svg::Style {
                    color: Some(theme.palette().danger)
                }),
            text("Удалить").size(14)
        ]
        .spacing(7)
        .align_y(iced::Alignment::Center),
    )
    .padding([8, 12])
    .on_press(send(cmd))
    .style(|t, s| {
        let mut b = tokens::control(t, s, false, false);
        b.text_color = t.palette().danger;
        b.background = Some(
            b.text_color
                .scale_alpha(if s == button::Status::Hovered {
                    0.2
                } else {
                    0.09
                })
                .into(),
        );
        b
    })
    .into()
}
fn primary(label: &'static str, cmd: Command) -> Element<'static, Message> {
    button(text(label).size(14))
        .padding([8, 14])
        .style(|t, s| {
            let mut b = tokens::control(t, s, true, false);
            b.text_color = t.palette().primary;
            b.background = Some(
                b.text_color
                    .scale_alpha(if s == button::Status::Hovered {
                        0.24
                    } else {
                        0.13
                    })
                    .into(),
            );
            b
        })
        .on_press(send(cmd))
        .into()
}
const MONTHS: [&str; 12] = [
    "Январь",
    "Февраль",
    "Март",
    "Апрель",
    "Май",
    "Июнь",
    "Июль",
    "Август",
    "Сентябрь",
    "Октябрь",
    "Ноябрь",
    "Декабрь",
];
fn day(d: NaiveDate, long: bool) -> String {
    let month = [
        "янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек",
    ][d.month0() as usize];
    if long {
        format!("{} {month} {}", d.day(), d.year())
    } else {
        format!("{:02} {month}", d.day())
    }
}
fn elapsed(v: &Visit, p: &Profile) -> String {
    let (time, missing) = v.timing(p);
    if missing == v.count() {
        "—".into()
    } else if missing > 0 {
        format!("{} + ?", duration(time))
    } else {
        duration(time)
    }
}
fn detail(v: &Visit, light: bool) -> Element<'static, Message> {
    row![
        text(item(v)).size(14),
        v.repeat
            .then(|| text("· повтор").size(14).color(episodes::purple(light)))
    ]
    .spacing(6)
    .into()
}
fn marker(repeat: bool, light: bool, index: usize, len: usize) -> Element<'static, Message> {
    let color = if repeat {
        episodes::purple(light)
    } else {
        tokens::accent(light)
    };
    let line = |visible: bool| {
        container(Space::new())
            .width(2)
            .height(Fill)
            .style(move |_| {
                if !visible {
                    return iced::widget::container::Style::default();
                }
                iced::widget::container::Style::default()
                    .background(tokens::muted(light).scale_alpha(0.32))
            })
    };
    column![
        line(index > 0),
        container(Space::new()).width(8).height(8).style(move |_| {
            iced::widget::container::Style::default()
                .background(color)
                .border(iced::border::rounded(4))
        }),
        line(index + 1 < len)
    ]
    .height(Fill)
    .align_x(iced::Alignment::Center)
    .into()
}
fn audit<'a>(p: &'a Panel, data: &'a Cinema, light: bool) -> Element<'a, Message> {
    use Command::*;
    use IssueKind::*;
    let name = |k| match k {
        Links => "Связи",
        Progress => "Прогресс",
        Release => "Выпуск",
        Duplicate => "Дубликаты",
    };
    let glyph = |k| {
        if k == Links {
            Icon::Links
        } else {
            Icon::Warning
        }
        .view()
        .width(17)
        .height(17)
        .style(move |_, _| iced::widget::svg::Style {
            color: Some(if light {
                iced::Color::from_rgb8(165, 90, 15)
            } else {
                iced::Color::from_rgb8(245, 187, 99)
            }),
        })
    };
    let mut top = column![row![
        text(format!(
            "Проверено карточек · {}",
            data.active_titles().count()
        ))
        .size(14)
        .color(tokens::accent(light)),
        Space::new().width(Fill),
        hint(format!("Замечаний · {}", p.issues.len()), light)
    ]]
    .spacing(14);
    let issues: Vec<_> = p.filtered().collect();
    let Some(&(id, k, ref reason)) = issues.get(p.selected).copied() else {
        return top.push(text("Замечаний нет")).into();
    };
    let mut tabs = row![action(
        format!("Все · {}", p.issues.len()),
        Filter(None),
        p.filter.is_none()
    )]
    .spacing(6);
    for kind in [Links, Progress, Release, Duplicate] {
        let n = p.issues.iter().filter(|(_, k, _)| *k == kind).count();
        if n > 0 {
            tabs = tabs.push(action(
                format!("{} · {n}", name(kind)),
                Filter(Some(kind)),
                p.filter == Some(kind),
            ));
        }
    }
    let mut list = column![].spacing(5);
    for (i, &&(id, k, ref reason)) in issues.iter().enumerate().skip(p.page * PAGE).take(PAGE) {
        let selected = i == p.selected;
        let title = &data.titles[&id].name;
        let clip = |s: &str, size| shorten_at(s, 305., size).unwrap_or_else(|| s.into());
        let row = row![
            glyph(k),
            column![
                text(clip(title, 14.)).size(14),
                hint(clip(reason, 13.), light)
            ]
            .width(Fill)
            .spacing(4),
            Icon::ChevronRight.view().width(14).height(14)
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);
        list = list.push(
            button(row)
                .width(Fill)
                .padding(10)
                .style(move |t, s| {
                    let mut b = tokens::control(t, s, selected, false);
                    if selected {
                        b.background = Some(t.palette().primary.scale_alpha(0.09).into());
                        b.border.color = t.palette().primary.scale_alpha(0.35);
                    } else if s == button::Status::Active {
                        b.background = None;
                    }
                    b.text_color = t.palette().text;
                    b
                })
                .on_press(send(Select(i))),
        );
    }
    let t = &data.titles[&id];
    let mut info = column![
        text(&t.name).size(18),
        text(reason).size(14),
        status_badge(t.status),
        hint(
            if t.film {
                "Фильм".into()
            } else {
                format!("{} серий", progress(t))
            },
            light
        )
    ]
    .spacing(12);
    if !t.premiere.is_empty() {
        info = info.push(hint(format!("Премьера · {}", t.premiere), light));
    }
    let i = p.selected;
    let controls = row![
        framed_icon(
            "Предыдущее замечание",
            Icon::Earlier,
            i.checked_sub(1).map(|v| send(Select(v))),
            false
        ),
        Space::new().width(Fill),
        primary("Открыть карточку", Open(id)),
        Space::new().width(Fill),
        framed_icon(
            "Следующее замечание",
            Icon::Next,
            (i + 1 < issues.len()).then(|| send(Select(i + 1))),
            false
        )
    ]
    .align_y(iced::Alignment::Center);
    let right = container(
        column![
            row![
                glyph(k),
                hint(name(k), light),
                Space::new().width(Fill),
                hint(format!("{} / {}", i + 1, issues.len()), light)
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            scrollable(
                container(info)
                    .padding(iced::Padding::ZERO.right(12))
                    .width(Fill)
            )
            .height(Fill),
            controls
        ]
        .spacing(12),
    )
    .padding(16)
    .style(tokens::card_frame)
    .width(iced::Length::FillPortion(4))
    .height(Fill);
    top = top.push(tabs).push(
        row![
            scrollable(
                container(list)
                    .width(Fill)
                    .padding(iced::Padding::ZERO.right(12))
            )
            .height(Fill)
            .width(iced::Length::FillPortion(5)),
            right
        ]
        .spacing(14),
    );
    top.into()
}
fn page_nav(page: usize, len: usize) -> Element<'static, Message> {
    let pages = len.div_ceil(PAGE).max(1);
    if pages == 1 {
        return Space::new().into();
    }
    row![
        (page > 0).then(|| action("Назад", Command::Page(page - 1), false)),
        Space::new().width(Fill),
        text(format!("{} / {pages}", page + 1)).size(13),
        Space::new().width(Fill),
        (page + 1 < pages).then(|| action("Далее", Command::Page(page + 1), false))
    ]
    .align_y(iced::Alignment::Center)
    .into()
}
impl Shell {
    pub(super) fn journal_panel<'a>(&'a self, p: &'a Panel) -> Element<'a, Message> {
        use Command::*;
        let c = &self.cinema;
        let data = &c.data;
        let t = c.current.and_then(|id| data.titles.get(&id));
        let light = self.light_theme;
        let history = t
            .and_then(|title| data.journal.get(&title.id))
            .map_or(&[][..], |profile| profile.history.as_slice());
        let heading = match p.tab {
            _ if p.deleting.is_some() => "Удалить запись?",
            Tab::Entry => "Изменить запись",
            Tab::Details => "Личная заметка",
            Tab::History => "История просмотра",
            Tab::Stats => "Статистика просмотров",
            Tab::Audit => "Проверка кинотеки",
        };
        let mut header = row![text(heading).size(21), Space::new().width(Fill)]
            .spacing(8)
            .align_y(iced::Alignment::Center);
        if p.tab == Tab::History
            && p.deleting.is_none()
            && !p.dirty
            && c.undo.as_ref().is_some_and(|u| Some(u.owner) == c.current)
        {
            header = header.push(undo_button(c, 32));
        }
        header = header.push(icon("Закрыть", Icon::Close, Close.into()));
        let mut body = column![].spacing(12);
        if let Some(t) = t
            && (p.tab == Tab::History || p.deleting.is_some() || p.confirm && p.tab == Tab::Entry)
        {
            body = body.push(text(&t.name).size(16).color(tokens::accent(light)));
        }
        let mut footer = column![].spacing(8);
        if let Some(i) = p.deleting
            && let Some(v) = history.get(i)
        {
            body=body.push(row![detail(v,light),hint(day(v.date,true),light)].spacing(10))
                .push(hint(if v.replay.is_some(){"Запись и отметка этого перепросмотра исчезнут. Первый просмотр сохранится."}else if v.repeat{"Этот повтор исчезнет из истории и статистики. Основной прогресс сохранится."}else{"Дата и время просмотра исчезнут из статистики. В истории останется отметка без даты."},light));
            footer = footer.push(
                row![
                    Space::new().width(Fill),
                    action("Отмена", Stay, false),
                    delete_button(Remove(i))
                ]
                .spacing(8),
            );
        } else if p.confirm {
            body = body.push(text("Сохранить изменения перед закрытием?"));
            footer = footer.push(
                row![
                    action("Продолжить", Stay, false),
                    Space::new().width(Fill),
                    action("Не сохранять", Discard, false),
                    action("Сохранить", Save, true)
                ]
                .spacing(8),
            );
        } else {
            match p.tab {
                Tab::Details => {
                    let title = t.unwrap();
                    let info = column![
                        self.poster(title, 102., 144., 9.),
                        text(&title.name).size(16),
                        hint(&title.description, light)
                    ]
                    .spacing(10);
                    let editor = text_editor(&p.note)
                        .placeholder("Что запомнилось?")
                        .height(Fill)
                        .padding(12)
                        .size(15)
                        .style(tokens::note_input)
                        .on_action(|a| send(Note(a)));
                    let note = column![
                        row![
                            Icon::FileText.view().width(17).height(17),
                            text("Моя заметка").size(15),
                            Space::new().width(Fill),
                            icon("Очистить заметку", Icon::Clear, ClearNote.into())
                        ]
                        .align_y(iced::Alignment::Center)
                        .spacing(8),
                        editor,
                        row![Space::new().width(Fill), primary("Сохранить", Save)]
                    ]
                    .spacing(10);
                    body = body.push(
                        row![
                            scrollable(
                                container(info)
                                    .padding(iced::Padding::ZERO.right(13))
                                    .width(Fill)
                            )
                            .width(iced::Length::FillPortion(2))
                            .height(Fill),
                            container(note)
                                .style(tokens::card_frame)
                                .width(iced::Length::FillPortion(3))
                                .height(Fill)
                                .padding(14)
                        ]
                        .spacing(14),
                    );
                }
                Tab::Entry => {
                    let (i, lo, hi, film) = p.correction.expect("selected history row");
                    let title = t.unwrap();
                    let empty = Profile::default();
                    let profile = data.journal.get(&title.id).unwrap_or(&empty);
                    let d = NaiveDate::parse_from_str(p.date.trim(), "%d.%m.%Y").ok();
                    let date_box = container(
                        text(d.map_or_else(|| "—".to_owned(), |d| day(d, false)))
                            .size(14)
                            .color(tokens::accent(light)),
                    )
                    .center_x(70)
                    .center_y(54)
                    .style(tokens::card_frame);
                    let kind = if p.repeat {
                        "Пересмотр"
                    } else {
                        "Первый просмотр"
                    };
                    body = body.push(
                        row![
                            date_box,
                            column![text(&title.name).size(16), hint(kind, light)]
                                .spacing(5)
                                .width(Fill)
                        ]
                        .spacing(12)
                        .align_y(iced::Alignment::Center),
                    );
                    if !film {
                        let count = hi - lo + 1;
                        let selected = if p.select_all {
                            count - p.excluded.len() as u32
                        } else {
                            p.excluded.len() as u32
                        };
                        let mut heading = row![
                            text("Какие серии изменить?").size(14),
                            Space::new().width(Fill),
                            hint(format!("{selected} из {count}"), light)
                        ]
                        .spacing(8)
                        .align_y(iced::Alignment::Center);
                        if count > 1 {
                            heading = heading.push(action(
                                if selected == count {
                                    "Снять все"
                                } else {
                                    "Выбрать все"
                                },
                                AllEpisodes(selected != count),
                                false,
                            ));
                        }
                        let start = lo + p.offset;
                        let end = hi.min(start.saturating_add(STRIP_SIZE - 1));
                        let mut strip = row![].spacing(6).align_y(iced::Alignment::Center);
                        if count > STRIP_SIZE {
                            strip = strip.push(framed_icon(
                                "Предыдущие серии",
                                Icon::Earlier,
                                p.offset
                                    .checked_sub(STRIP_SIZE)
                                    .map(|off| send(EpisodePage(off))),
                                false,
                            ));
                        }
                        for n in start..=end {
                            let on = p.select_all != p.excluded.contains(&n);
                            let color = if !on {
                                tokens::muted(light)
                            } else if p.repeat {
                                episodes::purple(light)
                            } else {
                                tokens::accent(light)
                            };
                            let mark =
                                container(Space::new())
                                    .height(4)
                                    .width(Fill)
                                    .style(move |_| {
                                        container::Style::default()
                                            .background(color)
                                            .border(iced::border::rounded(2))
                                    });
                            let cell = button(
                                column![mark, text(n.to_string()).size(13).color(color)]
                                    .align_x(iced::Alignment::Center)
                                    .spacing(5),
                            )
                            .width(Fill)
                            .padding(6)
                            .on_press_maybe((count > 1).then(|| send(Episode(n))))
                            .style(move |t, s| {
                                let mut b = tokens::control(t, s, false, false);
                                if on {
                                    b.background = Some(
                                        color
                                            .scale_alpha(if s == button::Status::Hovered {
                                                0.21
                                            } else {
                                                0.1
                                            })
                                            .into(),
                                    );
                                }
                                b
                            });
                            let override_time = if p.time_edited && on {
                                parse_minutes(&p.minutes).ok().flatten()
                            } else {
                                None
                            };
                            let saved = history.get(i);
                            let minutes = override_time.or_else(|| {
                                if !(p.time_edited && on)
                                    && let Some(v) = saved
                                    && v.custom_time
                                {
                                    return v.minutes;
                                }
                                profile.episode_minutes.get(&n).copied().or_else(|| {
                                    if p.time_edited && on {
                                        profile.minutes
                                    } else {
                                        saved.and_then(|v| v.minutes).or(profile.minutes)
                                    }
                                })
                            });
                            let length = minutes.map_or_else(
                                || "Длительность не указана".into(),
                                |m| duration(m.ticks()),
                            );
                            strip = strip.push(link_hint(cell, format!("Серия {n} · {length}")));
                        }
                        if count > STRIP_SIZE {
                            strip = strip.push(framed_icon(
                                "Следующие серии",
                                Icon::Next,
                                (end < hi).then(|| send(EpisodePage(p.offset + STRIP_SIZE))),
                                false,
                            ));
                        }
                        body = body.push(heading).push(strip);
                    }
                    let mixed = !film
                        && !p.time_edited
                        && !history.get(i).is_some_and(|v| v.custom_time)
                        && lo < hi
                        && profile.episode_minutes.range(lo..=hi).next().is_some();
                    body = body.push(
                        row![
                            column![
                                hint("Дата просмотра", light),
                                text_input("ДД.ММ.ГГГГ", &p.date)
                                    .padding(9)
                                    .style(tokens::input)
                                    .on_input(|v| send(Date(v)))
                            ]
                            .spacing(6),
                            column![
                                hint(
                                    if film {
                                        "Минуты"
                                    } else {
                                        "Мин / серия"
                                    },
                                    light
                                ),
                                text_input(
                                    if mixed {
                                        "По сериям"
                                    } else {
                                        "По карточке"
                                    },
                                    &p.minutes
                                )
                                .padding(9)
                                .style(tokens::input)
                                .on_input(|v| send(Minutes(v)))
                            ]
                            .spacing(6)
                        ]
                        .spacing(14),
                    );
                    let total = match p.changes(profile) {
                        Ok(entries) => {
                            let (sum, missing) = entries
                                .iter()
                                .filter(|(_, on)| *on)
                                .map(|(v, _)| v.timing(profile))
                                .fold((0, 0), |(a, b), (c, d)| (a + c, b + d));
                            if sum == 0 {
                                "—".into()
                            } else if missing > 0 {
                                format!("{} + ?", duration(sum))
                            } else {
                                duration(sum)
                            }
                        }
                        Err(_) => "—".into(),
                    };
                    footer = footer.push(
                        row![
                            (i < history.len()).then(|| icon(
                                "Удалить всю запись",
                                Icon::Discard,
                                RequestRemove(i).into()
                            )),
                            text(total).size(16).color(tokens::accent(light)),
                            Space::new().width(Fill),
                            action("Отмена", Close, false),
                            primary("Сохранить", Save)
                        ]
                        .spacing(10)
                        .align_y(iced::Alignment::Center),
                    );
                }
                Tab::History => {
                    let title = t.unwrap();
                    // Keep original indices for edit/delete even when dates tie.
                    let order = p.history_order.get_or_init(|| {
                        let mut ids: Vec<_> = (0..history.len()).collect();
                        ids.sort_unstable_by_key(|&i| std::cmp::Reverse((history[i].date, i)));
                        ids
                    });
                    let len = order.len() + p.undated.len();
                    body = body.push(hint(
                        "Отметки просмотра сохраняются автоматически. Дату и время можно уточнить.",
                        light,
                    ));
                    if len == 0 {
                        body = body.push(hint("Просмотров пока нет.", light));
                    }
                    let mut entries = column![];
                    for (index, i) in order.iter().copied().chain(history.len()..len).enumerate() {
                        let v = history.get(i);
                        let label: Element<'_, Message> = if let Some(v) = v {
                            detail(v, light)
                        } else {
                            let (a, b) = p.undated[i - history.len()];
                            text(if title.film {
                                "Фильм".into()
                            } else if a == b {
                                format!("Серия {a}")
                            } else {
                                format!("Серии {a}–{b}")
                            })
                            .size(14)
                            .into()
                        };
                        let content = row![
                            Space::new().width(8),
                            column![
                                hint(
                                    v.map_or_else(|| "Без даты".into(), |v| day(v.date, true)),
                                    light
                                ),
                                label
                            ]
                            .spacing(4)
                            .width(Fill),
                            hint(
                                v.map_or_else(
                                    || "—".into(),
                                    |v| elapsed(v, &data.journal[&title.id])
                                ),
                                light
                            ),
                            icon("Изменить запись", Icon::Edit, Correct(i).into()),
                            v.filter(|v| v.replay.is_none()).map(|_| icon(
                                "Удалить запись из истории",
                                Icon::Discard,
                                RequestRemove(i).into()
                            ))
                        ]
                        .spacing(13)
                        .align_y(iced::Alignment::Center);
                        entries = entries.push(iced::widget::stack![
                            container(content).padding([9, 0]),
                            marker(v.is_some_and(|v| v.repeat), light, index, len)
                        ]);
                    }
                    body = body.push(entries);
                }
                Tab::Audit => {
                    body = body.push(audit(p, data, light));
                    footer = footer.push(page_nav(p.page, p.filtered().count()));
                }
                Tab::Stats => {
                    let label = if p.yearly {
                        p.period.year().to_string()
                    } else {
                        format!("{} {}", MONTHS[p.period.month0() as usize], p.period.year())
                    };
                    body = body.push(
                        row![
                            action("Месяц", Yearly(false), !p.yearly),
                            action("Год", Yearly(true), p.yearly),
                            Space::new().width(Fill),
                            icon("Назад", Icon::Earlier, Shift(-1).into()),
                            text(label),
                            icon("Вперёд", Icon::Next, Shift(1).into())
                        ]
                        .spacing(8)
                        .align_y(iced::Alignment::Center),
                    );
                    let stats = p.stats(data);
                    let rows = &stats.rows;
                    let metric = |title: &'static str, n: u64| {
                        row![
                            hint(title, light),
                            Space::new().width(Fill),
                            text(n.to_string()).size(16)
                        ]
                        .align_y(iced::Alignment::Center)
                    };
                    let summary = column![
                        row![
                            Icon::Clock.view().width(17).height(17),
                            hint("Время просмотра", light)
                        ]
                        .spacing(8),
                        text(duration(stats.time))
                            .size(28)
                            .color(tokens::accent(light)),
                        iced::widget::rule::horizontal(1),
                        metric("Серий", stats.episodes),
                        metric("Фильмов", stats.films),
                        metric("Из них повторно", stats.repeats),
                        Space::new().height(Fill),
                        hint(
                            if stats.missing == 0 {
                                "По записям в истории".to_string()
                            } else {
                                format!(
                                    "Без длительности — {}. Эти просмотры не входят в общее время.",
                                    stats.missing
                                )
                            },
                            light
                        )
                    ]
                    .spacing(16);
                    let mut feed = column![];
                    if rows.is_empty() {
                        feed = feed.push(hint("За этот период нет записей", light));
                    }
                    let len = rows.len();
                    const DAY_WIDTH: f32 = 59.;
                    const GAP: f32 = 12.;
                    let window = feed_window(len, (p.stats_offset / FEED_ROW) as usize);
                    feed = feed.push(Space::new().height(window.before));
                    for (relative, (id, visit)) in rows[window.start..window.end].iter().enumerate()
                    {
                        let index = window.start + relative;
                        let v = &data.journal[id].history[*visit];
                        let date = container(hint(day(v.date, false), light))
                            .center_x(DAY_WIDTH)
                            .padding([7, 0])
                            .style(tokens::card_frame);
                        let name = &data.titles[id].name;
                        let title = crate::ui::tooltip::hint(
                            container(text(name).size(15)).max_height(38).clip(true),
                            name,
                            tooltip::Position::Top,
                        );
                        let line = row![
                            date,
                            Space::new().width(8),
                            column![title, detail(v, light)].spacing(5).width(Fill),
                            hint(elapsed(v, &data.journal[id]), light)
                        ]
                        .spacing(GAP)
                        .align_y(iced::Alignment::Center);
                        let track = container(marker(v.repeat, light, index, len))
                            .padding(iced::Padding::ZERO.left(DAY_WIDTH + GAP));
                        feed = feed.push(
                            button(iced::widget::stack![
                                container(line).center_y(FEED_ROW),
                                track
                            ])
                            .width(Fill)
                            .padding([0, 6])
                            .on_press(send(Open(*id)))
                            .style(|t, s| {
                                let mut b = tokens::control(t, s, false, false);
                                b.text_color = t.palette().text;
                                if s == button::Status::Active {
                                    b.background = None;
                                }
                                b
                            }),
                        );
                    }
                    body = body.push(
                        row![
                            container(summary)
                                .width(234)
                                .height(Fill)
                                .padding(18)
                                .style(tokens::card_frame),
                            scrollable(
                                container(feed.push(Space::new().height(window.after)))
                                    .width(Fill)
                                    .padding(iced::Padding::ZERO.right(12))
                            )
                            .id(STATS_FEED)
                            .on_scroll(|v| send(StatsScroll(v.absolute_offset().y)))
                            .height(Fill)
                            .width(Fill)
                        ]
                        .spacing(14),
                    );
                }
            }
        }
        if !c.error.is_empty() {
            footer = footer.push(text(&c.error).size(13));
        }
        let frame = container(
            column![
                header,
                iced::widget::rule::horizontal(1),
                if matches!(p.tab, Tab::History | Tab::Entry) || p.confirm {
                    Element::from(
                        scrollable(
                            container(body)
                                .padding(iced::Padding::ZERO.right(12))
                                .width(Fill),
                        )
                        .height(Fill),
                    )
                } else {
                    Element::from(body.height(Fill))
                },
                (!matches!(p.tab, Tab::History | Tab::Stats)
                    || p.deleting.is_some()
                    || !c.error.is_empty())
                .then_some(footer)
            ]
            .spacing(12),
        )
        .padding(20)
        .width(if p.confirm {
            535
        } else {
            match p.tab {
                Tab::Audit | Tab::Stats => 810,
                Tab::Details => 735,
                Tab::Entry => 550,
                Tab::History => 606,
            }
        })
        .height((self.size.height - 60.).min(if p.deleting.is_some() {
            272.
        } else if p.confirm {
            210.
        } else {
            match p.tab {
                Tab::Details => 447.,
                Tab::Entry => {
                    if t.is_some_and(|t| t.film) {
                        300.
                    } else {
                        388.
                    }
                }
                Tab::History => 490.,
                _ => 548.,
            }
        }))
        .style(tokens::panel);
        let overlay = self.backdrop_with(frame.into(), send(Close));
        if c.current.is_some() {
            iced::widget::stack![self.title_overlay(), overlay].into()
        } else {
            overlay
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stats_scroll_preserves_extent_and_reaches_every_row() {
        let count = 1185;
        for row in 0..count {
            let window = feed_window(count, row);
            assert!((window.start..window.end).contains(&row));
            assert!(window.end - window.start <= 10);
            assert_eq!(
                window.before + (window.end - window.start) as f32 * FEED_ROW + window.after,
                count as f32 * FEED_ROW
            );
        }
        assert_eq!(feed_window(0, 400).end, 0);
    }
    #[test]
    fn journal_replay_pauses_in_background_and_stats_refresh_on_changes() {
        let mut shell = Shell::with_demo(false);
        shell.demo = true;
        shell.nav.page = super::Page::Cinema;
        shell.reduce = false;
        shell.system_reduce = false;
        let mut t = Title::new("Сериалы".into());
        t.film = false;
        t.set_series_progress(2, Some(2));
        let id = t.id;
        let mut next = shell.cinema.data.clone();
        next.catalog.ids.push(id);
        next.titles.insert(id, t);
        shell.cinema.prepare_change(&mut next, false);
        shell.cinema.replace_data(next);
        let _ = shell.update(msg(Action::Open(id)));
        let _ = shell.update(msg(Action::EpisodePanel(true)));
        assert!(shell.cinema.pulse_replay());
        let _ = shell.update(Message::WindowFocus(false));
        let _ = shell.update(msg(Action::ReplayPulse));
        assert!(!shell.cinema.replay_hint.active());
        let _ = shell.update(Message::WindowFocus(true));
        let _ = shell.update(msg(Action::ReplayPulse));
        assert!(shell.cinema.replay_hint.active());
        let _ = shell.update(msg(Action::EpisodePanel(false)));
        let _ = shell.update(msg(Action::Close));
        let _ = shell.update(send(Command::Stats));
        let episodes = |c: &State| c.panel.as_ref().unwrap().stats(&c.data).episodes;
        assert_eq!(episodes(&shell.cinema), 2);
        let _ = shell.update(send(Command::StatsScroll(13.)));
        assert_eq!(shell.cinema.panel.as_ref().unwrap().stats_offset, 13.);
        let _ = shell.update(send(Command::Shift(-1)));
        assert_eq!(shell.cinema.panel.as_ref().unwrap().stats_offset, 0.);
        assert_eq!(episodes(&shell.cinema), 0);
        let _ = shell.update(send(Command::Shift(1)));
        assert_eq!(episodes(&shell.cinema), 2);
        let _ = shell.update(send(Command::Yearly(true)));
        assert!(shell.cinema.panel.as_ref().unwrap().stats.get().is_none());
        assert_eq!(episodes(&shell.cinema), 2);
        let mut next = shell.cinema.data.clone();
        next.journal.clear();
        shell.cinema.replace_data(next);
        assert_eq!(episodes(&shell.cinema), 0);
    }

    #[test]
    fn journal_stats_restore_position_and_refresh_after_edits() {
        let mut shell = Shell::with_demo(false);
        shell.demo = true;
        shell.nav.page = super::Page::Cinema;
        let mut title = Title::new("Сериалы".into());
        title.film = false;
        title.set_series_progress(60, Some(60));
        let id = title.id;
        let mut data = shell.cinema.data.clone();
        data.catalog.ids.push(id);
        data.titles.insert(id, title);
        let profile = data.journal.entry(id).or_default();
        for n in 1..=60 {
            profile.history.push(Visit {
                first: n,
                last: n,
                date: Local::now().date_naive(),
                film: false,
                repeat: false,
                minutes: None,
                replay: None,
                custom_time: false,
            });
        }
        shell.cinema.replace_data(data);
        let _ = shell.update(send(Command::Stats));
        let y = 33. * FEED_ROW + 19.;
        let _ = shell.update(send(Command::StatsScroll(y)));
        for expected in [60, 0] {
            let _ = shell.update(send(Command::Open(id)));
            assert_eq!(shell.cinema.current, Some(id));
            if expected == 0 {
                let mut data = shell.cinema.data.clone();
                data.journal.clear();
                shell.cinema.replace_data(data);
            }
            let _ = shell.update(msg(Action::Close));
            let p = shell.cinema.panel.as_ref().unwrap();
            assert_eq!(p.stats_offset, if expected == 0 { 0. } else { y });
            assert_eq!(p.stats(&shell.cinema.data).rows.len(), expected);
        }
    }

    #[test]
    fn journal_records_created_titles_and_same_count_changes() {
        let mut state = State::default();
        let mut t = Title::new("Сериалы".into());
        t.film = false;
        t.set_series_progress(2, None);
        let id = t.id;
        let mut next = state.data.clone();
        next.titles.insert(id, t);
        state.prepare_change(&mut next, false);
        let v = &next.journal[&id].history[0];
        assert_eq!((v.first, v.last, v.date), (1, 2, Local::now().date_naive()));
        state.data = next;
        let mut next = state.data.clone();
        let title = next.titles.get_mut(&id).unwrap();
        assert!(title.toggle_episode(3));
        assert!(title.toggle_episode(1));
        state.prepare_change(&mut next, false);
        let p = &next.journal[&id];
        assert_eq!(p.history.iter().map(Visit::count).sum::<u64>(), 2);
        assert!(Profile::undated(&next.titles[&id], &p.history).is_empty());
        assert_eq!(Profile::undated(&next.titles[&id], &[]), [(2, 3)]);
    }

    #[test]
    fn journal_correcting_legacy_dates_and_replay_keeps_marks() {
        let mut shell = Shell::with_demo(false);
        shell.demo = true;
        shell.nav.page = super::Page::Cinema;
        let mut t = Title::new("Сериалы".into());
        t.film = false;
        t.set_series_progress(5, Some(5));
        let id = t.id;
        shell.cinema.data.catalog.ids.push(id);
        shell.cinema.data.titles.insert(id, t);
        let _ = shell.update(msg(Action::Open(id)));
        let act = |s: &mut Shell, cmd| {
            let _ = s.update(send(cmd));
        };
        act(&mut shell, Command::History);
        assert_eq!(shell.cinema.panel.as_ref().unwrap().undated, [(1, 5)]);
        act(&mut shell, Command::Correct(0));
        act(&mut shell, Command::Date("01.05.2020".into()));
        act(&mut shell, Command::AllEpisodes(false));
        for n in [2, 3] {
            act(&mut shell, Command::Episode(n));
        }
        act(&mut shell, Command::Save);
        assert_eq!(
            shell.cinema.panel.as_ref().unwrap().undated,
            [(1, 1), (4, 5)]
        );
        assert_eq!(shell.cinema.data.journal[&id].history.len(), 1);
        act(&mut shell, Command::Close);
        let _ = shell.update(msg(Action::EpisodePanel(true)));
        let _ = shell.update(msg(Action::ToggleReplay));
        let _ = shell.update(msg(Action::ToggleEpisode(id, 4)));
        act(&mut shell, Command::History);
        act(&mut shell, Command::Correct(1));
        act(&mut shell, Command::Minutes("25".into()));
        act(&mut shell, Command::Save);
        let p = &shell.cinema.data.journal[&id];
        assert_eq!(p.history.len(), 2);
        assert_eq!(p.history[1].minutes, Some("25".parse().unwrap()));
        assert!(p.replay_marks().contains(&4));
        assert_eq!(shell.cinema.data.titles[&id].seen, 5);
        act(&mut shell, Command::Correct(1));
        act(&mut shell, Command::Minutes("29".into()));
        act(&mut shell, Command::RequestRemove(1));
        act(&mut shell, Command::Stay);
        assert_eq!(shell.cinema.panel.as_ref().unwrap().minutes, "29");
        act(&mut shell, Command::RequestRemove(1));
        act(&mut shell, Command::Remove(0));
        assert_eq!(shell.cinema.data.journal[&id].history.len(), 2);
        act(&mut shell, Command::Remove(1));
        assert!(shell.cinema.data.journal[&id].replay_marks().is_empty());
        assert_eq!(shell.cinema.data.titles[&id].seen, 5);
        act(&mut shell, Command::Undo);
        assert!(shell.cinema.data.journal[&id].replay_marks().contains(&4));
        act(&mut shell, Command::Correct(0));
        act(&mut shell, Command::RequestRemove(0));
        act(&mut shell, Command::Remove(0));
        assert_eq!(shell.cinema.panel.as_ref().unwrap().undated, [(1, 5)]);
        assert_eq!(shell.cinema.data.titles[&id].seen, 5);
    }
    #[test]
    fn journal_fractional_runtimes_and_disjoint_history() {
        let mut t = Title::new("Аниме".into());
        t.film = false;
        t.episodes = Some(11);
        let rows = BTreeMap::from([(1, "81".into())]);
        let (minutes, episode_minutes) = parse_lengths("23.5", &rows, &t).unwrap();
        assert_eq!(minutes, parse_minutes("23,5").unwrap());
        for s in ["0", "23,55", "-5", "NaN", "1440.1", "1e2"] {
            assert!(parse_minutes(s).is_err());
        }
        assert!(parse_lengths("24", &BTreeMap::from([(12, "81".into())]), &t).is_err());
        let old: Profile = serde_json::from_str(r#"{"minutes":24}"#).unwrap();
        assert_eq!(old.minutes.unwrap().ticks(), 240);
        let mut profile = Profile {
            minutes,
            episode_minutes,
            ..Default::default()
        };
        assert_eq!(profile.timing(1, 11, minutes, false), (3160, 0));
        assert_eq!(profile.timing(1, 11, None, false), (810, 10));
        assert_eq!(duration(235), "23 мин 30 с");
        let before = t.clone();
        t.set_viewing_status(WATCHED);
        profile.progress(&before, &t);
        assert_eq!(profile.history[0].timing(&profile), (3160, 0));
        let mut p = Panel::new(Tab::Entry, &State::default());
        p.correction = Some((0, 1, 11, false));
        p.select_all = false;
        p.excluded.extend([1, 3, 4, 11]);
        p.date = "10.11.2020".into();
        p.save(&mut profile).unwrap();
        assert_eq!(profile.history.iter().map(Visit::count).sum::<u64>(), 11);
        assert_eq!(
            profile
                .history
                .iter()
                .filter(|v| v.date.year() == 2020)
                .map(Visit::count)
                .sum::<u64>(),
            4
        );
        assert_eq!(
            profile
                .history
                .iter()
                .map(|v| v.timing(&profile).0)
                .sum::<u64>(),
            3160
        );
        assert!(profile.switch_replay(&t));
        assert!(profile.mark_replay(&t, 1));
        let idx = profile.history.len() - 1;
        assert_eq!(profile.history[idx].timing(&profile), (810, 0));
        p.correction = Some((idx, 1, 1, false));
        p.time_edited = true;
        p.minutes = "79,5".into();
        p.save(&mut profile).unwrap();
        assert_eq!(profile.history[idx].timing(&profile), (795, 0));
        assert!(profile.replay_marks().contains(&1));
        let bytes = serde_json::to_vec(&profile).unwrap();
        assert_eq!(serde_json::from_slice::<Profile>(&bytes).unwrap(), profile);
    }
    #[test]
    fn journal_alias_rows_keep_commas_and_read_legacy_profiles() {
        assert_eq!(alias_rows("Name, Variant"), ["Name", "Variant"]);
        for names in [
            vec!["Может, я встречу тебя в подземелье?".into()],
            vec!["A, B".into(), "C".into()],
        ] {
            assert_eq!(alias_rows(&encode_aliases(&names)), names);
        }
    }
    #[test]
    #[ignore = "read local title manifests into memory and render private previews"]
    fn render_personal_journal() {
        use super::super::super::visual_tests::render;
        use Command::*;
        let Some(root) = std::env::var_os("DREAMLIST_JOURNAL_PREVIEW") else {
            return;
        };
        let root = std::path::Path::new(&root);
        let mut shell = Shell::with_demo(false);
        shell.demo = true;
        shell.size = Size::new(1100., 740.);
        shell.nav.page = super::Page::Cinema;
        let data = &mut shell.cinema.data;
        data.catalog = serde_json::from_slice(
            &std::fs::read(root.join(".dreamlist/titles-catalog.json")).unwrap(),
        )
        .unwrap();
        for id in &data.catalog.ids {
            if !data.catalog.trash.contains(id) {
                let path = root.join("titles").join(id.to_string()).join("title.json");
                data.titles.insert(
                    *id,
                    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap(),
                );
            }
        }
        if let Ok(bytes) = std::fs::read(root.join(".dreamlist/season-numbers.json")) {
            data.season_numbers = serde_json::from_slice(&bytes).unwrap();
        }
        data.preview_covers(root);
        let id = data
            .active_titles()
            .find(|t| t.name.ends_with("подземелье? — сезон 1"))
            .unwrap()
            .id;
        for (id, _, reason) in data.check_titles(Local::now().date_naive()) {
            println!("{} — {}", data.titles[&id].name, reason);
        }
        let blocked = data.blocked_starts();
        println!(
            "eligible {}, blocked {}, issues {}",
            data.active_titles()
                .filter(|t| t.can_start_watching() && !blocked.contains(&t.id))
                .count(),
            data.active_titles()
                .filter(|t| t.can_start_watching() && blocked.contains(&t.id))
                .count(),
            data.check_titles(Local::now().date_naive()).len()
        );
        let act = |s: &mut Shell, cmd: Command| {
            let _ = s.update(send(cmd));
        };
        let _ = shell.update(msg(Action::ToggleFilters));
        let _ = shell.update(msg(Action::Section(FilterSection::Announcements)));
        render(&shell, "premieres");
        let _ = shell.update(msg(Action::Section(FilterSection::Sort)));
        render(&shell, "sort-year");
        act(&mut shell, Audit);
        render(&shell, "audit-first");
        act(&mut shell, Select(1));
        render(&shell, "audit");
        act(&mut shell, Filter(Some(IssueKind::Progress)));
        assert!(
            shell
                .cinema
                .panel
                .as_ref()
                .unwrap()
                .filtered()
                .all(|(_, k, _)| *k == IssueKind::Progress)
        );
        act(&mut shell, Open(id));
        let _ = shell.update(msg(Action::Close));
        assert!(shell.cinema.panel.is_some());
        act(&mut shell, Close);
        let _ = shell.update(msg(Action::Open(id)));
        shell.cinema.data.journal.entry(id).or_default().note="Перед вторым сезоном пересмотреть восьмую серию. Особенно запомнился бой Белла с минотавром.\n\nПосле первого сезона вернуться к «Мечу Оратории».".into();
        act(&mut shell, Details);
        render(&shell, "personal");
        act(&mut shell, ClearNote);

        act(&mut shell, Save);
        shell.activity_notice = None;
        let _ = shell.update(msg(Action::Edit));
        let _ = shell.update(msg(Action::ExtraSettings));
        let _ = shell.update(msg(Action::Field(Field::Alias(0), "DanMachi".into())));
        for (i, s) in [
            "Dungeon ni Deai",
            "ДанМачи",
            "Is It Wrong to Try to Pick Up Girls in a Dungeon?",
            "Familia Myth",
            "DanMachi S1",
        ]
        .iter()
        .enumerate()
        {
            let _ = shell.update(msg(Action::AddAlias));
            let _ = shell.update(msg(Action::Field(Field::Alias(i + 1), s.to_string())));
        }
        let _ = shell.update(msg(Action::Field(Field::Minutes, "23.5".into())));
        let _ = shell.update(msg(Action::EditAlias(None)));
        let _ = shell.update(msg(Action::EditLength(1)));
        let _ = shell.update(msg(Action::Field(Field::EpisodeLength(1), "81".into())));
        render(&shell, "extras");
        shell.size = Size::new(900., 640.);
        render(&shell, "extras");
        let previous = shell.cinema.aliases.clone();
        for n in 1..=20 {
            shell.cinema.aliases.push(format!("Вариант названия {n}"));
        }
        shell.cinema.aliases.push("Длинное название ".repeat(10));
        let _ = shell.update(msg(Action::SelectLength(3)));
        render(&shell, "extras-scroll");
        let _ = shell.update(msg(Action::EditAlias(Some(1))));
        render(&shell, "extras-edit");
        let _ = shell.update(msg(Action::EditAlias(None)));
        shell.cinema.aliases = previous;
        shell.size = Size::new(1100., 740.);
        let _ = shell.update(msg(Action::Save));
        assert_eq!(
            shell.cinema.data.journal[&id].minutes,
            Some("23,5".parse().unwrap())
        );
        let today = Local::now().date_naive();
        let date = |n: u32| today.with_day(n.min(today.day())).unwrap();
        let visit = |first, last, n, repeat| Visit {
            date: date(n),
            first,
            last,
            repeat,
            film: false,
            minutes: Some("23.5".parse().unwrap()),
            custom_time: false,
            replay: None,
        };
        shell.cinema.data.journal.get_mut(&id).unwrap().history = vec![
            visit(1, 3, 2, false),
            visit(4, 7, 5, false),
            visit(8, 10, 9, false),
            visit(11, 13, 11, false),
        ];
        act(&mut shell, History);
        act(&mut shell, Correct(0));
        act(&mut shell, AllEpisodes(false));
        act(&mut shell, Minutes("23".into()));
        act(&mut shell, Save);
        assert!(!shell.cinema.error.is_empty());
        act(&mut shell, Close);
        act(&mut shell, Discard);
        assert!(
            shell
                .cinema
                .panel
                .as_ref()
                .is_some_and(|p| p.tab == Tab::History)
        );
        act(&mut shell, Correct(0));
        act(&mut shell, Episode(2));
        act(&mut shell, Date("01.12.2026".into()));
        shell.activity_notice = None;
        render(&shell, "entry");
        act(&mut shell, Save);
        assert_eq!(shell.cinema.data.titles[&id].seen, 13);
        assert_eq!(shell.cinema.data.journal[&id].history.len(), 6);
        shell.activity_notice = None;
        render(&shell, "history");
        act(&mut shell, Undo);
        assert_eq!(shell.cinema.data.journal[&id].history.len(), 4);
        act(&mut shell, Close);
        let _ = shell.update(msg(Action::Close));
        shell.cinema.data.journal.get_mut(&id).unwrap().history = vec![visit(1, 3, 14, true)];
        for (query, n, count) in [
            ("Сад изящных слов", 8, 1),
            ("Подземелье вкусностей", 11, 5),
            ("История финала 2", 4, 3),
            ("Меч Оратории", 3, 4),
        ] {
            let found = shell
                .cinema
                .data
                .active_titles()
                .find(|t| t.name.contains(query))
                .cloned();
            if let Some(t) = found {
                let mut v = visit(1, count, n, false);
                v.film = t.film;
                if t.film {
                    v.minutes = Some("46".parse().unwrap());
                }
                shell
                    .cinema
                    .data
                    .journal
                    .entry(t.id)
                    .or_default()
                    .history
                    .push(v);
            }
        }
        shell.activity_notice = None;
        act(&mut shell, Stats);
        render(&shell, "stats");
        act(&mut shell, Close);
        let _ = shell.update(msg(Action::Query("DanMachi S1".into())));
        assert_eq!(shell.cinema.sorted_ids(), [id]);
        let id = shell
            .cinema
            .data
            .active_titles()
            .find(|t| t.episodes == Some(25) && t.name.contains("Леди Баг"))
            .unwrap()
            .id;
        shell
            .cinema
            .data
            .titles
            .get_mut(&id)
            .unwrap()
            .set_series_progress(22, Some(25));
        let _ = shell.update(msg(Action::Query(String::new())));
        let _ = shell.update(msg(Action::Open(id)));
        let _ = shell.update(msg(Action::EpisodePanel(true)));
        let _ = shell.update(msg(Action::ToggleReplay));
        assert!(shell.cinema.replay(id).is_none());
        let _ = shell.update(msg(Action::Status(WATCHED)));
        shell.activity_notice = None;
        shell.cinema.episode_motion.target(1., 0., true);
        assert!(shell.cinema.pulse_replay());
        render(&shell, "watched");
        let _ = shell.update(msg(Action::ReplayPulse));
        shell.cinema.tick(0.25);
        render(&shell, "pulse");
        let _ = shell.update(msg(Action::HoverReplay(true)));
        assert!(!shell.cinema.pulse_replay());
        render(&shell, "hover");
        let _ = shell.update(msg(Action::HoverReplay(false)));
        let _ = shell.update(msg(Action::ToggleReplay));
        for n in [1, 2, 4, 5, 5] {
            let _ = shell.update(msg(Action::ToggleEpisode(id, n)));
        }
        assert_eq!(shell.cinema.data.titles[&id].seen, 25);
        assert_eq!(shell.cinema.replay(id).unwrap().len(), 3);
        shell.cinema.episode_motion.target(1., 0., true);
        shell.activity_notice = None;
        assert!(!shell.cinema.pulse_replay());
        render(&shell, "replay");
        act(&mut shell, Undo);
        assert_eq!(shell.cinema.replay(id).unwrap().len(), 4);
    }
}
