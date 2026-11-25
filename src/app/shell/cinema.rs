use super::*;
use crate::storage::cinema::{CRITERIA, Cinema, STATUSES, Title};
use crate::ui::icons::Icon;
use iced::widget::{Space, column, pick_list, tooltip};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Copy)]
pub enum Field {
    Name,
    Description,
    Premiere,
    Series,
    LatestSeasonEnd,
    End,
    Seen,
    Episodes,
    Release,
    Category,
}
#[derive(Debug, Clone)]
pub enum Action {
    New,
    Open(Uuid),
    Close,
    Back,
    Edit,
    Save,
    Discard,
    Stay,
    Links,
    Cover,
    Attach,
    Picked(Option<PathBuf>),
    RemoveCover,
    Field(Field, String),
    Status(usize),
    Film(bool),
    Announced(bool),
    Rate(usize, u8),
    Query(String),
    Category(Option<String>),
    Filter(Option<usize>),
    ToggleFilters,
    ResetFilters,
    LinkQuery(String),
    Join(Uuid),
    Move(Uuid, bool),
    Unlink(Uuid),
    Categories(bool),
    CategoryName(String),
    AddCategory,
    SelectCategory(String),
    ShiftCategory(String, bool),
    RemoveCategory(String),
    Trash(Uuid, bool),
    Saved(Result<Box<Cinema>, String>),
}
fn msg(a: Action) -> Message {
    Message::Cinema(a)
}
#[derive(Default)]
pub(super) struct State {
    data: Cinema,
    pub(super) load_error: String,
    query: String,
    category: Option<String>,
    filter: Option<usize>,
    filters_open: bool,
    suggestion_seed: u128,
    #[cfg(test)]
    pub(super) header_save_preview: bool,
    current: Option<Uuid>,
    trail: Vec<Uuid>,
    draft: Option<Title>,
    groups: Vec<Vec<Uuid>>,
    seen: String,
    total: String,
    cover_source: Option<PathBuf>,
    links: bool,
    link_query: String,
    zoom: bool,
    pending_exit: Option<Intent>,
    dirty: bool,
    category_mode: bool,
    category_name: String,
    editing_category: Option<String>,
    error: String,
    pub(super) saving: bool,
}
impl State {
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
                t.announced = true;
            }
            data.catalog.ids.push(t.id);
            data.titles.insert(t.id, t);
        }
        data.catalog
            .groups
            .push([105, 100, 106].map(Uuid::from_u128).to_vec());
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
                suggestion_seed: Uuid::new_v4().as_u128(),
                ..Default::default()
            },
            Err(e) => Self {
                load_error: e.clone(),
                ..Default::default()
            },
        }
    }
    fn edit(&mut self, t: Title) {
        self.current = Some(t.id);
        self.seen = t.seen.to_string();
        self.total = t.episodes.map(|n| n.to_string()).unwrap_or_default();
        self.link_query.clear();
        self.groups = self.data.catalog.groups.clone();
        self.draft = Some(t);
        self.cover_source = None;
        self.dirty = false;
        self.error.clear();
    }
    fn close(&mut self) {
        self.current = None;
        self.draft = None;
        self.trail.clear();
        self.links = false;
        self.zoom = false;
        self.cover_source = None;
        self.dirty = false;
        self.error.clear();
        self.pending_exit = None;
    }
}
fn btn(label: impl Into<String>, a: Action, active: bool) -> Element<'static, Message> {
    button(text(label.into()).size(14))
        .padding([6, 10])
        .on_press(msg(a))
        .style(move |t, s| tokens::control(t, s, active, false))
        .into()
}
fn icon(label: &'static str, glyph: Icon, a: Action) -> Element<'static, Message> {
    tooltip(
        button(container(glyph.view().width(17).height(17)).center(32))
            .padding(0)
            .on_press(msg(a))
            .style(|theme, status| {
                let mut style = tokens::control(theme, status, true, false);
                style.border.color = tokens::panel(theme).border.color;
                style
            }),
        text(label),
        tooltip::Position::Bottom,
    )
    .into()
}
fn part_button(position: usize, id: Uuid, current: Uuid) -> Element<'static, Message> {
    let selected = id == current;
    button(container(text(position.to_string()).size(13)).center(26))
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
                style.background = Some(theme.palette().primary.into());
                style.text_color = tokens::surface(theme);
            }
            style
        })
        .into()
}
fn score(t: &Title) -> Element<'static, Message> {
    let Some(value) = t.score() else {
        return text("—").size(33).into();
    };
    let n = if value % 10 == 0 {
        (value / 10).to_string()
    } else {
        format!("{},{}", value / 10, value % 10)
    };
    row![
        text("★").size(13).color(if value >= 90 {
            iced::Color::from_rgb8(244, 203, 108)
        } else {
            iced::Color::WHITE
        }),
        text(n).size(33),
        text("/10").size(12)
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
            button(
                text(if on { "★" } else { "☆" })
                    .size(if index == 0 { 22 } else { 16 })
                    .color(if on { tokens::PRIMARY } else { tokens::MUTED }),
            )
            .padding([0, 1])
            .on_press(msg(Action::Rate(index, n)))
            .style(button::text),
        );
    }
    r.into()
}
fn rating_panel(t: &Title) -> Element<'static, Message> {
    let criterion = |i: usize| {
        row![text(CRITERIA[i]).size(12).width(Fill), stars(t, i + 1)]
            .align_y(iced::Alignment::Center)
            .width(Fill)
    };
    column![
        row![criterion(0), criterion(1)].spacing(12),
        row![criterion(2), criterion(3)].spacing(12)
    ]
    .spacing(7)
    .into()
}
fn category_badge(category: &str, light: bool) -> Element<'_, Message> {
    container(
        text(if category.is_empty() {
            "Без категории"
        } else {
            category
        })
        .size(13)
        .color(tokens::accent(light)),
    )
    .padding([4, 8])
    .style(tokens::chip_surface)
    .into()
}

