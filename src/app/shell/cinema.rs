use super::*;
use crate::storage::cinema::{
    CRITERIA, Cinema, DEFAULT_CATEGORIES, PLANNED, ProjectStyle, STATUSES, Title, WATCHED,
};
use crate::ui::icons::Icon;
use chrono::{Datelike, Local, NaiveDate};
use iced::widget::{Space, column, pick_list, tooltip};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Copy)]
pub enum Field {
    Name,
    Description,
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
            Self::Premiere => "Премьера",
            Self::End => "Последняя серия",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}
#[derive(Debug, Clone)]
pub enum Action {
    New,
    Open(Uuid),
    Hover(Uuid, bool),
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
    Calendar(ReleaseDate),
    CalendarMonth(bool),
    CalendarDay(NaiveDate),
    Status(usize),
    Film(bool),
    Style(ProjectStyle),
    Announced(bool),
    Downloaded(bool),
    FilmWatched(bool),
    Rate(usize, u8),
    Query(String),
    Category(Option<String>),
    Filter(Option<usize>),
    FilterDownloaded(bool),
    FilterAnnounced(bool),
    ToggleFilters,
    ResetFilters,
    LinkQuery(String),
    Join(Uuid),
    Move(Uuid, bool),
    Unlink(Uuid),
    Trash(Uuid, bool),
    Saved(Result<Box<Cinema>, String>),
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
#[derive(Default)]
pub(super) struct State {
    data: Cinema,
    pub(super) load_error: String,
    query: String,
    category: Option<String>,
    filter: Option<usize>,
    downloaded_only: bool,
    announced_only: bool,
    filters_open: bool,
    suggestion_seed: u128,
    #[cfg(test)]
    pub(super) header_save_preview: bool,
    format_motion: Transition,
    tile_motion: std::collections::HashMap<Uuid, Transition>,
    current: Option<Uuid>,
    trail: Vec<Uuid>,
    draft: Option<Title>,
    groups: Vec<Vec<Uuid>>,
    seen: String,
    total: String,
    dates: [String; 2],
    calendar: Option<(ReleaseDate, NaiveDate)>,
    cover_source: Option<PathBuf>,
    links: bool,
    link_query: String,
    pending_exit: Option<Intent>,
    dirty: bool,
    film_watched: bool,
    error: String,
    pub(super) saving: bool,
}
impl State {
    fn change_catalog(&self, command: CatalogCommand) -> Result<CatalogUpdate, String> {
        use crate::domain::model::{name_key, normalized_name};

        let mut data = Box::new(self.data.clone());
        let categories = &mut data.catalog.categories;
        let mut category = self.category.clone();
        let selection = match command {
            CatalogCommand::Name { index, name } => {
                let name = normalized_name(&name);
                if name.is_empty() {
                    return Err("Название не может быть пустым".into());
                }
                let key = name_key(&name);
                if categories
                    .iter()
                    .enumerate()
                    .any(|(other, existing)| Some(other) != index && name_key(existing) == key)
                {
                    return Err("Категория с таким названием уже есть".into());
                }
                if let Some(index) = index {
                    let current = categories.get_mut(index).ok_or("Категория отсутствует")?;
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
                    return Err("Категория отсутствует".into());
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
                let current = categories.get(index).ok_or("Категория отсутствует")?;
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

    pub(super) fn animating(&self) -> bool {
        self.format_motion.active() || self.tile_motion.values().any(Transition::active)
    }

    pub(super) fn tick(&mut self, seconds: f32) {
        self.format_motion.tick(seconds);
        self.tile_motion.retain(|_, motion| {
            motion.tick(seconds);
            motion.active() || motion.value() > 0.
        });
    }

    pub(super) fn clear_tile_hover(&mut self) {
        self.tile_motion.clear();
    }

    fn hover_tile(&mut self, id: Uuid, hovered: bool, reduce: bool) {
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
        self.format_motion
            .target(if t.film { 0. } else { 1. }, 0., true);
        self.film_watched = t.status == WATCHED;
        self.seen = if t.film { 0 } else { t.seen }.to_string();
        self.total = t
            .episodes
            .filter(|_| !t.film)
            .map(|n| n.to_string())
            .unwrap_or_default();
        self.dates = [&t.premiere, &t.end].map(|value| {
            parse_release_day(value).map_or_else(|| value.clone(), format_release_day)
        });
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
        self.format_motion = Transition::default();
        self.calendar = None;
        self.trail.clear();
        self.links = false;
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
    let numeral = |label: String| {
        text(label).size(33).font(iced::Font {
            weight: iced::font::Weight::Bold,
            ..crate::ui::fonts::FAMILY
        })
    };
    let Some(value) = t.score() else {
        return numeral("—".into()).into();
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
        numeral(n),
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
fn downloaded_badge() -> Element<'static, Message> {
    let (foreground, background) = status_colors(0);
    tooltip(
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
        container(text("Скачано").size(13))
            .padding([5, 8])
            .style(tokens::panel),
        tooltip::Position::Top,
    )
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
            format!(
                "«{}» — введите дату как 25.11.2026 или укажите год.",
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
    if t.film {
        return format!("{} / 1", t.watched_films());
    }
    format!(
        "{} / {}",
        t.seen,
        t.episodes
            .map(|n| n.to_string())
            .unwrap_or_else(|| "?".into())
    )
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
        if !matches!(self.loader.state, LoadState::Ready(_)) {
            if self.demo {
                return self.cinema_update(Action::Saved(Ok(Box::new(next))));
            }
            return Task::none();
        }
        self.cinema.saving = true;
        self.write_cinema(next, cover, |result| msg(Action::Saved(result)))
    }

    fn write_cinema(
        &self,
        next: Cinema,
        cover: Option<PathBuf>,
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
        self.cinema.data = *update.data;
        self.cinema.category = update.category;
        update.selection
    }

    pub(super) fn cinema_update(&mut self, a: Action) -> Task<Message> {
        let c = &mut self.cinema;
        if c.saving && !matches!(a, Action::Saved(_)) {
            return Task::none();
        }
        if matches!(
            a,
            Action::New
                | Action::Open(_)
                | Action::Query(_)
                | Action::Category(_)
                | Action::Filter(_)
                | Action::FilterDownloaded(_)
                | Action::FilterAnnounced(_)
                | Action::ToggleFilters
                | Action::ResetFilters
        ) {
            c.clear_tile_hover();
        }
        match a {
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
                        c.format_motion = Transition::default();
                        c.calendar = None;
                        c.cover_source = None;
                        c.links = false;
                        c.dirty = false;
                        c.error.clear();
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
                t.premiere = Local::now().date_naive().format("%Y-%m-%d").to_string();
                if t.category == "Аниме" || t.category == "Сериалы" {
                    t.film = false;
                    t.episodes = None;
                }
                t.style = Some(t.project_style());
                c.edit(t);
                c.dates[ReleaseDate::End.index()] = c.dates[ReleaseDate::Premiere.index()].clone();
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
                if c.calendar.take().is_some() {
                    return Task::none();
                }
                if c.links {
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
            Action::Cover => return self.open_cinema_cover(),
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
                        Field::Date(field) => c.dates[field.index()] = value,
                        Field::Seen => c.seen = value,
                        Field::Episodes => c.total = value,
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
            Action::Announced(v) => {
                if let Some(t) = &mut c.draft {
                    t.announced = v;
                    c.dirty = true
                }
            }
            Action::FilmWatched(v) => {
                if c.draft.as_ref().is_some_and(|t| t.film) {
                    c.film_watched = v;
                    c.dirty = true;
                }
            }
            Action::Downloaded(downloaded) => {
                if c.draft.is_none()
                    && let Some(id) = c.current
                {
                    let mut next = c.data.clone();
                    if let Some(t) = next.titles.get_mut(&id) {
                        t.downloaded = downloaded;
                        return self.persist_cinema(next, None);
                    }
                }
            }
            Action::Status(v) => {
                if c.draft.is_none()
                    && let Some(id) = c.current
                {
                    let mut next = c.data.clone();
                    if let Some(t) = next.titles.get_mut(&id) {
                        t.set_viewing_status(v);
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
            Action::FilterDownloaded(v) => c.downloaded_only = v,
            Action::FilterAnnounced(v) => c.announced_only = v,
            Action::ToggleFilters => c.filters_open = !c.filters_open,
            Action::ResetFilters => {
                c.query.clear();
                c.filter = None;
                c.downloaded_only = false;
                c.announced_only = false;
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
                if c.calendar.is_some() {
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
                            c.error = error;
                            return Task::none();
                        }
                    }
                }
                if t.film {
                    t.set_viewing_status(if c.film_watched {
                        WATCHED
                    } else if t.status == WATCHED {
                        PLANNED
                    } else {
                        t.status
                    });
                } else {
                    let Ok(seen) = c.seen.trim().parse() else {
                        c.error = "Введите количество просмотренных серий".into();
                        return Task::none();
                    };
                    let total = if c.total.trim().is_empty() {
                        None
                    } else if let Ok(n) = c.total.trim().parse() {
                        Some(n)
                    } else {
                        c.error = "Введите целое число серий".into();
                        return Task::none();
                    };
                    t.set_series_progress(seen, total);
                }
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
        }
        Task::none()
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

    fn selected_cover(&self, title: &Title) -> Option<&std::path::Path> {
        (title.cover
            && self
                .cinema
                .draft
                .as_ref()
                .is_some_and(|draft| draft.id == title.id))
        .then_some(self.cinema.cover_source.as_deref())
        .flatten()
    }

    fn stored_cover(&self, title: &Title) -> Option<(&std::path::Path, PathBuf)> {
        let LoadState::Ready(session) = &self.loader.state else {
            return None;
        };
        if !title.cover {
            return None;
        }
        let file = title.cover_digest.as_ref().map_or_else(
            || "cover.png".to_owned(),
            |hash| format!("cover-{hash}.png"),
        );
        let path = crate::storage::transaction::checked_path(
            &session.path,
            &format!("titles/{}/{file}", title.id),
        )
        .ok()?;
        Some((&session.path, path))
    }

    fn open_cinema_cover(&mut self) -> Task<Message> {
        if self.nav.dialog.is_some() {
            return Task::none();
        }
        let Some(title) = self.cinema_title() else {
            return Task::none();
        };
        let id = title.id;
        let selected = self.selected_cover(title).map(std::path::Path::to_owned);
        let stored = self
            .stored_cover(title)
            .map(|(root, path)| (root.to_owned(), path));
        let generation = self.begin_media_view(None, false);
        use super::super::photo_loader;
        let load = if let Some(path) = selected {
            photo_loader::load_selected_photo(path)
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

    fn poster(&self, title: &Title, w: f32, h: f32, radius: f32) -> Element<'static, Message> {
        let handle = self
            .selected_cover(title)
            .map(std::path::Path::to_owned)
            .or_else(|| self.stored_cover(title).map(|(_, path)| path))
            .map_or_else(
                || Self::default_poster(title.id),
                iced::widget::image::Handle::from_path,
            );
        crate::ui::poster::Poster {
            handle,
            size: Size::new(w, h),
            fit: iced::ContentFit::Cover,
            radius,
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
                    row![details, self.poster(title, 60., 90., tokens::RADIUS)]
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
                    && (!c.downloaded_only || t.downloaded)
                    && (!c.announced_only || (!t.film && t.announced))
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
            let flags = row![
                btn(
                    "Скачано",
                    Action::FilterDownloaded(!c.downloaded_only),
                    c.downloaded_only
                ),
                btn(
                    "С анонсом сезона",
                    Action::FilterAnnounced(!c.announced_only),
                    c.announced_only
                ),
            ]
            .spacing(8);
            controls = controls.push(
                container(column![filters, flags].spacing(8))
                    .padding(12)
                    .width(Fill)
                    .style(tokens::panel),
            );
        } else if c.filter.is_some() || c.downloaded_only || c.announced_only {
            let mut chips = row![].spacing(8);
            if let Some(i) = c.filter {
                chips = chips.push(btn(
                    format!("{}  ×", STATUSES[i]),
                    Action::Filter(None),
                    true,
                ));
            }
            if c.downloaded_only {
                chips = chips.push(btn("Скачано  ×", Action::FilterDownloaded(false), true));
            }
            if c.announced_only {
                chips = chips.push(btn(
                    "С анонсом сезона  ×",
                    Action::FilterAnnounced(false),
                    true,
                ));
            }
            controls = controls.push(chips);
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
        let hover = self
            .cinema
            .tile_motion
            .get(&t.id)
            .map_or(0., Transition::value);
        let parts = self.cinema.data.visible_parts(t.id);
        let mut chips = row![].spacing(3);
        for (i, id) in parts.iter().enumerate().filter(|(i, _)| {
            parts.len() < 7 || i.abs_diff(parts.iter().position(|v| *v == t.id).unwrap_or(0)) <= 2
        }) {
            chips = chips.push(part_button(i + 1, *id, t.id));
        }
        let mut badges =
            row![status_badge(t.status), Space::new().width(Fill)].align_y(iced::Alignment::Center);
        if t.downloaded {
            badges = badges.push(downloaded_badge());
        }
        let mut bottom = column![
            badges,
            tile_label(&t.name, w - 32.),
            container(category_badge(
                if custom_category(&t.category) {
                    &t.category
                } else {
                    t.format_label()
                },
                false
            ))
            .padding([3, 0]),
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
        .spacing(5);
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
            Self::inset_tile_surface("tile-cover-shade", tokens::card_cover_shade),
        ];
        face = face
            .push(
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
        let tile = button(face)
            .width(w)
            .height(h)
            .padding(0)
            .clip(true)
            .on_press(msg(Action::Open(t.id)))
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
        let series_reveal = c.format_motion.value();
        let preferred_height = if editing {
            490. + 120. * series_reveal
        } else {
            518.
        };
        let height = (self.size.height - 96.).min(preferred_height);
        let cover_top = 78.;
        let cover_actions_top = 12. - 4. * series_reveal;
        let footer_top_gap = 8.;
        let cover_height = (if editing {
            330. + 66. * series_reveal
        } else {
            396.
        })
        .min(height - 84.);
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
        let mut fields = column![].spacing(10);
        if editing {
            fields = fields.push(
                row![
                    column![rating_label, stars(t, 0)].spacing(5),
                    Space::new().width(Fill),
                    column![
                        text("Стиль").size(12),
                        pick_list(ProjectStyle::ALL, Some(t.project_style()), |style| msg(
                            Action::Style(style)
                        ),)
                        .style(dropdown_style)
                        .menu_style(dropdown_menu)
                        .text_size(13)
                        .padding([6, 10])
                    ]
                    .spacing(5)
                ]
                .spacing(12)
                .align_y(iced::Alignment::End),
            );
        } else {
            fields = fields.push(rating_label).push(stars(t, 0));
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
            let date_field = |field: ReleaseDate| {
                column![
                    text(field.label()).size(12),
                    row![
                        text_input("ДД.ММ.ГГГГ или год", &c.dates[field.index()])
                            .style(tokens::input)
                            .padding(7)
                            .on_input(move |value| msg(Action::Field(Field::Date(field), value))),
                        icon("Выбрать дату", Icon::Calendar, Action::Calendar(field)),
                    ]
                    .spacing(6)
                    .align_y(iced::Alignment::Center),
                ]
                .spacing(3)
                .width(Fill)
            };
            fields = fields
                .push(field("Название", &t.name, Field::Name))
                .push(field("Описание", &t.description, Field::Description));
            let custom: Vec<_> = c
                .data
                .catalog
                .categories
                .iter()
                .filter(|name| custom_category(name))
                .map(String::as_str)
                .collect();
            if !custom.is_empty() {
                let mut chooser = row![
                    text("Категория").size(12),
                    pick_list(
                        custom,
                        custom_category(&t.category).then_some(t.category.as_str()),
                        |name| { msg(Action::Field(Field::Category, name.into())) }
                    )
                    .placeholder(if t.category.is_empty() {
                        "Без категории"
                    } else {
                        &t.category
                    })
                    .style(dropdown_style)
                    .menu_style(dropdown_menu)
                    .text_size(13)
                    .padding([6, 10])
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center);
                if custom_category(&t.category) {
                    chooser = chooser.push(icon(
                        "Вернуть категорию по формату",
                        Icon::Close,
                        Action::Field(Field::Category, String::new()),
                    ));
                }
                fields = fields.push(chooser);
            }
            let mut dates = if t.film {
                let watched = row![
                    btn(
                        "Просмотрено",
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
                let release = pick_list(
                    ["Автоматически", "Продолжается", "Завершён", "Прекращён"],
                    Some(t.release.as_str()),
                    |v| msg(Action::Field(Field::Release, v.into())),
                )
                .style(dropdown_style)
                .menu_style(dropdown_menu)
                .text_size(13)
                .padding([6, 10]);
                let announcement = btn(
                    "Анонс нового сезона",
                    Action::Announced(!t.announced),
                    t.announced,
                );
                let series_fields = column![
                    Space::new(),
                    row![
                        field("Просмотрено серий", &c.seen, Field::Seen),
                        field("Всего серий", &c.total, Field::Episodes)
                    ]
                    .spacing(8),
                    iced::widget::rule::horizontal(1),
                    row![
                        column![text("Состояние выпуска").size(12), release].spacing(3),
                        Space::new().width(Fill),
                        announcement,
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::End),
                ]
                .spacing(10);
                // Keep the fields at their natural size while their viewport opens.
                let reveal_height = if c.format_motion.active() {
                    136. * series_reveal
                } else {
                    f32::INFINITY
                };
                let hidden = iced::widget::scrollable::Scrollbar::hidden();
                dates = dates.push(
                    container(
                        scrollable(series_fields)
                            .direction(iced::widget::scrollable::Direction::Vertical(hidden))
                            .height(iced::Length::Shrink),
                    )
                    .max_height(reveal_height),
                );
            }
            fields = fields.push(dates);
        } else {
            let mut badges = row![category_badge(t.format_label(), self.light_theme)];
            if custom_category(&t.category) {
                badges = badges.push(category_badge(&t.category, self.light_theme));
            }
            fields = fields
                .push(text(&t.name).size(30).font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..crate::ui::fonts::FAMILY
                }))
                .push(
                    badges
                        .push(status_picker(t.status))
                        .spacing(10)
                        .align_y(iced::Alignment::Center),
                );
        }
        if !editing {
            let dates = if t.film || t.end.is_empty() {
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
            let gap =
                (cover_height + cover_top - 83. - fixed_height - title_height - description_height)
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
                        Space::new().width(Fill),
                        btn("Скачано", Action::Downloaded(!t.downloaded), t.downloaded),
                    ]
                    .spacing(14)
                    .align_y(iced::Alignment::Center),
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
            fields = fields
                .push(iced::widget::rule::horizontal(1))
                .push(rating_panel(t));
        }
        if !c.error.is_empty() {
            fields = fields.push(text(&c.error).color(iced::Color::from_rgb8(245, 150, 140)))
        }
        let fields_scroll = scrollable(fields).width(Fill).height(Fill);
        let fields_scroll = if editing {
            fields_scroll.spacing(10)
        } else {
            fields_scroll
        };
        let mut article = column![fields_scroll].spacing(6);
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
            article = article
                .push(rating_panel(t))
                .push(
                    container(iced::widget::rule::horizontal(1)).padding(iced::Padding {
                        top: footer_top_gap,
                        ..iced::Padding::ZERO
                    }),
                )
                .push(footer);
        }
        let mut body = row![article.width(Fill)].spacing(8);
        if !editing && !parts.is_empty() {
            let mut rail = column![text(if t.film { "Части" } else { "Сезоны" }).size(12)]
                .spacing(4)
                .align_x(iced::Alignment::Center)
                .width(Fill);
            for (i, id) in parts.into_iter().enumerate() {
                let button = part_button(i + 1, id, t.id);
                let label = if id == t.id {
                    Some(if t.film {
                        "Текущая часть"
                    } else {
                        "Текущий сезон"
                    })
                } else {
                    c.data.titles.get(&id).map(|part| part.name.as_str())
                };
                rail = rail.push(match label {
                    Some(label) => tooltip(
                        button,
                        container(
                            text(label)
                                .size(13)
                                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                        )
                        .max_width(280)
                        .padding([6, 10])
                        .style(tokens::panel),
                        tooltip::Position::Left,
                    )
                    .gap(8)
                    .snap_within_viewport(true)
                    .delay(std::time::Duration::from_millis(250))
                    .into(),
                    None => button,
                });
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
            self.poster(t, w, h, tokens::RADIUS),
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
        let mut cover_column = column![Space::new().height(cover_top), cover]
            .spacing(0)
            .width(w);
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
                    top: cover_actions_top,
                    ..iced::Padding::ZERO
                }));
        }
        // The stack measures the panel first. Reserve room for the cover
        // actions even when the film form is shorter than the cover column.
        let mut cover_offset = Space::new().width(w - 132.);
        if editing {
            cover_offset = cover_offset.height(cover_top + h + cover_actions_top + 32.);
        }
        let frame = stack![row![cover_offset, panel], cover_column];
        let mut layers = stack![self.backdrop_with(frame.into(), close.clone())];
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
    fn watched_series_syncs_both_ways_and_downloads_change_in_view() {
        let mut shell = Shell::with_demo(true);
        let id = Uuid::from_u128(100);
        let _ = shell.update(msg(Action::Open(id)));
        let _ = shell.update(msg(Action::Status(WATCHED)));
        assert_eq!(progress(&shell.cinema.data.titles[&id]), "12 / 12");
        let _ = shell.update(msg(Action::Status(PLANNED)));
        assert_eq!(progress(&shell.cinema.data.titles[&id]), "12 / 12");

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
