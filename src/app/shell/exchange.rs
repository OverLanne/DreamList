//! State exists only while the transfer sheet is open. Last-page previews are paged;
//! file parsing, joins, media copies and archive compression run on explicit worker requests.
use super::*;
use crate::storage::{
    cinema::Cinema,
    exchange::{self as files, Record, Section},
};
use iced::widget::column;
use std::{collections::HashSet, path::PathBuf};
mod operation;
use operation::Job;
pub(super) use operation::pulses;
const PAGE: usize = 8;

// Preview alternatives for the transfer window; the default is the compact strip.
fn transfer_layout() -> u8 {
    static LAYOUT: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *LAYOUT.get_or_init(
        || match std::env::var("DREAMLIST_TRANSFER_LAYOUT").as_deref() {
            Ok("2") => 2,
            Ok("3") => 3,
            _ => 1,
        },
    )
}

#[derive(Debug, Clone)]
pub enum Action {
    Open(bool),
    Pulse,
    Pause,
    Collapse,
    Stop,
    Quit,
    Stay,
    Resume,
    Background,
    ConfirmStop(bool),
    Close,
    Mode(bool),
    Step(usize),
    Group(String),
    Filter(String),
    Current,
    Format(String),
    Delimiter(String),
    Custom,
    Preset(String),
    ToggleDuplicate(usize),
    Copy,
    Review,
    Page(usize),
    Inspect(usize),
    ToggleFolder(usize),
    SelectFile,
    Picked(Option<PathBuf>),
    Loaded(uuid::Uuid, Result<Arc<Vec<Record>>, String>),
    Read(uuid::Uuid, Result<(Arc<Vec<Record>>, String), String>),
    Finish,
    Done(Result<Option<Box<Cinema>>, String>),
}
fn msg(a: Action) -> Message {
    Message::Exchange(a)
}
pub(super) struct State {
    generation: uuid::Uuid,
    job: Option<Job>,
    section: Section,
    backup: bool,
    importing: bool,
    step: usize,
    group: String,
    filter: String,
    limit_current: bool,
    visible: HashSet<String>,
    format: String,
    sep: String,
    custom: bool,
    copy: bool,
    exceptions: HashSet<usize>,
    collapsed_folders: HashSet<usize>,
    library: Arc<Vec<Record>>,
    input: Arc<Vec<Record>>,
    groups: Vec<String>,
    known: HashSet<Vec<String>>,
    selected: Vec<usize>,
    media_only: usize,
    load_failed: bool,
    warnings: HashSet<usize>,
    duplicates: HashSet<usize>,
    review: bool,
    page: usize,
    inspect: Option<usize>,
    file: Option<PathBuf>,
    busy: bool,
    error: String,
}
impl State {
    fn export_name(&self) -> String {
        if self.backup {
            format!("DreamList_{}.zip", chrono::Local::now().format("%Y-%m-%d"))
        } else {
            format!("{}.{}", self.section.label(), self.format.to_lowercase())
        }
    }
    fn rows(&self) -> &[Record] {
        if self.importing {
            &self.input
        } else {
            &self.library
        }
    }
    fn refresh(&mut self) {
        let mut selected = Vec::new();
        let mut warnings = HashSet::new();
        let mut duplicates = HashSet::new();
        let mut file_keys = HashSet::new();
        for (i, r) in self.rows().iter().enumerate() {
            if !self.importing
                && (self.group != "Все" && !r.groups.contains(&self.group)
                    || self.limit_current && !self.visible.contains(&r.source))
            {
                continue;
            }
            if !self.importing
                && !match self.filter.as_str() {
                    "Все" => true,
                    "С медиа" => r.media_count() > 0,
                    "Без медиа" => r.media_count() == 0,
                    "Избранное" | "Скачано" | "Анонс тайтла" => {
                        r.get(&self.filter) == "да"
                    }
                    f => r.get("Статус") == f,
                }
            {
                continue;
            }
            if self.importing {
                let key = r.duplicate_key(self.section);
                if self.known.contains(&key) || !file_keys.insert(key) {
                    duplicates.insert(i);
                }
            }
            if self.format == "TXT" && r.collision(&self.sep) {
                warnings.insert(i);
            }
            selected.push(i)
        }
        self.exceptions.retain(|i| duplicates.contains(i));
        self.media_only = if self.section == Section::Notes && !self.importing {
            selected
                .iter()
                .filter(|&&i| !self.rows()[i].has_note_text())
                .count()
        } else {
            0
        };
        self.review = false;
        self.collapsed_folders.clear();
        self.selected = selected;
        self.warnings = warnings;
        self.duplicates = duplicates;
        self.page = 0;
        self.inspect = None;
    }
    fn keep(&self, i: usize) -> bool {
        !self.duplicates.contains(&i) || (self.copy ^ self.exceptions.contains(&i))
    }
    fn count(&self) -> usize {
        if !self.importing {
            return self.selected.len();
        }
        self.selected.len()
            - if self.copy {
                self.exceptions.len()
            } else {
                self.duplicates.len() - self.exceptions.len()
            }
    }
    fn can_visit(&self, step: usize) -> bool {
        step <= 2
            && (step < self.step
                || self.can_advance() && (step < 2 || self.media_only == 0 || self.format != "TXT"))
    }
    fn can_advance(&self) -> bool {
        !self.busy
            && !self.load_failed
            && (self.step == 0 || self.format != "TXT" || self.media_only == 0)
            && (!self.importing || self.file.is_some())
            && self.count() > 0
            && (self.format != "TXT" || files::valid_separator(&self.sep))
    }
}
fn collision_details(r: &Record, separator: &str) -> String {
    const CONTEXT: usize = 48;
    for field in ["Описание", "Комментарий"] {
        let mut lines = r.get(field).lines().enumerate();
        let mut previous: &str = "";
        while let Some((number, line)) = lines.next() {
            if line != separator {
                previous = line;
                continue;
            }
            let mut snippet = format!("{field} · строка {}", number + 1);
            let previous = previous.trim_end();
            if !previous.is_empty() {
                snippet.push('\n');
                let start = previous
                    .char_indices()
                    .rev()
                    .nth(CONTEXT - 1)
                    .map_or(0, |(i, _)| i);
                if start > 0 {
                    snippet.push('…');
                }
                snippet.push_str(&previous[start..]);
            }
            snippet.push('\n');
            snippet.push_str(line);
            if let Some((_, next)) = lines.next() {
                let next = next.trim_start();
                if !next.is_empty() {
                    snippet.push('\n');
                    let end = next.char_indices().nth(CONTEXT).map(|(i, _)| i);
                    snippet.push_str(&next[..end.unwrap_or(next.len())]);
                    if end.is_some() {
                        snippet.push('…');
                    }
                }
            }
            return snippet;
        }
    }
    String::new()
}
fn notice<'a>(content: impl Into<Element<'a, Message>>, light: bool) -> Element<'a, Message> {
    container(content)
        .padding([9, 12])
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(
                (if light {
                    iced::Color::from_rgb8(253, 244, 229)
                } else {
                    iced::Color::from_rgb8(42, 35, 28)
                })
                .into(),
            ),
            text_color: Some(if light {
                iced::Color::from_rgb8(106, 67, 29)
            } else {
                iced::Color::from_rgb8(240, 202, 156)
            }),
            border: iced::Border::default()
                .width(1)
                .rounded(8)
                .color(iced::Color::from_rgb8(148, 113, 72).scale_alpha(0.7)),
            ..Default::default()
        })
        .into()
}
fn control(t: impl Into<String>, a: Action, on: bool) -> Element<'static, Message> {
    button(text(t.into()).size(13))
        .padding([6, 10])
        .style(move |theme, s| tokens::control(theme, s, on, false))
        .on_press(msg(a))
        .into()
}
impl Shell {
    pub(super) fn exchange_button(&self, backup: bool) -> Element<'_, Message> {
        let available = matches!(&self.loader.state,LoadState::Ready(s) if !s.partial)
            && !self.cinema.saving
            && !self.nav.saving;
        if backup {
            return self.exchange_icon(
                "exchange-backup",
                Icon::Archive,
                "Экспортировать библиотеку в ZIP",
                Action::Open(true),
                available,
            );
        }
        button(text("Обмен данными…").size(13))
            .on_press_maybe(available.then(|| msg(Action::Open(false))))
            .padding([6, 9])
            .style(|t, s| tokens::control(t, s, false, false))
            .into()
    }
    pub(super) fn exchange_update(&mut self, a: Action) -> Task<Message> {
        if let Action::Open(backup) = a {
            if let Some(job) = self.exchange.as_deref_mut().and_then(|s| s.job.as_mut()) {
                job.hidden = false;
                return Task::none();
            }
            if self.exchange.is_some() || self.cinema.saving || self.nav.saving {
                return Task::none();
            }
            let LoadState::Ready(session) = &self.loader.state else {
                return Task::none();
            };
            if session.partial {
                return Task::none();
            }
            let lib = session.library.clone();
            let section = if self.nav.page == Page::Cinema {
                Section::Cinema
            } else {
                Section::Notes
            };
            let (group, visible, groups) = if backup {
                (None, HashSet::new(), vec![])
            } else if section == Section::Cinema {
                (
                    self.cinema.category.clone(),
                    self.cinema
                        .sorted_ids()
                        .iter()
                        .map(ToString::to_string)
                        .collect(),
                    self.cinema_categories().to_vec(),
                )
            } else {
                (
                    self.tabs
                        .iter()
                        .find(|t| Some(t.id) == self.nav.list.tab)
                        .map(|t| t.name.clone()),
                    self.visible_cards()
                        .iter()
                        .map(|c| c.manifest.id.to_string())
                        .collect(),
                    self.tabs.iter().map(|t| t.name.clone()).collect(),
                )
            };
            let generation = uuid::Uuid::new_v4();
            self.exchange = Some(Box::new(State {
                generation,
                job: None,
                section,
                backup,
                importing: false,
                step: 0,
                group: group.unwrap_or("Все".into()),
                filter: "Все".into(),
                limit_current: false,
                visible,
                format: if backup { "ZIP" } else { "TXT" }.into(),
                sep: "---".into(),
                custom: false,
                copy: false,
                exceptions: HashSet::new(),
                collapsed_folders: HashSet::new(),
                library: Arc::default(),
                input: Arc::default(),
                groups,
                known: HashSet::new(),
                selected: vec![],
                media_only: 0,
                load_failed: false,
                warnings: HashSet::new(),
                duplicates: HashSet::new(),
                review: false,
                page: 0,
                inspect: None,
                file: None,
                busy: !backup,
                error: String::new(),
            }));
            return if backup {
                self.exchange_update(Action::Finish)
            } else {
                super::super::worker::run(
                    move || {
                        let lock = lib.lock().map_err(|_| "Библиотека недоступна")?;
                        files::load(&lock, section)
                            .map(Arc::new)
                            .map_err(|e| e.to_string())
                    },
                    move |r| msg(Action::Loaded(generation, r)),
                )
            };
        }
        let Some(s) = self.exchange.as_deref_mut() else {
            return Task::none();
        };
        if matches!(&a,Action::Loaded(id,_)|Action::Read(id,_) if *id!=s.generation) {
            return Task::none();
        }
        if s.job.is_some() && !matches!(a, Action::Done(_)) {
            s.job_action(a);
            return Task::none();
        }
        if s.busy
            && !matches!(
                a,
                Action::Close | Action::Loaded(..) | Action::Read(..) | Action::Done(_)
            )
        {
            return Task::none();
        }
        match a {
            Action::Open(_)
            | Action::Pulse
            | Action::Pause
            | Action::Collapse
            | Action::Stop
            | Action::Quit
            | Action::Resume
            | Action::Stay
            | Action::Background
            | Action::ConfirmStop(_) => {}
            Action::Close => self.exchange = None,
            Action::Loaded(_, r) => {
                s.busy = false;
                match r {
                    Ok(data) => {
                        s.known = data.iter().map(|r| r.duplicate_key(s.section)).collect();
                        s.library = data;
                        s.refresh()
                    }
                    Err(e) => {
                        s.load_failed = true;
                        s.error = e;
                    }
                }
            }
            Action::Mode(importing) => {
                if s.load_failed {
                    return Task::none();
                }
                s.sep = "---".into();
                s.custom = false;
                s.copy = false;
                s.exceptions.clear();
                s.importing = importing;
                s.step = 0;
                s.format = "TXT".into();
                s.file = None;
                s.input = Arc::default();
                s.error.clear();
                s.review = false;
                s.refresh()
            }
            Action::Group(g) => {
                s.group = g;
                s.refresh()
            }
            Action::Filter(f) => {
                s.filter = f;
                s.refresh()
            }
            Action::Current => {
                s.limit_current = !s.limit_current;
                s.refresh()
            }
            Action::Step(i) => {
                if s.can_visit(i) {
                    s.step = i;
                    s.review = false;
                    s.page = 0;
                    s.inspect = None;
                    s.error.clear()
                }
            }
            Action::Format(f) => {
                s.format = f;
                s.error.clear();
                s.review = false;
                s.refresh()
            }
            Action::Custom => {
                s.custom = true;
            }
            Action::Delimiter(d) => {
                s.sep = d;
                s.error.clear();
                s.refresh()
            }
            Action::Copy => {
                s.copy = !s.copy;
                s.exceptions.clear();
            }
            Action::ToggleDuplicate(i) => {
                if s.duplicates.contains(&i) && !s.exceptions.remove(&i) {
                    s.exceptions.insert(i);
                }
            }
            Action::Preset(d) => {
                s.custom = false;
                s.sep = d;
                s.refresh();
            }
            Action::Review => {
                s.review = !s.review;
                s.page = 0;
                s.inspect = s
                    .selected
                    .iter()
                    .copied()
                    .find(|i| s.review && s.warnings.contains(i));
            }
            Action::Page(n) => {
                s.page = n;
                s.inspect = if s.review {
                    s.selected
                        .iter()
                        .copied()
                        .filter(|i| s.warnings.contains(i))
                        .nth(n * PAGE)
                } else {
                    None
                };
            }
            Action::ToggleFolder(i) => {
                if !s.collapsed_folders.remove(&i) {
                    s.collapsed_folders.insert(i);
                }
            }
            Action::Inspect(i) => s.inspect = (s.inspect != Some(i)).then_some(i),
            Action::SelectFile | Action::Finish => {
                if !s.backup && matches!(a, Action::Finish) && (!s.can_advance() || s.step != 2) {
                    return Task::none();
                }
                if matches!(a, Action::Finish) && s.importing {
                    let LoadState::Ready(session) = &self.loader.state else {
                        return Task::none();
                    };
                    let lib = session.library.clone();
                    let input = s.input.clone();
                    let section = s.section;
                    let selected = s
                        .selected
                        .iter()
                        .copied()
                        .filter(|n| s.keep(*n))
                        .collect::<Vec<_>>();
                    let progress = s.begin_job(s.file.clone().unwrap_or_default());
                    s.busy = true;
                    s.error.clear();
                    return super::super::worker::run(
                        move || {
                            let rows = selected
                                .into_iter()
                                .map(|i| input[i].clone())
                                .collect::<Vec<_>>();
                            let mut lock = lib.lock().map_err(|_| "Библиотека недоступна")?;
                            files::import_with(&mut lock, section, &rows, &progress)
                                .map(|r| r.map(Box::new))
                                .map_err(|e| e.to_string())
                        },
                        |r| msg(Action::Done(r)),
                    );
                }
                let importing = s.importing;
                let section = s.section;
                let ext = s.format.to_lowercase();
                let name = s.export_name();
                return Self::on_window(move |_| {
                    let extensions = if importing && section == Section::Cinema {
                        vec!["txt", "xlsx"]
                    } else if importing {
                        vec!["txt"]
                    } else {
                        vec![ext.as_str()]
                    };
                    msg(Action::Picked(crate::platform::macos::transfer_path(
                        objc2::MainThreadMarker::new().expect("window thread"),
                        (!importing).then_some(name.as_str()),
                        &extensions,
                    )))
                });
            }
            Action::Picked(Some(path)) => {
                s.error.clear();
                let section = s.section;
                s.busy = true;
                if s.importing {
                    s.format = path
                        .extension()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_uppercase();
                    s.file = Some(path.clone());
                    let generation = s.generation;
                    return super::super::worker::run(
                        move || {
                            files::read(section, &path)
                                .map(|(r, d)| (Arc::new(r), d))
                                .map_err(|e| e.to_string())
                        },
                        move |r| msg(Action::Read(generation, r)),
                    );
                }
                let LoadState::Ready(session) = &self.loader.state else {
                    s.busy = false;
                    return Task::none();
                };
                let lib = session.library.clone();
                let rows = s.library.clone();
                let selected = s.selected.clone();
                let sep = s.sep.clone();
                let format = s.format.clone();
                let backup = s.backup;
                let progress = s.begin_job(path.clone());
                return super::super::worker::run(
                    move || {
                        let lock = lib.lock().map_err(|_| "Библиотека недоступна")?;
                        if backup {
                            files::backup_with(&lock, &path, &progress)
                        } else {
                            files::export_with(
                                &lock, section, &rows, &selected, &format, &sep, &path, &progress,
                            )
                        }
                        .map(|_| None)
                        .map_err(|e| e.to_string())
                    },
                    |r| msg(Action::Done(r)),
                );
            }
            Action::Picked(None) => {
                if s.backup {
                    self.exchange = None
                }
            }
            Action::Read(_, r) => {
                s.busy = false;
                match r {
                    Ok((data, sep)) => {
                        s.input = data;
                        s.copy = false;
                        s.exceptions.clear();
                        s.sep = sep;
                        s.refresh();
                        s.step = 1
                    }
                    Err(e) => {
                        s.file = None;
                        s.input = Arc::default();
                        s.refresh();
                        s.error = e
                    }
                }
            }
            Action::Done(r) => {
                s.busy = false;
                let Some(job) = s.job.take() else {
                    return Task::none();
                };
                let progress = job.progress.snapshot();
                let quit = job.quit_after;
                if progress.cancelled {
                    self.exchange = None;
                    self.activity_toast("Операция отменена", false);
                    return if quit {
                        self.update(Message::Navigate(Intent::Quit))
                    } else {
                        Task::none()
                    };
                }
                match r {
                    Err(e) => s.error = e,
                    Ok(cinema) => {
                        let cinema_was_imported = s.importing && s.section == Section::Cinema;
                        let notes = s.importing && s.section == Section::Notes;
                        let label = if s.importing {
                            "Импорт завершён"
                        } else {
                            "Архив сохранён"
                        };
                        let label = if !s.importing && !s.backup {
                            "Файл сохранён"
                        } else {
                            label
                        };
                        self.exchange = None;
                        if let Some(data) = cinema {
                            if let LoadState::Ready(session) = &mut self.loader.state {
                                session.cinema = Ok((*data).clone())
                            }
                            self.cinema.replace_data(*data)
                        }
                        let summary = if notes || cinema_was_imported {
                            format!("Импортировано: {} из {}", progress.done, progress.total)
                        } else {
                            label.to_owned()
                        };
                        self.activity_toast(summary, false);
                        if quit {
                            return self.update(Message::Navigate(Intent::Quit));
                        }

                        if notes {
                            self.catalog_epoch += 1;
                            return self.scan_catalog_with(false);
                        }
                    }
                }
            }
        }
        Task::none()
    }
}
impl State {
    pub(super) fn panel<'a>(&'a self, shell: &Shell) -> Element<'a, Message> {
        use iced::widget::{Space, scrollable};
        let muted = tokens::muted(shell.light_theme);
        let title = if self.backup {
            "Архив библиотеки"
        } else {
            match (self.section, self.importing) {
                (Section::Cinema, false) => "Экспорт кинотеки",
                (Section::Cinema, true) => "Импорт в кинотеку",
                (Section::Notes, false) => "Экспорт заметок",
                (Section::Notes, true) => "Импорт заметок",
            }
        };
        let bold = iced::Font {
            weight: iced::font::Weight::Bold,
            ..crate::ui::fonts::FAMILY
        };
        let mint = if shell.light_theme {
            iced::Color::from_rgb8(43, 105, 76)
        } else {
            iced::Color::from_rgb8(181, 225, 201)
        };
        let tag = format!("{} / Обмен данными", self.section.label());
        let mut heading = row![
            container(
                column![
                    text(if self.backup {
                        "Настройки / Библиотека".into()
                    } else {
                        tag
                    })
                    .size(12)
                    .color(muted),
                    text(title).size(21).font(bold)
                ]
                .spacing(2)
            )
            .width(Fill)
        ]
        .align_y(iced::Alignment::Center);
        if !self.backup {
            heading = heading.push(
                container(
                    row![
                        control("Экспорт", Action::Mode(false), !self.importing),
                        control("Импорт", Action::Mode(true), self.importing)
                    ]
                    .spacing(2),
                )
                .padding(3)
                .style(tokens::card_frame),
            );
        }
        let close = button(
            container(crate::ui::icons::Icon::Close.view().width(15).height(15))
                .center_x(30)
                .center_y(30),
        )
        .padding(0)
        .style(|t, s| tokens::control(t, s, false, false))
        .on_press(msg(Action::Close));
        let close = shell.accessible_control(
            "exchange-close".into(),
            "Закрыть окно обмена",
            true,
            msg(Action::Close),
            close,
        );
        heading = heading.push(
            container(iced::widget::tooltip(
                close,
                text("Закрыть").size(12),
                iced::widget::tooltip::Position::Bottom,
            ))
            .align_right(Fill),
        );
        if let Some(job) = self.job.as_ref().filter(|_| self.backup) {
            let layout = transfer_layout();
            let archive = crate::ui::icons::Icon::Archive.view();
            let subtitle = text("Заметки, кинотека и вложения").size(13).color(muted);
            let file = job.filename();
            let hide = control("Свернуть", Action::Collapse, false);
            let cross = shell.exchange_icon(
                "archive-close",
                Icon::Close,
                "Закрыть окно обмена",
                Action::Close,
                true,
            );
            let headline = || text("Архив библиотеки").size(18).font(bold);
            let content: Element<'_, Message> = match layout {
                2 => column![
                    row![headline().width(Fill), cross].align_y(iced::Alignment::Center),
                    container(
                        row![
                            archive.width(27).height(27),
                            column![text(file).size(16).font(bold), subtitle].spacing(3)
                        ]
                        .align_y(iced::Alignment::Center)
                        .spacing(12)
                    )
                    .width(Fill)
                    .padding(12)
                    .style(tokens::card_frame),
                    container(hide).align_right(Fill)
                ]
                .spacing(8)
                .into(),
                3 => column![
                    row![archive.width(18).height(18), headline().width(Fill), cross]
                        .spacing(8)
                        .align_y(iced::Alignment::Center),
                    iced::widget::rule::horizontal(1),
                    row![
                        column![text(file).size(14), subtitle]
                            .spacing(2)
                            .width(Fill),
                        hide
                    ]
                    .align_y(iced::Alignment::Center)
                ]
                .spacing(8)
                .into(),
                _ => row![
                    container(archive.width(22).height(22))
                        .center(40)
                        .style(tokens::card_frame),
                    column![headline(), text(file).size(13).color(muted)]
                        .width(Fill)
                        .spacing(2),
                    hide,
                    cross
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center)
                .into(),
            };
            return container(content)
                .padding([12, 16])
                .width((shell.size.width - 40.).min(match layout {
                    2 => 374.,
                    3 => 400.,
                    _ => 440.,
                }))
                .style(tokens::panel)
                .into();
        }
        let next = if self.backup {
            "Сохранить ZIP…"
        } else if self.step < 2 {
            "Далее →"
        } else if self.importing {
            "Импортировать"
        } else {
            "Сохранить…"
        };
        let footer =
            row![
                control(
                    if self.step == 0 {
                        "Отмена"
                    } else {
                        "Назад"
                    },
                    if self.step == 0 {
                        Action::Close
                    } else {
                        Action::Step(self.step - 1)
                    },
                    false
                ),
                Space::new().width(Fill),
                text(if self.busy {
                    "Обработка…"
                } else {
                    ""
                })
                .size(13),
                button(text(next).size(14))
                    .style(move |t, status| {
                        let mut style = tokens::control(t, status, true, false);
                        if status != button::Status::Disabled {
                            style.background = Some(mint.into());
                            style.text_color = if mint.g > 0.6 {
                                iced::Color::from_rgb8(17, 40, 27)
                            } else {
                                iced::Color::WHITE
                            };
                        }
                        style
                    })
                    .padding([7, 12])
                    .on_press_maybe((!self.busy && (self.backup || self.can_advance())).then(
                        || msg(if self.step == 2 || self.backup {
                            Action::Finish
                        } else {
                            Action::Step(self.step + 1)
                        })
                    ))
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center);
        let mut main = column![].spacing(10);
        if self.backup {
            main=main.push(text("Заметки и кинотека, оригинальные вложения, обложки, связи и корзина. Выберите папку для полной копии библиотеки.").size(15));
        } else {
            let steps = if self.importing {
                ["Источник", "Файл", "Проверка"]
            } else {
                ["Выборка", "Файл", "Проверка"]
            };
            let mut strip = row![].spacing(6);
            for (i, label) in steps.iter().enumerate() {
                let current = self.step == i;
                let ink = if current { mint } else { muted };
                let line = if current {
                    mint
                } else {
                    muted.scale_alpha(0.4)
                };
                let step = column![
                    row![
                        text(format!("{:02}", i + 1)).size(11).font(bold).color(ink),
                        text(*label).size(14).color(ink)
                    ]
                    .spacing(6)
                    .align_y(iced::Alignment::Center),
                    container(Space::new())
                        .height(2)
                        .width(Fill)
                        .style(move |_| container::Style::default().background(line))
                ]
                .spacing(3);
                let reachable = self.can_visit(i);
                strip = strip.push(
                    button(step)
                        .width(Fill)
                        .padding([2, 0])
                        .style(button::text)
                        .on_press_maybe((!current && reachable).then(|| msg(Action::Step(i)))),
                );
            }
            main = main.push(strip).push(Space::new().height(4));
            match self.step {
                0 if self.importing => {
                    main = main
                        .push(text("Исходный файл").size(15))
                        .push(
                            text(if self.section == Section::Cinema {
                                "Текстовый список TXT или книга XLSX с листом «Тайтлы»."
                            } else {
                                "Один TXT со всеми заметками и локальными номерами связей."
                            })
                            .size(13),
                        )
                        .push(control("Выбрать файл…", Action::SelectFile, true));
                }
                0 => {
                    let mut groups = vec!["Все".to_string()];
                    groups.extend(self.groups.iter().filter(|g| g.as_str() != "Все").cloned());
                    let filters = if self.section == Section::Cinema {
                        let mut f = vec!["Все"];
                        f.extend(crate::storage::cinema::STATUSES);
                        f.extend(["Анонс тайтла", "Избранное", "Скачано"]);
                        f
                    } else {
                        vec!["Все", "С медиа", "Без медиа"]
                    };
                    let group =
                        pick_list(groups, Some(self.group.clone()), |v| msg(Action::Group(v)))
                            .style(tokens::dropdown)
                            .menu_style(tokens::dropdown_menu)
                            .padding([8, 10])
                            .text_size(14)
                            .width(Fill);
                    let filter = pick_list(filters, Some(self.filter.as_str()), |v| {
                        msg(Action::Filter(v.into()))
                    })
                    .style(tokens::dropdown)
                    .menu_style(tokens::dropdown_menu)
                    .padding([8, 10])
                    .text_size(14)
                    .width(Fill);
                    let group_label = text(if self.section == Section::Cinema {
                        "Группа"
                    } else {
                        "Коллекция"
                    })
                    .font(bold)
                    .size(13);
                    let filter_label = text("Фильтр").font(bold).size(13);
                    let fields: Element<'_, Message> = match transfer_layout() {
                        2 => row![
                            column![group_label, group].spacing(5).width(Fill),
                            column![filter_label, filter].spacing(5).width(Fill)
                        ]
                        .spacing(10)
                        .into(),
                        3 => column![
                            row![group_label.width(84), group].align_y(iced::Alignment::Center),
                            row![filter_label.width(84), filter].align_y(iced::Alignment::Center)
                        ]
                        .spacing(7)
                        .into(),
                        _ => column![
                            column![group_label, group].spacing(5),
                            column![filter_label, filter].spacing(5)
                        ]
                        .spacing(9)
                        .into(),
                    };
                    main = main
                        .push(fields)
                        .push(iced::widget::rule::horizontal(1))
                        .push(
                            row![
                                text("Только текущие результаты поиска и фильтров")
                                    .size(13)
                                    .width(Fill),
                                iced::widget::toggler(self.limit_current)
                                    .size(20)
                                    .style(tokens::switch)
                                    .on_toggle(|_| msg(Action::Current))
                            ]
                            .align_y(iced::Alignment::Center),
                        );
                }
                1 if self.importing => {
                    main = main
                        .push(
                            text(
                                self.file
                                    .as_ref()
                                    .and_then(|p| p.file_name())
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned(),
                            )
                            .size(16),
                        )
                        .push(
                            text(if self.format == "TXT" {
                                format!("Разделитель из файла: {}", self.sep)
                            } else {
                                "Лист «Тайтлы»".into()
                            })
                            .size(14),
                        )
                        .push(
                            text(format!("Возможных совпадений: {}", self.duplicates.len()))
                                .size(14),
                        );
                    if !self.duplicates.is_empty() {
                        main = main.push(control(
                            if self.copy {
                                "Добавятся копии · изменить"
                            } else {
                                "Совпадения будут пропущены · изменить"
                            },
                            Action::Copy,
                            self.copy,
                        ))
                    }
                    main = main.push(control("Выбрать другой файл…", Action::SelectFile, false));
                }
                1 => {
                    let other = if self.section == Section::Cinema {
                        "XLSX"
                    } else {
                        "ZIP"
                    };
                    let tile =
                        |code: &'static str, name: &'static str, hint: &'static str| {
                            let selected = self.format == code;
                            button(
                                row![
                                    container(text(code).size(11).font(bold))
                                        .padding([4, 6])
                                        .style(tokens::card_frame),
                                    column![
                                        text(name).size(14).font(bold),
                                        text(hint).size(12).color(muted)
                                    ]
                                    .spacing(2)
                                ]
                                .align_y(iced::Alignment::Center)
                                .spacing(9),
                            )
                            .width(Fill)
                            .padding([12, 10])
                            .on_press(msg(Action::Format(code.into())))
                            .style(move |theme, status| {
                                let mut style = tokens::note_card(theme, status);
                                let fill = if selected {
                                    mint.scale_alpha(0.18)
                                } else {
                                    theme.palette().text.scale_alpha(0.08)
                                };
                                style.background = Some(fill.into());
                                style.border = iced::Border::default().rounded(7).width(1).color(
                                    if selected {
                                        mint.scale_alpha(0.65)
                                    } else {
                                        muted.scale_alpha(0.45)
                                    },
                                );
                                style
                            })
                        };
                    let notes = self.section == Section::Notes;
                    main = main
                        .push(
                            text(if notes {
                                "Как сохранить заметки?"
                            } else {
                                "Как сохранить тайтлы?"
                            })
                            .size(15)
                            .font(bold),
                        )
                        .push(
                            row![
                                tile(
                                    "TXT",
                                    if notes {
                                        "Без вложений"
                                    } else {
                                        "Текстовый список"
                                    },
                                    "Один текстовый файл"
                                ),
                                tile(
                                    other,
                                    if notes {
                                        "С вложениями"
                                    } else {
                                        "Таблица Excel"
                                    },
                                    if notes {
                                        "Папка на заметку"
                                    } else {
                                        "Лист «Тайтлы»"
                                    }
                                )
                            ]
                            .spacing(8),
                        )
                        .push(iced::widget::rule::horizontal(1));
                    if self.format == "TXT" {
                        let mut opts = row![].spacing(4);
                        for d in ["---", "***", "==="] {
                            opts = opts.push(control(
                                d,
                                Action::Preset(d.into()),
                                !self.custom && self.sep == d,
                            ))
                        }
                        opts = opts.push(control("Свой", Action::Custom, self.custom));
                        if self.custom {
                            opts = opts.push(
                                text_input("Разделитель", &self.sep)
                                    .width(100)
                                    .on_input(|s| msg(Action::Delimiter(s)))
                                    .style(tokens::input),
                            )
                        }
                        main=main.push(text("Разделитель записей").size(13)).push(opts)
                        .push(text("Отдельная строка между записями. В описании такая строка сохраняется с отступом.").size(12).color(muted))
                        .push(Space::new().height(Fill));
                        let warning = if self.media_only > 0 {
                            Some(format!(
                                "Заметок только с вложениями: {}. Выберите ZIP.",
                                self.media_only
                            ))
                        } else if !files::valid_separator(&self.sep) {
                            Some("Введите от 1 до 32 символов без двоеточия, переносов и крайних пробелов.".into())
                        } else {
                            None
                        };
                        if let Some(warning) = warning {
                            main = main.push(notice(text(warning).size(13), shell.light_theme));
                        } else if !self.warnings.is_empty() {
                            let link = if self.review {
                                "Вернуться ко всей выборке"
                            } else {
                                "Проверить совпадения ›"
                            };
                            main = main.push(notice(column![
                                text(format!("Совпадения в описаниях и комментариях · {}",self.warnings.len())).size(14).font(bold),
                                text("Строка защищена отступом. Если удалить его вручную, импорт может разделить текст неверно.").size(12),
                                button(text(link).size(13).font(bold)).padding(0).style(button::text).on_press(msg(Action::Review))
                            ].spacing(3),shell.light_theme));
                        }
                    } else if self.format == "ZIP" {
                        let header = container(
                            row![
                                crate::ui::icons::Icon::Archive.view().width(15).height(15),
                                text(self.export_name()).font(bold).size(13).color(mint)
                            ]
                            .spacing(9)
                            .align_y(iced::Alignment::Center),
                        )
                        .padding([7, 12])
                        .width(Fill)
                        .style(move |_| container::Style {
                            background: Some(mint.scale_alpha(0.10).into()),
                            border: iced::Border::default().rounded(iced::border::top(7)),
                            ..Default::default()
                        });
                        let mut folders = column![].spacing(6);
                        for (index, &i) in self
                            .selected
                            .iter()
                            .enumerate()
                            .skip(self.page * PAGE)
                            .take(PAGE)
                        {
                            let record = &self.rows()[i];
                            let closed = self.collapsed_folders.contains(&i);
                            let chevron = if closed {
                                crate::ui::icons::Icon::ChevronRight
                            } else {
                                crate::ui::icons::Icon::ChevronDown
                            };
                            const GUTTER: f32 = 16.;
                            let heading = button(
                                row![
                                    container(chevron.view().width(12).height(12)).center_x(GUTTER),
                                    text(format!("{}/", record.folder_for(index + 1)))
                                        .size(13)
                                        .font(bold)
                                ]
                                .align_y(iced::Alignment::Center)
                                .spacing(6),
                            )
                            .padding(0)
                            .style(button::text)
                            .on_press(msg(Action::ToggleFolder(i)));
                            if closed {
                                folders = folders.push(heading);
                                continue;
                            }
                            let mut entries = column![
                                text("Описание.txt")
                                    .font(iced::Font::MONOSPACE)
                                    .size(12)
                                    .color(muted)
                            ]
                            .spacing(2);
                            for name in record.media_names() {
                                entries = entries.push(
                                    text(format!("media/{name}"))
                                        .font(iced::Font::MONOSPACE)
                                        .size(12)
                                        .color(muted),
                                );
                            }
                            folders = folders.push(
                                column![
                                    heading,
                                    row![
                                        container(iced::widget::rule::vertical(1)).center_x(GUTTER),
                                        entries
                                    ]
                                    .spacing(6)
                                ]
                                .spacing(2),
                            );
                        }
                        let tree = container(column![
                            header,
                            iced::widget::rule::horizontal(1),
                            container(folders).padding([8, 12])
                        ])
                        .width(Fill)
                        .padding(1)
                        .style(|t: &iced::Theme| container::Style {
                            background: Some(t.palette().text.scale_alpha(0.045).into()),
                            border: tokens::card_frame(t).border.rounded(8),
                            ..Default::default()
                        });
                        main = main.push(scrollable(column![text("Содержимое архива").font(bold).size(15),tree,
                            text("Для заметки без заголовка имя папки состоит из даты и номера в архиве.").size(12).color(muted)
                        ].spacing(7)).height(Fill));
                    } else {
                        main=main.push(text("Лист «Тайтлы». Одна строка на карточку, отдельные колонки для хронологии, произведения и порядка.").size(14))
                    }
                }
                _ => {
                    use crate::ui::icons::Icon;
                    let (kind, icon, format_detail) = match self.format.as_str() {
                        "ZIP" => (
                            "Архив с вложениями",
                            Icon::Archive,
                            "ZIP · отдельная папка на заметку".to_owned(),
                        ),
                        "XLSX" => (
                            "Таблица Excel",
                            Icon::FileText,
                            "XLSX · лист «Тайтлы»".to_owned(),
                        ),
                        _ => (
                            "Текстовый файл",
                            Icon::FileText,
                            format!("TXT · разделитель {}", self.sep),
                        ),
                    };
                    let file_name = self
                        .file
                        .as_deref()
                        .filter(|_| self.importing)
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| self.export_name());
                    let symbol = |icon: Icon, size, color| {
                        icon.view()
                            .width(size)
                            .height(size)
                            .style(move |_, _| iced::widget::svg::Style { color: Some(color) })
                    };
                    let file = row![
                        symbol(icon, 32, mint),
                        column![
                            text(kind).size(12).color(muted),
                            text(file_name).size(21).font(bold)
                        ]
                        .spacing(1)
                    ]
                    .spacing(12)
                    .align_y(iced::Alignment::Center);
                    let point = |title: &'static str, detail: String| {
                        row![
                            symbol(Icon::Check, 18, mint),
                            column![
                                text(title).font(bold).size(14),
                                text(detail).size(13).color(muted)
                            ]
                            .spacing(2)
                        ]
                        .spacing(12)
                        .align_y(iced::Alignment::Center)
                    };
                    let scope = if self.importing {
                        format!(
                            "К добавлению: {} · пропущено: {}",
                            self.count(),
                            self.selected.len() - self.count()
                        )
                    } else {
                        format!(
                            "{} · записей: {}",
                            if self.group == "Все" {
                                self.section.label()
                            } else {
                                self.group.as_str()
                            },
                            self.count()
                        )
                    };
                    let mut checks = column![
                        file,
                        iced::widget::rule::horizontal(1),
                        text(if self.importing {
                            "Перед импортом"
                        } else {
                            "Перед сохранением"
                        })
                        .font(bold)
                        .size(16),
                        point("Выборка собрана", scope),
                        iced::widget::rule::horizontal(1),
                        point(
                            if self.importing {
                                "Формат распознан"
                            } else {
                                "Формат выбран"
                            },
                            format_detail
                        )
                    ]
                    .spacing(12);
                    if self.format == "TXT" {
                        checks = checks.push(iced::widget::rule::horizontal(1));
                        if self.warnings.is_empty() {
                            checks = checks.push(point(
                                "Разделитель проверен",
                                "Совпадений в описаниях и комментариях нет".into(),
                            ));
                        } else {
                            let warn = if shell.light_theme {
                                iced::Color::from_rgb8(143, 83, 25)
                            } else {
                                iced::Color::from_rgb8(227, 174, 109)
                            };
                            checks = checks.push(
                                row![
                                    symbol(Icon::Warning, 18, warn),
                                    column![
                                        text("Есть совпадение с разделителем").font(bold).size(14),
                                        button(
                                            text(if self.review {
                                                "Вернуться ко всей выборке".to_owned()
                                            } else {
                                                format!(
                                                    "Проверить записи с совпадениями · {}  ›",
                                                    self.warnings.len()
                                                )
                                            })
                                            .size(13)
                                            .color(warn)
                                        )
                                        .padding(0)
                                        .style(button::text)
                                        .on_press(msg(Action::Review))
                                    ]
                                    .spacing(2)
                                ]
                                .spacing(12)
                                .align_y(iced::Alignment::Center),
                            );
                        }
                    }
                    if self.importing {
                        checks=checks.push(text("Будут созданы новые карточки. Связи с пропущенными записями будут опущены.").size(12).color(muted));
                    }
                    main = main.push(scrollable(checks).height(Fill));
                }
            }
        }
        let mut split = row![container(main).padding([16, 20]).width(Fill).height(Fill)];
        if !self.backup {
            let mint = iced::Color::from_rgb8(181, 225, 201);
            let muted = tokens::muted(false);
            let warn = iced::Color::from_rgb8(227, 174, 109);
            let only_warn = self.review && self.format == "TXT";
            let mut side = column![
                text(if only_warn {
                    "Проверка совпадений"
                } else {
                    "Состав файла"
                })
                .font(bold)
                .size(15),
                row![
                    text(if only_warn {
                        self.warnings.len()
                    } else {
                        self.count()
                    })
                    .font(bold)
                    .size(30)
                    .color(mint),
                    text(if only_warn {
                        "с совпадениями"
                    } else if self.importing {
                        "к добавлению"
                    } else {
                        "к экспорту"
                    })
                    .size(13)
                    .color(mint)
                ]
                .spacing(6)
                .align_y(iced::Alignment::End),
                iced::widget::rule::horizontal(1)
            ]
            .spacing(1);
            let total = if only_warn {
                self.warnings.len()
            } else {
                self.selected.len()
            };
            for &i in self
                .selected
                .iter()
                .filter(|i| !only_warn || self.warnings.contains(i))
                .skip(self.page * PAGE)
                .take(PAGE)
            {
                let r = &self.rows()[i];
                let dup = self.duplicates.contains(&i);
                let warning = dup || self.warnings.contains(&i);
                let sub = if dup {
                    "Возможное совпадение".into()
                } else if self.section == Section::Notes && self.importing {
                    r.get("Дата").to_owned()
                } else {
                    r.groups.join(", ")
                };
                let title = container(text(r.name()).size(13))
                    .height(18)
                    .width(Fill)
                    .clip(true);
                let mut label = column![title].width(Fill);
                // Keep space for the expanded warning and the pager on a full page.
                let page_rows = total.saturating_sub(self.page * PAGE).min(PAGE);
                if self.inspect.is_none() || self.inspect == Some(i) || page_rows <= 5 {
                    label = label.push(
                        container(text(sub).size(11).color(muted))
                            .height(15)
                            .width(Fill)
                            .clip(true),
                    );
                }
                let mut item = row![
                    text("●").size(11).color(if warning {
                        warn
                    } else {
                        iced::Color::from_rgb8(133, 194, 161)
                    }),
                    label
                ]
                .spacing(7)
                .align_y(iced::Alignment::Center);
                if warning {
                    item = item.push(
                        text(if self.inspect == Some(i) {
                            "⌄"
                        } else {
                            "›"
                        })
                        .size(14)
                        .color(muted),
                    );
                    side = side.push(
                        button(item)
                            .padding([1, 4])
                            .width(Fill)
                            .style(button::text)
                            .on_press(msg(Action::Inspect(i))),
                    );
                } else {
                    side = side.push(container(item).padding([1, 4]).width(Fill));
                }
                if warning && self.inspect == Some(i) {
                    if self.warnings.contains(&i) {
                        let snippet = collision_details(r, &self.sep);
                        for line in snippet.lines() {
                            side = side.push(
                                container(text(line.to_owned()).size(12))
                                    .height(16)
                                    .width(Fill)
                                    .clip(true),
                            );
                        }
                    } else if dup {
                        let description = r.get("Описание").trim();
                        if !description.is_empty() {
                            let end = description.char_indices().nth(96).map(|(i, _)| i);
                            let mut preview = description[..end.unwrap_or(description.len())]
                                .split_whitespace()
                                .collect::<Vec<_>>()
                                .join(" ");
                            if end.is_some() {
                                preview.push('…');
                            }
                            side = side.push(
                                container(text(preview).size(12))
                                    .max_height(48)
                                    .width(Fill)
                                    .clip(true),
                            );
                        }
                    }
                    if dup {
                        side = side.push(control(
                            if self.keep(i) {
                                "Копия · пропустить"
                            } else {
                                "Пропущено · добавить копию"
                            },
                            Action::ToggleDuplicate(i),
                            self.keep(i),
                        ))
                    }
                }
                side = side.push(iced::widget::rule::horizontal(1));
            }
            if total > PAGE {
                side = side.push(Space::new().height(Fill)).push(
                    row![
                        control("‹", Action::Page(self.page.saturating_sub(1)), false),
                        text(format!("{} / {}", self.page + 1, total.div_ceil(PAGE))).size(12),
                        control(
                            "›",
                            Action::Page((self.page + 1).min(total.div_ceil(PAGE) - 1)),
                            false
                        )
                    ]
                    .spacing(5)
                    .align_y(iced::Alignment::Center),
                )
            }
            split = split
                .push(iced::widget::rule::vertical(1))
                .push(iced::widget::themer(
                    Some(tokens::palette(false)),
                    container(side.height(Fill))
                        .width(if transfer_layout() == 2 { 212 } else { 226 })
                        .height(Fill)
                        .padding(iced::Padding {
                            top: 16.,
                            right: 14.,
                            bottom: 10.,
                            left: 14.,
                        })
                        .style(|_| {
                            container::Style::default()
                                .background(iced::Color::BLACK)
                                .color(tokens::TEXT)
                        }),
                ))
        }
        let mut panel = column![
            container(heading).padding([9, 16]),
            iced::widget::rule::horizontal(1),
            split.height(if self.backup {
                104.
            } else {
                (shell.size.height - 160.).clamp(
                    310.,
                    if self.selected.len() >= 7 || self.inspect.is_some() || self.step > 0 {
                        424.
                    } else {
                        322.
                    },
                )
            })
        ]
        .spacing(0);
        if !self.error.is_empty() {
            panel = panel.push(
                container(notice(text(&self.error).size(13), shell.light_theme)).padding([4, 20]),
            )
        }
        container(
            panel
                .push(iced::widget::rule::horizontal(1))
                .push(container(footer).padding([8, 16])),
        )
        .padding(1)
        .width((shell.size.width - 70.).min(if self.backup {
            456.
        } else {
            match transfer_layout() {
                2 => 704.,
                3 => 760.,
                _ => 730.,
            }
        }))
        .style(tokens::panel)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collision_preview_limits_long_lines_and_repeated_hits() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("notes.txt");
        let long_line = "я".repeat(10_000);
        let input = format!(
            "DreamList/1 Заметки\nРазделитель: ***\nID: 1\nДата: 2026-11-17T06:30:00+03:00\nОписание:\n  {long_line}\n  ***\n  {long_line}\n  ***\n"
        );
        std::fs::write(&path, input).unwrap();
        let (rows, separator) = files::read(Section::Notes, &path).unwrap();
        let short = "я".repeat(48);
        assert_eq!(
            collision_details(&rows[0], &separator),
            format!("Описание · строка 2\n…{short}\n***\n{short}…")
        );
    }
}