fn status_colors(i: usize) -> (iced::Color, iced::Color) {
    use iced::Color;
    match i {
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
fn status_badge(i: usize) -> Element<'static, Message> {
    let (fg, bg) = status_colors(i);
    container(text(status_label(i)).size(13).color(fg))
        .padding([3, 9])
        .style(move |_| container::Style {
            background: Some(bg.into()),
            border: iced::Border::default().rounded(16),
            ..Default::default()
        })
        .into()
}
fn dropdown_style(theme: &iced::Theme, status: pick_list::Status) -> pick_list::Style {
    let panel = tokens::panel(theme);
    pick_list::Style {
        border: panel.border.rounded(10),
        background: tokens::control(theme, button::Status::Active, true, false)
            .background
            .unwrap_or_else(|| tokens::surface(theme).into()),
        ..pick_list::default(theme, status)
    }
}

fn dropdown_menu(theme: &iced::Theme) -> iced::widget::overlay::menu::Style {
    use iced::widget::overlay::menu;
    menu::Style {
        border: tokens::panel(theme).border.rounded(10),
        background: tokens::surface(theme).into(),
        selected_background: theme.palette().primary.scale_alpha(0.18).into(),
        selected_text_color: theme.palette().text,
        ..menu::default(theme)
    }
}

fn status_picker(i: usize) -> Element<'static, Message> {
    let labels: Vec<_> = (0..STATUSES.len()).map(status_label).collect();
    let (fg, bg) = status_colors(i);
    pick_list(labels, Some(status_label(i)), |v| {
        (0..STATUSES.len())
            .find(|n| status_label(*n) == v)
            .map_or(Message::Noop, |n| msg(Action::Status(n)))
    })
    .text_size(13)
    .menu_style(dropdown_menu)
    .padding([4, 10])
    .style(move |theme, status| pick_list::Style {
        text_color: fg,
        handle_color: fg,
        background: bg.into(),
        border: iced::Border::default().rounded(16),
        ..pick_list::default(theme, status)
    })
    .into()
}
fn status_label(status: usize) -> String {
    format!("{} {}", ["◷", "▶", "✓", "Ⅱ", "×"][status], STATUSES[status])
}
fn display_date(value: &str) -> String {
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(|d| d.format("%d.%m.%Y").to_string())
        .unwrap_or_else(|_| {
            if value.is_empty() {
                "—".into()
            } else {
                value.to_owned()
            }
        })
}
fn progress(t: &Title) -> String {
    format!(
        "{} / {}",
        t.seen,
        t.episodes
            .map(|n| n.to_string())
            .unwrap_or_else(|| "?".into())
    )
}
impl Shell {
    pub(super) fn cinema_present(&self) -> bool {
        self.cinema.current.is_some()
    }
    pub(super) fn cinema_navigation(&mut self, intent: Intent) -> bool {
        if self.cinema.saving {
            return true;
        }
        if self.cinema.dirty {
            self.cinema.pending_exit = Some(intent);
            return true;
        }
        self.cinema.close();
        false
    }
    fn persist_cinema(&mut self, next: Cinema, cover: Option<PathBuf>) -> Task<Message> {
        if self.cinema.saving {
            return Task::none();
        }
        let id = self.cinema.current;
        let LoadState::Ready(session) = &self.loader.state else {
            if self.demo {
                return self.cinema_update(Action::Saved(Ok(Box::new(next))));
            }
            return Task::none();
        };
        let lib = session.library.clone();
        let old = self.cinema.data.clone();
        self.cinema.saving = true;
        super::super::worker::run(
            move || {
                let cover = cover
                    .map(|path| -> Result<_, String> {
                        let image = image::ImageReader::open(path)
                            .map_err(|e| e.to_string())?
                            .with_guessed_format()
                            .map_err(|e| e.to_string())?
                            .decode()
                            .map_err(|e| e.to_string())?;
                        let mut png = std::io::Cursor::new(Vec::new());
                        image
                            .write_to(&mut png, image::ImageFormat::Png)
                            .map_err(|e| e.to_string())?;
                        Ok((id.ok_or("Карточка закрыта")?, png.into_inner()))
                    })
                    .transpose()?;
                lib.lock()
                    .map_err(|_| "Библиотека недоступна")?
                    .save_cinema(&old, next, cover)
                    .map(Box::new)
                    .map_err(|e| e.to_string())
            },
            |result| msg(Action::Saved(result)),
        )
    }
    pub(super) fn cinema_update(&mut self, a: Action) -> Task<Message> {
        let c = &mut self.cinema;
        if c.saving && !matches!(a, Action::Saved(_)) {
            return Task::none();
        }
        match a {
            Action::Saved(result) => {
                c.saving = false;
                match result {
                    Ok(next) => {
                        c.data = *next;
                        if c.current
                            .is_some_and(|id| c.data.catalog.trash.contains(&id))
                        {
                            c.close()
                        }
                        c.draft = None;
                        c.cover_source = None;
                        c.links = false;
                        c.dirty = false;
                        c.error.clear();
                        c.category_name.clear();
                        c.editing_category = None;
                        if let Some(intent) = c.pending_exit.take() {
                            c.close();
                            if intent != Intent::Close {
                                return Task::done(Message::Navigate(intent));
                            }
                        }
                    }
                    Err(e) => {
                        c.pending_exit = None;
                        c.error = e;
                    }
                }
            }
            Action::New => {
                if !self.can_create() || !self.cinema.load_error.is_empty() {
                    return Task::none();
                }
                let c = &mut self.cinema;
                let mut t = Title::new(
                    c.category
                        .clone()
                        .or_else(|| c.data.catalog.categories.first().cloned())
                        .unwrap_or_default(),
                );
                if t.category == "Аниме" || t.category == "Сериалы" {
                    t.film = false;
                    t.episodes = None
                }
                c.edit(t);
            }
            Action::Open(id) => {
                if c.data.titles.contains_key(&id) && c.current != Some(id) {
                    if let Some(old) = c.current {
                        c.trail.push(old)
                    }
                    c.current = Some(id);
                    c.error.clear();
                }
            }
            Action::Close => {
                if c.pending_exit.take().is_some() {
                    return Task::none();
                }
                if c.zoom {
                    c.zoom = false
                } else if c.links {
                    c.links = false
                } else if c.dirty {
                    c.pending_exit = Some(Intent::Close)
                } else {
                    c.close()
                }
            }
            Action::Discard => {
                let intent = c.pending_exit.take();
                c.close();
                if let Some(i) = intent.filter(|i| *i != Intent::Close) {
                    return Task::done(Message::Navigate(i));
                }
            }
            Action::Stay => c.pending_exit = None,
            Action::Back => {
                if let Some(prev) = c.trail.pop() {
                    c.current = Some(prev)
                }
            }
            Action::Edit | Action::Links => {
                if c.draft.is_none()
                    && let Some(t) = c.current.and_then(|id| c.data.titles.get(&id)).cloned()
                {
                    c.edit(t)
                }
                c.links = matches!(a, Action::Links)
            }
            Action::Cover => c.zoom = true,
            Action::Attach => {
                if !self.demo && c.draft.is_some() {
                    return Self::on_window(|_| {
                        msg(Action::Picked(crate::platform::macos::pick_cover(
                            objc2::MainThreadMarker::new().expect("window thread"),
                        )))
                    });
                }
            }
            Action::Picked(Some(path)) => {
                if let Some(t) = &mut c.draft {
                    t.cover = true;
                    c.cover_source = Some(path);
                    c.dirty = true
                }
            }
            Action::Picked(None) => {}
            Action::RemoveCover => {
                if let Some(t) = &mut c.draft {
                    t.cover = false;
                    t.cover_digest = None;
                    c.cover_source = None;
                    c.dirty = true
                }
            }
            Action::Field(key, value) => {
                if let Some(t) = &mut c.draft {
                    match key {
                        Field::Name => t.name = value,
                        Field::Description => t.description = value,
                        Field::Series => t.series = value,
                        Field::LatestSeasonEnd => t.latest_season_end = value,
                        Field::Premiere => t.premiere = value,
                        Field::End => t.end = value,
                        Field::Seen => c.seen = value,
                        Field::Episodes => c.total = value,
                        Field::Category => t.category = value,
                        Field::Release => t.release = value,
                    }
                    c.dirty = true
                }
            }
            Action::Film(f) => {
                if let Some(t) = &mut c.draft {
                    t.film = f;
                    if f {
                        c.total = "1".into()
                    }
                    c.dirty = true
                }
            }
            Action::Announced(v) => {
                if let Some(t) = &mut c.draft {
                    t.announced = v;
                    c.dirty = true
                }
            }
            Action::Status(v) => {
                if c.draft.is_none()
                    && let Some(id) = c.current
                {
                    let mut next = c.data.clone();
                    if let Some(t) = next.titles.get_mut(&id) {
                        t.status = v;
                        if t.film && v == 2 {
                            t.seen = 1
                        }
                        t.updated = chrono::Utc::now();
                        return self.persist_cinema(next, None);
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
                        return self.persist_cinema(next, None);
                    }
                }
            }
            Action::Query(q) => c.query = q,
            Action::Category(cat) => c.category = cat,
            Action::Filter(f) => c.filter = f,
            Action::ToggleFilters => c.filters_open = !c.filters_open,
            Action::ResetFilters => {
                c.query.clear();
                c.filter = None;
            }

            Action::LinkQuery(v) => c.link_query = v,
            Action::Join(other) => {
                if let Some(id) = c.current {
                    let mut work = Cinema::default();
                    work.catalog.groups = std::mem::take(&mut c.groups);
                    work.join(id, other);
                    c.groups = work.catalog.groups;
                    c.dirty = true
                }
            }
            Action::Move(id, up) => {
                if let Some(g) = c.groups.iter_mut().find(|g| g.contains(&id)) {
                    let i = g.iter().position(|v| *v == id).unwrap();
                    let j = if up {
                        i.saturating_sub(1)
                    } else {
                        (i + 1).min(g.len() - 1)
                    };
                    g.swap(i, j);
                    c.dirty = true
                }
            }
            Action::Unlink(id) => {
                for g in &mut c.groups {
                    g.retain(|v| *v != id)
                }
                c.groups.retain(|g| g.len() > 1);
                c.dirty = true
            }
            Action::Save => {
                let Some(mut t) = c.draft.clone() else {
                    return Task::none();
                };
                t.name = t.name.trim().into();
                let Ok(seen) = c.seen.parse() else {
                    c.error = "Введите количество просмотренных серий".into();
                    return Task::none();
                };
                t.seen = seen;
                t.episodes = if c.total.trim().is_empty() {
                    None
                } else if let Ok(n) = c.total.parse() {
                    Some(n)
                } else {
                    c.error = "Введите целое число серий".into();
                    return Task::none();
                };
                if let Err(e) = t.validate() {
                    c.error = e.to_string();
                    return Task::none();
                }
                t.updated = chrono::Utc::now();
                let mut next = c.data.clone();
                if !next.titles.contains_key(&t.id) {
                    next.catalog.ids.push(t.id)
                }
                next.titles.insert(t.id, t);
                next.catalog.groups = c.groups.clone();
                let cover = c.cover_source.clone();
                return self.persist_cinema(next, cover);
            }
            Action::Categories(v) => c.category_mode = v,
            Action::CategoryName(v) => c.category_name = v,
            Action::SelectCategory(name) => {
                c.category_name = name.clone();
                c.editing_category = Some(name)
            }
            Action::ShiftCategory(name, up) => {
                let mut next = c.data.clone();
                if let Some(i) = next.catalog.categories.iter().position(|x| *x == name) {
                    let j = if up {
                        i.saturating_sub(1)
                    } else {
                        (i + 1).min(next.catalog.categories.len() - 1)
                    };
                    next.catalog.categories.swap(i, j);
                    return self.persist_cinema(next, None);
                }
            }
            Action::AddCategory => {
                let name = c.category_name.trim();
                if !name.is_empty()
                    && !c.data.catalog.categories.iter().any(|x| {
                        crate::domain::model::name_key(x) == crate::domain::model::name_key(name)
                    })
                {
                    let mut next = c.data.clone();
                    if let Some(old) = &c.editing_category {
                        if let Some(value) = next.catalog.categories.iter_mut().find(|v| *v == old)
                        {
                            *value = name.into()
                        }
                        for t in next.titles.values_mut().filter(|t| t.category == *old) {
                            t.category = name.into()
                        }
                        if c.category.as_ref() == Some(old) {
                            c.category = Some(name.into())
                        }
                    } else {
                        next.catalog.categories.push(name.into());
                    }
                    return self.persist_cinema(next, None);
                }
            }
            Action::Trash(id, trash) => {
                let mut next = c.data.clone();
                if !next.titles.contains_key(&id) || next.catalog.trash.contains(&id) == trash {
                    return Task::none();
                }
                if trash {
                    next.catalog.trash.push(id)
                } else {
                    next.catalog.trash.retain(|v| *v != id)
                }
                return self.persist_cinema(next, None);
            }
            Action::RemoveCategory(name) => {
                let mut next = c.data.clone();
                next.catalog.categories.retain(|s| s != &name);
                for t in next.titles.values_mut() {
                    if t.category == name {
                        t.category.clear()
                    }
                }
                if c.category.as_ref() == Some(&name) {
                    c.category = None
                }
                return self.persist_cinema(next, None);
            }
        }
        Task::none()
    }
    fn poster(&self, t: &Title, w: f32, h: f32) -> Element<'static, Message> {
        let path = if self.cinema.draft.as_ref().is_some_and(|d| d.id == t.id) {
            self.cinema.cover_source.clone()
        } else {
            None
        };
        if t.cover
            && let Some(path) = path.or_else(|| match &self.loader.state {
                LoadState::Ready(s) => {
                    let file = t.cover_digest.as_ref().map_or_else(
                        || "cover.png".to_owned(),
                        |hash| format!("cover-{hash}.png"),
                    );
                    crate::storage::transaction::checked_path(
                        &s.path,
                        &format!("titles/{}/{file}", t.id),
                    )
                    .ok()
                }
                _ => None,
            })
        {
            return crate::ui::poster::Poster {
                handle: iced::widget::image::Handle::from_path(path),
                size: Size::new(w, h),
                fit: if self.cinema.zoom && self.cinema.current == Some(t.id) {
                    iced::ContentFit::Contain
                } else {
                    iced::ContentFit::Cover
                },
            }
            .into();
        }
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
        crate::ui::poster::Poster {
            handle: BACKGROUNDS[(t.id.as_u128() % 5) as usize].clone(),
            size: Size::new(w, h),
            fit: iced::ContentFit::Cover,
        }
        .into()
    }
    pub(super) fn refresh_cinema_suggestions(&mut self) {
        self.cinema.suggestion_seed = Uuid::new_v4().as_u128();
    }

    pub(super) fn cinema_summary(&self) -> Element<'_, Message> {
        let c = &self.cinema;
        let mut stats = row![
            text("Кинотека").size(20),
            text(format!("{} тайтлов", c.data.active_titles().count())).size(14)
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center);
        for i in [1, 0, 2] {
            let count = c.data.active_titles().filter(|t| t.status == i).count();
            stats = stats.push(
                text(format!("{} · {count}", STATUSES[i]))
                    .size(13)
                    .color(tokens::muted(self.light_theme)),
            );
        }
        let mut summary = column![stats].spacing(12);
        let mut suggestions = row![].spacing(tokens::GAP);
        let mut has_suggestions = false;
        for (status, label, seed) in [
            (1, "Досмотреть", c.suggestion_seed),
            (0, "Начать просмотр", c.suggestion_seed.rotate_left(64)),
        ] {
            let titles: Vec<_> = c
                .data
                .active_titles()
                .filter(|title| title.status == status)
                .collect();
            if titles.is_empty() {
                continue;
            }
            let title = titles[(seed % titles.len() as u128) as usize];
            let details = column![
                text(label).size(13).color(tokens::accent(self.light_theme)),
                text(&title.name).size(20),
                text(if status == 1 {
                    progress(title)
                } else {
                    display_date(&title.premiere)
                })
                .size(13),
            ]
            .spacing(7)
            .width(Fill);
            suggestions = suggestions.push(
                button(
                    row![details, self.poster(title, 60., 90.)]
                        .spacing(12)
                        .align_y(iced::Alignment::Center),
                )
                .padding(16)
                .width(Fill)
                .style(tokens::note_card)
                .on_press(msg(Action::Open(title.id))),
            );
            has_suggestions = true;
        }
        if has_suggestions {
            summary = summary.push(suggestions);
        }
        container(summary)
            .padding(20)
            .width(Fill)
            .style(tokens::panel)
            .into()
    }

    pub(super) fn cinema_categories(&self) -> &[String] {
        &self.cinema.data.catalog.categories
    }

    pub(super) fn cinema_page(&self) -> Element<'_, Message> {
        let c = &self.cinema;
        let mut cats = row![self.action(
            "Все",
            Focus::Tab(0),
            msg(Action::Category(None)),
            c.category.is_none()
        )]
        .spacing(8);
        let mut counts = std::collections::HashMap::new();
        for title in c.data.active_titles() {
            *counts.entry(title.category.as_str()).or_insert(0usize) += 1;
        }
        for (index, name) in c.data.catalog.categories.iter().enumerate() {
            let count = counts.get(name.as_str()).copied().unwrap_or_default();
            cats = cats.push(self.action(
                &format!("{name} · {count}"),
                Focus::Tab(index + 1),
                msg(Action::Category(Some(name.clone()))),
                c.category.as_ref() == Some(name),
            ));
        }
        let categories = scrollable(cats)
            .direction(iced::widget::scrollable::Direction::Horizontal(scrollbar()))
            .width(Fill);
        let compact = self.size.width < 1100.;
        let mut heading = row![
            text("Кинотека").size(if compact { 24. } else { tokens::TITLE_SIZE }),
            categories
        ]
        .spacing(tokens::SECTION_GAP)
        .align_y(iced::Alignment::Center);
        if self.can_create() && c.load_error.is_empty() {
            heading =
                heading.push(self.action("Добавить тайтл", Focus::New, msg(Action::New), false));
        }
        let pad = if compact {
            tokens::COMPACT_PADDING
        } else {
            tokens::PAGE_PADDING
        };
        let (columns, gap) = crate::ui::card_layout::grid(self.size.width - 2. * pad, tokens::GAP);
        let needle = crate::domain::model::name_key(&c.query);
        let mut titles = c
            .data
            .active_titles()
            .filter(|t| {
                c.filter.is_none_or(|i| t.status == i)
                    && c.category.as_ref().is_none_or(|cat| cat == &t.category)
                    && (needle.is_empty()
                        || crate::domain::model::name_key(&t.name).contains(&needle))
            })
            .collect::<Vec<_>>();
        titles.sort_by_key(|t| std::cmp::Reverse(t.updated));
        let mut controls = column![
            row![
                self.action(
                    "Фильтры",
                    Focus::Filters,
                    msg(Action::ToggleFilters),
                    c.filters_open
                ),
                text_input("Поиск по названию", &c.query)
                    .id("search")
                    .style(tokens::input)
                    .padding([9, 12])
                    .size(14)
                    .width(Fill)
                    .on_input(|value| msg(Action::Query(value))),
                self.action(
                    "Сбросить поиск и фильтры",
                    Focus::FilterReset,
                    msg(Action::ResetFilters),
                    false
                ),
                text(format!("Найдено: {}", titles.len()))
                    .size(12)
                    .color(tokens::muted(self.light_theme)),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center)
        ]
        .spacing(10);
        if c.filters_open {
            let mut filters = row![
                text("Статус").size(13),
                btn("Все", Action::Filter(None), c.filter.is_none())
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center);
            for (i, label) in STATUSES.iter().enumerate() {
                filters = filters.push(btn(*label, Action::Filter(Some(i)), c.filter == Some(i)));
            }
            controls = controls.push(
                container(filters)
                    .padding(12)
                    .width(Fill)
                    .style(tokens::panel),
            );
        } else if let Some(i) = c.filter {
            controls = controls.push(btn(
                format!("{}  ×", STATUSES[i]),
                Action::Filter(None),
                true,
            ));
        }
        let mut page = column![heading].spacing(tokens::SECTION_GAP);
        if self.demo {
            page = page.push(
                text("Демонстрационная библиотека · изменения не записываются на диск")
                    .size(13)
                    .color(tokens::muted(self.light_theme)),
            );
        }
        page = page.push(controls);
        if titles.is_empty() {
            page = page.push(text(if !c.load_error.is_empty() {
                &c.load_error
            } else if !self.can_create() {
                "Подключите библиотеку в настройках."
            } else if c.data.titles.is_empty() {
                "Добавьте первый фильм или сезон."
            } else {
                "Тайтлы по этим фильтрам не найдены."
            }))
        }
        for chunk in titles.chunks(columns) {
            let mut r = row![].spacing(gap);
            for t in chunk {
                r = r.push(self.cinema_tile(t))
            }
            page = page.push(r)
        }
        scrollable(container(page).width(Fill).padding(pad))
            .height(Fill)
            .into()
    }
    fn cinema_tile<'a>(&self, t: &'a Title) -> Element<'a, Message> {
        let w = crate::ui::card_layout::CARD_WIDTH;
        let h = w * (2.5 - 0.9 * self.density.value());
        let parts = self.cinema.data.visible_parts(t.id);
        let mut chips = row![].spacing(3);
        for (i, id) in parts.iter().enumerate().filter(|(i, _)| {
            parts.len() < 7 || i.abs_diff(parts.iter().position(|v| *v == t.id).unwrap_or(0)) <= 2
        }) {
            chips = chips.push(part_button(i + 1, *id, t.id));
        }
        let bottom = container(
            column![
                status_badge(t.status),
                tile_label(&t.name, w - 32.),
                category_badge(&t.category, false),
                text(format!(
                    "{}   ·   {}",
                    display_date(&t.premiere),
                    progress(t)
                ))
                .size(13),
                container(chips).height(38).padding(iced::Padding {
                    top: 10.,
                    ..iced::Padding::ZERO
                })
            ]
            .spacing(5),
        )
        .width(Fill)
        .padding(12)
        .style(|_| container::Style {
            text_color: Some(iced::Color::WHITE),
            ..Default::default()
        });
        let face = stack![
            self.poster(t, w, h),
            container(Space::new())
                .width(w)
                .height(h)
                .style(|_| container::Style {
                    background: Some(iced::Background::Gradient(
                        iced::gradient::Linear::new(0.)
                            .add_stop(0., iced::Color::from_rgba(0., 0., 0., 0.80))
                            .add_stop(0.65, iced::Color::from_rgba(0., 0., 0., 0.05))
                            .add_stop(1., iced::Color::from_rgba(0., 0., 0., 0.24))
                            .into()
                    )),
                    border: iced::Border::default().rounded(tokens::RADIUS),
                    ..Default::default()
                }),
            column![
                container(score(t))
                    .padding(10)
                    .center_x(Fill)
                    .style(|_| container::Style {
                        text_color: Some(iced::Color::WHITE),
                        ..Default::default()
                    }),
                Space::new().height(Fill),
                bottom
            ]
            .height(h)
        ];
        button(face)
            .width(w)
            .height(h)
            .padding(0)
            .clip(true)
            .on_press(msg(Action::Open(t.id)))
            .style(tokens::note_card)
            .into()
    }
    pub(super) fn cinema_settings(&self) -> Element<'_, Message> {
        let c = &self.cinema;
        let mut body = column![
            row![
                text("Категории").size(18),
                btn("Заметки", Action::Categories(false), !c.category_mode),
                btn("Кинотека", Action::Categories(true), c.category_mode)
            ]
            .spacing(8)
        ]
        .spacing(7);
        if c.category_mode {
            if !c.load_error.is_empty() {
                body = body.push(text(&c.load_error))
            } else if self.can_create() {
                for name in &c.data.catalog.categories {
                    body = body.push(
                        row![
                            text(name).width(Fill),
                            btn("Переименовать", Action::SelectCategory(name.clone()), false),
                            btn("↑", Action::ShiftCategory(name.clone(), true), false),
                            btn("↓", Action::ShiftCategory(name.clone(), false), false),
                            btn("Убрать", Action::RemoveCategory(name.clone()), false)
                        ]
                        .align_y(iced::Alignment::Center),
                    )
                }
                body = body.push(
                    row![
                        text_input("Название категории", &c.category_name)
                            .on_input(|v| msg(Action::CategoryName(v))),
                        btn(
                            if c.editing_category.is_some() {
                                "Сохранить"
                            } else {
                                "Добавить"
                            },
                            Action::AddCategory,
                            false
                        )
                    ]
                    .spacing(8),
                );
                for id in &c.data.catalog.trash {
                    if let Some(t) = c.data.titles.get(id) {
                        body = body.push(row![
                            text(format!("Корзина · {}", t.name)).width(Fill),
                            btn("Восстановить", Action::Trash(*id, false), false)
                        ])
                    }
                }
                if !c.error.is_empty() {
                    body = body.push(text(&c.error))
                }
            }
        } else if self.can_create() {
            body = body.push(self.action(
                "Управление категориями заметок",
                Focus::ManageTabs,
                Message::ManageCatalog(false),
                false,
            ))
        }
        container(body)
            .width(Fill)
            .padding(12)
            .style(tokens::panel)
            .into()
    }
    pub(super) fn cinema_overlay(&self) -> Element<'_, Message> {
        let c = &self.cinema;
        let t = c
            .draft
            .as_ref()
            .or_else(|| c.current.and_then(|id| c.data.titles.get(&id)))
            .unwrap();
        let close = msg(Action::Close);
        if c.pending_exit.is_some() {
            let mut dialog = column![
                text("Сохранить изменения?").size(24),
                text("Изменения ещё не сохранены.").color(tokens::muted(self.light_theme)),
            ]
            .spacing(16);
            if !c.error.is_empty() {
                dialog = dialog.push(text(&c.error));
            }
            dialog = dialog.push(
                row![
                    self.action("Сохранить", Focus::ConfirmSave, msg(Action::Save), true),
                    self.action("Не сохранять", Focus::Discard, msg(Action::Discard), false),
                    self.action("Отмена", Focus::Cancel, msg(Action::Stay), false)
                ]
                .spacing(12),
            );
            return self.backdrop_with(
                container(dialog)
                    .width(360)
                    .padding(24)
                    .style(tokens::panel)
                    .into(),
                msg(Action::Stay),
            );
        }
        if c.zoom {
            let h = (self.size.height - 100.).min(720.);
            return self.backdrop_with(
                column![
                    self.poster(t, h * 2. / 3., h),
                    btn("Закрыть обложку", Action::Close, false)
                ]
                .into(),
                close,
            );
        }
        if c.links {
            let group = c
                .groups
                .iter()
                .find(|g| g.contains(&t.id))
                .cloned()
                .unwrap_or_else(|| vec![t.id]);
            let mut entries = column![text("Порядок произведений").size(21)].spacing(6);
            for (i, id) in group.iter().enumerate() {
                let name = c
                    .data
                    .titles
                    .get(id)
                    .map_or(t.name.as_str(), |x| x.name.as_str());
                entries = entries.push(
                    row![
                        text(format!("{}  {name}", i + 1)).width(Fill),
                        btn("↑", Action::Move(*id, true), false),
                        btn("↓", Action::Move(*id, false), false),
                        btn("Убрать", Action::Unlink(*id), false)
                    ]
                    .spacing(5),
                )
            }
            entries = entries.push(
                text_input("Найти произведение", &c.link_query)
                    .style(tokens::input)
                    .on_input(|v| msg(Action::LinkQuery(v))),
            );
            let needle = crate::domain::model::name_key(&c.link_query);
            for x in c.data.active_titles().filter(|x| {
                !group.contains(&x.id) && crate::domain::model::name_key(&x.name).contains(&needle)
            }) {
                entries = entries.push(btn(format!("＋ {}", x.name), Action::Join(x.id), false))
            }
            let panel =
                column![scrollable(entries), btn("Готово", Action::Close, true)].spacing(10);
            return self.backdrop_with(
                container(panel)
                    .width(540)
                    .max_height(self.size.height - 110.)
                    .padding(18)
                    .style(tokens::panel)
                    .into(),
                close,
            );
        }
        let editing = c.draft.is_some();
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
        let height = (self.size.height - 96.).min(if editing { 700. } else { 518. });
        let cover_height = 396f32.min(height - 84.);
        let parts = c.data.visible_parts(t.id);
        let mut head = row![].spacing(10).align_y(iced::Alignment::Center);
        if !editing && !c.trail.is_empty() {
            head = head.push(icon("Назад", Icon::Earlier, Action::Back))
        }
        head = head
            .push(
                text(if editing {
                    "Редактирование тайтла"
                } else {
                    "Карточка тайтла"
                })
                .font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..crate::ui::fonts::FAMILY
                })
                .width(Fill),
            )
            .push(icon("Связи", Icon::Links, Action::Links));
        if !editing {
            head = head.push(icon("Редактировать", Icon::Edit, Action::Edit))
        }
        if editing && header_save {
            head = head.push(btn("Сохранить", Action::Save, true));
        }
        head = head.push(icon("Закрыть", Icon::Close, Action::Close));
        let header: Element<'_, Message> = if editing {
            stack![
                head,
                container(
                    row![
                        btn("Фильм", Action::Film(true), t.film),
                        btn("Сериал", Action::Film(false), !t.film)
                    ]
                    .spacing(4)
                )
                .center_x(Fill)
                .center_y(32)
            ]
            .into()
        } else {
            head.into()
        };
        let rating_label = text("Основная оценка").size(12);
        let mut fields = column![rating_label].spacing(10);
        if editing {
            fields = fields.push(
                row![
                    stars(t, 0),
                    Space::new().width(Fill),
                    pick_list(
                        c.data.catalog.categories.clone(),
                        (!t.category.is_empty()).then(|| t.category.clone()),
                        |value| msg(Action::Field(Field::Category, value))
                    )
                    .placeholder("Без категории")
                    .style(dropdown_style)
                    .menu_style(dropdown_menu)
                    .text_size(13)
                    .padding([6, 10])
                ]
                .spacing(12)
                .align_y(iced::Alignment::Center),
            );
        } else {
            fields = fields.push(stars(t, 0));
        }
        if editing {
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
            fields = fields
                .push(field("Название", &t.name, Field::Name))
                .push(field("Описание", &t.description, Field::Description))
                .push(
                    row![
                        field("Премьера", &t.premiere, Field::Premiere),
                        field("Последняя серия", &t.end, Field::End)
                    ]
                    .spacing(8),
                )
                .push(
                    row![
                        field("Просмотрено", &c.seen, Field::Seen),
                        field("Всего", &c.total, Field::Episodes)
                    ]
                    .spacing(8),
                );
            if !t.film {
                let release = pick_list(
                    ["Автоматически", "Продолжается", "Завершён", "Прекращён"],
                    Some(t.release.as_str()),
                    |v| msg(Action::Field(Field::Release, v.into())),
                )
                .style(dropdown_style)
                .menu_style(dropdown_menu);
                let announcement =
                    btn("Анонс сезона", Action::Announced(!t.announced), t.announced);
                let mut section_header = row![text("Выпуск сериала").size(15).width(Fill)]
                    .spacing(8)
                    .align_y(iced::Alignment::Center);
                let state = if header_save {
                    section_header = section_header.push(release).push(announcement);
                    None
                } else {
                    section_header = section_header.push(announcement);
                    Some(release)
                };
                let mut release_dates = row![field(
                    "Конец последнего сезона",
                    &t.latest_season_end,
                    Field::LatestSeasonEnd
                )]
                .spacing(8);
                if let Some(state) = state {
                    release_dates = release_dates
                        .push(column![text("Состояние выпуска").size(12), state].spacing(3));
                }
                let release_fields = column![
                    section_header,
                    field("Название сериала", &t.series, Field::Series),
                    release_dates,
                ]
                .spacing(8);
                fields = fields
                    .push(iced::widget::rule::horizontal(1))
                    .push(release_fields);
            }
        } else {
            fields = fields
                .push(text(&t.name).size(30).font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..crate::ui::fonts::FAMILY
                }))
                .push(
                    row![
                        category_badge(&t.category, self.light_theme),
                        status_picker(t.status)
                    ]
                    .spacing(10)
                    .align_y(iced::Alignment::Center),
                );
        }
        if !editing {
            let dates = if t.end.is_empty() {
                display_date(&t.premiere)
            } else {
                format!("{} — {}", display_date(&t.premiere), display_date(&t.end))
            };
            let count = format!("{} {}", progress(t), if t.film { "фильм" } else { "серий" });
            let muted = tokens::muted(self.light_theme);
            let width = if parts.is_empty() { 526. } else { 464. };
            let title_height = paragraph_height(
                &t.name,
                width,
                30.,
                Default::default(),
                iced::font::Weight::Bold,
            );
            let description_height = paragraph_height(
                &t.description,
                width,
                15.,
                1.55.into(),
                iced::font::Weight::Normal,
            );
            let fixed_height = if t.film { 247. } else { 275. };
            let gap = (cover_height + 78. - 83. - fixed_height - title_height - description_height)
                .max(0.);
            fields = fields
                .push(Space::new().height(4))
                .push(text(&t.description).size(15).line_height(1.55))
                .push(Space::new().height(gap))
                .push(
                    row![
                        column![
                            text(if t.film {
                                "Премьера"
                            } else {
                                "Выход сезона"
                            })
                            .size(13)
                            .color(muted),
                            text(dates).size(15)
                        ]
                        .spacing(3),
                        column![
                            text("Просмотрено").size(13).color(muted),
                            text(count).size(15)
                        ]
                        .spacing(3),
                    ]
                    .spacing(20),
                );
            if !t.film {
                fields = fields.push(
                    text(format!(
                        "Выпуск сериала   ·   {}",
                        c.data.release_label(t, chrono::Local::now().date_naive())
                    ))
                    .size(13)
                    .color(muted),
                );
            }
            fields = fields.push(iced::widget::rule::horizontal(1));
        }
        fields = fields.push(rating_panel(t));
        if !c.error.is_empty() {
            fields = fields.push(text(&c.error).color(iced::Color::from_rgb8(245, 150, 140)))
        }
        let fields_scroll = scrollable(fields).height(Fill).width(Fill);
        let fields_scroll = if editing {
            fields_scroll.spacing(10)
        } else {
            fields_scroll
        };
        let mut article = column![fields_scroll].spacing(10);
        if editing {
            let mut footer = row![].spacing(8).align_y(iced::Alignment::Center);
            if c.data.titles.contains_key(&t.id) && !c.dirty {
                footer = footer.push(icon("В корзину", Icon::Discard, Action::Trash(t.id, true)));
            }
            if !header_save {
                footer = footer
                    .push(Space::new().width(Fill))
                    .push(btn("Отмена", Action::Close, false))
                    .push(btn("Сохранить", Action::Save, true));
            }
            article = article.push(iced::widget::rule::horizontal(1)).push(footer);
        }
        let mut body = row![article.width(Fill)].spacing(8);
        if !editing && !parts.is_empty() {
            let mut rail = column![text(if t.film { "Части" } else { "Сезоны" }).size(12)]
                .spacing(4)
                .align_x(iced::Alignment::Center)
                .width(Fill);
            for (i, id) in parts.into_iter().enumerate() {
                rail = rail.push(part_button(i + 1, id, t.id));
            }
            body = body.push(scrollable(rail).width(54).height(Fill));
        }
        let panel = container(
            column![
                header,
                iced::widget::rule::horizontal(1),
                row![Space::new().width(118), body].spacing(8)
            ]
            .spacing(14),
        )
        .padding(22)
        .width(704)
        .height(height)
        .style(tokens::panel);
        let h = cover_height;
        let w = h * 2. / 3.;
        let cover = button(stack![
            self.poster(t, w, h),
            container(
                container(score(t))
                    .padding([4, 8])
                    .style(|_| container::Style {
                        border: iced::Border::default().rounded(8),
                        background: Some(iced::Color::from_rgba(0., 0., 0., 0.7).into()),
                        text_color: Some(iced::Color::WHITE),
                        ..Default::default()
                    })
            )
            .padding(12)
        ])
        .padding(0)
        .width(w)
        .height(h)
        .clip(true)
        .style(tokens::note_card)
        .on_press(msg(Action::Cover));
        let cover = iced::widget::hover(
            cover,
            container(icon("Открыть обложку", Icon::ZoomIn, Action::Cover))
                .align_right(w)
                .align_bottom(h)
                .padding(8),
        );
        let mut cover_column = column![Space::new().height(78), cover].spacing(0).width(w);
        if editing {
            let mut actions = row![btn(
                if t.cover {
                    "Заменить обложку"
                } else {
                    "Выбрать обложку"
                },
                Action::Attach,
                false
            )]
            .spacing(8)
            .align_y(iced::Alignment::Center);
            if t.cover {
                actions = actions.push(icon("Убрать обложку", Icon::Close, Action::RemoveCover));
            }
            cover_column =
                cover_column.push(container(actions).center_x(w).padding(iced::Padding {
                    top: 8.,
                    ..iced::Padding::ZERO
                }));
        }
        let frame = stack![row![Space::new().width(w - 132.), panel], cover_column];
        self.backdrop_with(frame.into(), close)
    }
}
fn paragraph_height(
    value: &str,
    width: f32,
    size: f32,
    line_height: iced::widget::text::LineHeight,
    weight: iced::font::Weight,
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
        wrapping: Default::default(),
    })
    .min_height()
}

// Measure with the same renderer and font as the actual tile; split only at grapheme boundaries.
pub(super) fn tile_label<'a>(title: &'a str, width: f32) -> Element<'a, Message> {
    use iced::advanced::text::{Paragraph, Renderer, Text};
    use unicode_segmentation::UnicodeSegmentation;
    let fits = |value: &str| {
        <iced::Renderer as Renderer>::Paragraph::with_text(Text {
            content: value,
            bounds: Size::INFINITE,
            size: 22.into(),
            line_height: Default::default(),
            font: crate::ui::fonts::FAMILY,
            align_x: Default::default(),
            align_y: iced::alignment::Vertical::Top,
            shaping: Default::default(),
            wrapping: iced::widget::text::Wrapping::None,
        })
        .min_width()
            <= width
    };
    if fits(title) {
        return text(title).size(22).into();
    }
    let ends: Vec<_> = title.grapheme_indices(true).map(|(i, _)| i).collect();
    let n = ends.partition_point(|i| fits(&format!("{}…", &title[..*i])));
    let end = n.checked_sub(1).map_or(0, |i| ends[i]);
    tooltip(
        text(format!("{}…", &title[..end])).size(22),
        text(title),
        tooltip::Position::Top,
    )
    .style(tokens::panel)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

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
