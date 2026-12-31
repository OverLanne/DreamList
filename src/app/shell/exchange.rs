//! State exists only while the transfer sheet is open. Composition lists are paged;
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
const PAGE: usize = 64;

#[derive(Debug, Clone)]
pub struct ImportData {
    rows: Arc<Vec<Record>>,
    separator: String,
    duplicates: HashSet<usize>,
}

fn duplicate_indices(section: Section, library: &[Record], input: &[Record]) -> HashSet<usize> {
    let mut seen: HashSet<_> = library
        .iter()
        .map(|row| row.duplicate_key(section))
        .collect();
    input
        .iter()
        .enumerate()
        .filter_map(|(i, row)| (!seen.insert(row.duplicate_key(section))).then_some(i))
        .collect()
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
    Current(bool),
    ToggleRecord(usize),
    ArchivePreview,
    Format(String),
    Delimiter(String),
    Custom,
    Preset(String),
    Copy,
    Review,
    Page(usize),
    Inspect(usize),
    ToggleFolder(usize),
    SelectFile,
    Picked(Option<PathBuf>),
    Loaded(uuid::Uuid, Result<Arc<Vec<Record>>, String>),
    Read(uuid::Uuid, Result<ImportData, String>),
    Finish,
    Done(Result<Option<Box<Cinema>>, String>),
}
fn msg(a: Action) -> Message {
    Message::Exchange(a)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Preview {
    Closed,
    Archive,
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
    preview: Preview,
    pub(super) archive_motion: Transition,
    screen_group: String,
    screen_filter: String,
    limit_current: bool,
    visible: HashSet<String>,
    format: String,
    sep: String,
    custom: bool,
    copy: bool,
    exceptions: HashSet<usize>,
    skipped: HashSet<usize>,
    collapsed_folders: HashSet<usize>,
    library: Arc<Vec<Record>>,
    input: Arc<Vec<Record>>,
    groups: Vec<String>,
    selected: Vec<usize>,
    included_count: usize,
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

        for (i, r) in self.rows().iter().enumerate() {
            if !self.importing
                && (if self.limit_current {
                    !self.visible.contains(&r.source)
                } else {
                    self.group != "Все" && !r.groups.contains(&self.group)
                })
            {
                continue;
            }
            if !self.importing
                && !self.limit_current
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
            selected.push(i)
        }
        self.exceptions.retain(|i| self.duplicates.contains(i));
        // Manual exclusions belong to the open file, even if a filter hides them.
        self.review = false;
        self.preview = Preview::Closed;
        self.archive_motion = Transition::default();
        self.collapsed_folders.clear();
        self.selected = selected;

        self.recheck();
        self.page = 0;
        self.inspect = None;
    }
    fn recheck(&mut self) {
        let mut warnings = HashSet::new();
        let mut media = 0;
        let mut count = 0;
        for i in self.included() {
            count += 1;
            let row = &self.rows()[i];
            if self.format == "TXT" && row.collision(&self.sep) {
                warnings.insert(i);
            }
            if self.section == Section::Notes && !self.importing && !row.has_note_text() {
                media += 1;
            }
        }
        self.warnings = warnings;
        self.media_only = media;
        self.included_count = count;
        self.clamp_review();
    }
    fn toggle_record(&mut self, i: usize) {
        if self.selected.binary_search(&i).is_err() {
            return;
        }
        let exceptions = if self.duplicates.contains(&i) {
            &mut self.exceptions
        } else {
            &mut self.skipped
        };
        if !exceptions.remove(&i) {
            exceptions.insert(i);
        }
        // Only this row can change the totals. Do not scan other descriptions on a click.
        let media_only =
            self.section == Section::Notes && !self.importing && !self.rows()[i].has_note_text();
        if self.keep(i) {
            self.included_count += 1;
            self.media_only += usize::from(media_only);
            if self.format == "TXT" && self.rows()[i].collision(&self.sep) {
                self.warnings.insert(i);
            }
        } else {
            self.included_count -= 1;
            self.media_only -= usize::from(media_only);
            self.warnings.remove(&i);
            if self.inspect == Some(i) {
                self.inspect = None;
            }
        }
        self.clamp_review();
    }
    fn clamp_review(&mut self) {
        if self.review && self.warnings.is_empty() {
            self.review = false;
            self.inspect = None;
        }
        let total = if self.review {
            self.warnings.len()
        } else {
            self.selected.len()
        };
        self.page = self.page.min(total.saturating_sub(1) / PAGE);
    }
    fn keep(&self, i: usize) -> bool {
        if self.duplicates.contains(&i) {
            self.copy ^ self.exceptions.contains(&i)
        } else {
            !self.skipped.contains(&i)
        }
    }
    fn included(&self) -> impl Iterator<Item = usize> + '_ {
        self.selected.iter().copied().filter(|i| self.keep(*i))
    }
    fn count(&self) -> usize {
        self.included_count
    }
    fn format_valid(&self) -> bool {
        self.format != "TXT" || (self.media_only == 0 && files::valid_separator(&self.sep))
    }
    fn archive_page(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        let offset = self.page * PAGE;
        let before = offset
            - self
                .skipped
                .iter()
                .filter(|i| self.selected.binary_search(i).is_ok_and(|n| n < offset))
                .count();
        self.selected
            .iter()
            .copied()
            .skip(offset)
            .take(PAGE)
            .filter(|i| self.keep(*i))
            .enumerate()
            .map(move |(n, i)| (before + n, i))
    }
    fn can_visit(&self, step: usize) -> bool {
        !self.busy
            && step <= 2
            && step != self.step
            && (step < self.step
                || self.can_advance() && (step < 2 || self.format_valid() && self.count() > 0))
    }
    fn can_advance(&self) -> bool {
        !self.busy
            && !self.load_failed
            && (self.step == 0 || self.format_valid())
            && (!self.importing || self.file.is_some())
            && (self.count() > 0 || self.step == 0 && self.importing && !self.input.is_empty())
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
    fn note_exchange_conditions(&self) -> Vec<String> {
        let f = &self.nav.list.filter;
        let mut out = Vec::new();
        if !self.search_query.trim().is_empty() {
            out.push(format!("Поиск: {}", self.search_query.trim()))
        }
        let media: Vec<_> = [
            (f.photos, "Фото"),
            (f.videos, "Видео"),
            (f.no_media, "Без медиа"),
        ]
        .into_iter()
        .filter_map(|(on, label)| on.then_some(label))
        .collect();
        if !media.is_empty() {
            out.push(media.join(" или "));
        }
        if f.without_tabs {
            out.push("Без коллекции".into())
        }
        if let Some(tab) = self.tabs.iter().find(|t| Some(t.id) == f.tab) {
            out.push(format!("Коллекция: {}", tab.name))
        }
        if let Some(date) = f.from {
            out.push(format!("С {date}"))
        }
        if let Some(date) = f.through {
            out.push(format!("По {date}"))
        }
        if !f.tags.is_empty() {
            let names = self
                .tags
                .iter()
                .filter(|t| f.tags.contains(&t.id))
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let mode = match f.tag_match {
                crate::domain::query::TagMatch::Any => "Любой тег",
                crate::domain::query::TagMatch::All => "Все теги",
            };
            out.push(format!("{mode}: {names}"));
        }
        out
    }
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
        let action = msg(Action::Open(false));
        let label = "Обмен данными";
        let control = button(Icon::Exchange.view())
            .on_press_maybe(available.then_some(action.clone()))
            .padding(10)
            .style(|t, s| tokens::control(t, s, false, false));
        self.accessible_control(
            "catalog-exchange".into(),
            label,
            available,
            action,
            motion(
                MotionFx::Hover,
                crate::ui::tooltip::hint(control, label, iced::widget::tooltip::Position::Bottom),
            ),
        )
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
            let conditions = if backup {
                Vec::new()
            } else if section == Section::Cinema {
                self.cinema.exchange_conditions()
            } else {
                self.note_exchange_conditions()
            };
            let group = group.unwrap_or_else(|| "Все".into());
            let generation = uuid::Uuid::new_v4();
            self.exchange = Some(Box::new(State {
                generation,
                job: None,
                section,
                backup,
                importing: false,
                step: 0,
                screen_group: group.clone(),
                screen_filter: if conditions.is_empty() {
                    "Без фильтров".into()
                } else {
                    conditions.join(" · ")
                },
                group,
                filter: "Все".into(),
                preview: Preview::Closed,
                archive_motion: Transition::default(),
                limit_current: false,
                visible,
                format: if backup { "ZIP" } else { "TXT" }.into(),
                sep: "---".into(),
                custom: false,
                copy: false,
                exceptions: HashSet::new(),
                skipped: HashSet::new(),
                collapsed_folders: HashSet::new(),
                library: Arc::default(),
                input: Arc::default(),
                groups,
                selected: vec![],
                included_count: 0,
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
                Task::none()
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
        let reset_list = matches!(
            a,
            Action::Mode(_)
                | Action::Page(_)
                | Action::Review
                | Action::Read(..)
                | Action::Filter(_)
                | Action::Group(_)
                | Action::Current(_)
                | Action::Step(_)
                | Action::Format(_)
        );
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
                        s.library = data;
                        s.refresh();
                    }
                    Err(e) => {
                        s.load_failed = true;
                        s.error = e;
                    }
                }
            }
            Action::Mode(importing) => {
                if s.load_failed || importing == s.importing {
                    return Task::none();
                }
                s.sep = "---".into();
                s.custom = false;
                s.copy = false;
                s.exceptions.clear();
                s.skipped.clear();
                s.importing = importing;
                s.step = 0;
                s.format = "TXT".into();
                s.file = None;
                s.input = Arc::default();
                s.duplicates.clear();
                s.error.clear();
                s.review = false;
                s.refresh();
            }
            Action::Group(g) => {
                if s.limit_current {
                    return Task::none();
                }
                s.group = g;
                s.refresh()
            }
            Action::Filter(f) => {
                if s.limit_current {
                    return Task::none();
                }
                s.filter = f;
                s.refresh()
            }
            Action::ArchivePreview => {
                if !s.backup && !s.importing && s.step == 1 && s.format == "ZIP" {
                    s.preview = if s.preview == Preview::Archive {
                        Preview::Closed
                    } else {
                        Preview::Archive
                    };
                    self.last = None;
                    s.archive_motion.target(
                        if s.preview == Preview::Archive {
                            1.
                        } else {
                            0.
                        },
                        0.24,
                        self.reduce || self.system_reduce,
                    );
                }
            }
            Action::ToggleRecord(i) => s.toggle_record(i),
            Action::Current(current) => {
                if s.limit_current == current {
                    return Task::none();
                }
                s.limit_current = current;
                s.refresh();
            }
            Action::Step(i) => {
                if s.can_visit(i) {
                    s.preview = Preview::Closed;
                    s.archive_motion = Transition::default();
                    s.step = i;
                    s.review = false;
                    s.page = 0;
                    s.inspect = None;
                    s.error.clear()
                }
            }
            Action::Format(f) => {
                if s.format == f {
                    return Task::none();
                }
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
                s.recheck()
            }
            Action::Copy => {
                s.copy = !s.copy;
                s.exceptions.clear();
                s.recheck();
            }
            Action::Preset(d) => {
                s.custom = false;
                s.sep = d;
                s.error.clear();
                s.recheck();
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
                    let library = s.library.clone();
                    s.file = Some(path.clone());
                    let generation = s.generation;
                    return super::super::worker::run(
                        move || {
                            files::read(section, &path)
                                .map(|(rows, separator)| ImportData {
                                    duplicates: duplicate_indices(section, &library, &rows),
                                    rows: Arc::new(rows),
                                    separator,
                                })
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
                let selected = s.included().collect::<Vec<_>>();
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
            Action::Picked(None) => {}
            Action::Read(_, r) => {
                s.busy = false;
                match r {
                    Ok(data) => {
                        s.skipped.clear();
                        s.input = data.rows;
                        s.duplicates = data.duplicates;
                        s.copy = false;
                        s.exceptions.clear();
                        s.sep = data.separator;
                        s.refresh();
                        s.step = 1
                    }
                    Err(e) => {
                        s.step = 0;
                        s.file = None;
                        s.format = "TXT".into();
                        s.sep = "---".into();
                        s.copy = false;
                        s.custom = false;
                        s.skipped.clear();
                        s.duplicates.clear();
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
        if reset_list {
            return iced::widget::operation::scroll_to(
                "exchange-rows",
                iced::widget::operation::AbsoluteOffset {
                    x: None,
                    y: Some(0.),
                },
            );
        }
        Task::none()
    }
}
impl State {
    pub(super) fn panel<'a>(&'a self, shell: &Shell) -> Element<'a, Message> {
        use iced::widget::{Space, scrollable};
        let muted = tokens::muted(shell.light_theme);
        use crate::ui::icons::Icon;
        let bold = iced::Font {
            weight: iced::font::Weight::Bold,
            ..crate::ui::fonts::FAMILY
        };
        let accent = tokens::accent(shell.light_theme);
        let title: Element<Message> = if self.backup {
            column![
                text("Настройки / Библиотека").size(12).color(muted),
                text("Архив библиотеки").size(17).font(bold)
            ]
            .into()
        } else {
            row![
                Icon::FolderSync
                    .view()
                    .width(21)
                    .height(21)
                    .style(move |_, _| iced::widget::svg::Style {
                        color: Some(accent)
                    }),
                text("Обмен данными").size(19).font(bold)
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center)
            .into()
        };
        let mut heading = row![container(title).width(Fill)].align_y(iced::Alignment::Center);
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
                .id("exchange-mode")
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
            let headline = text("Архив библиотеки").size(18).font(bold);
            let content = column![
                row![archive.width(18).height(18), headline.width(Fill), cross]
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
            .spacing(8);
            return container(content)
                .padding([12, 16])
                .width((shell.size.width - 40.).min(400.))
                .style(tokens::panel)
                .into();
        }
        let next = if self.backup {
            "Сохранить в ZIP…"
        } else if self.step == 0 {
            "К формату"
        } else if self.step == 1 {
            "К проверке"
        } else if self.importing {
            "Импортировать"
        } else {
            "Сохранить…"
        };
        let next_color = if self.busy || !self.backup && !self.can_advance() {
            muted
        } else {
            accent
        };
        let mut next_label = row![text(next).size(14).color(next_color)]
            .align_y(iced::Alignment::Center)
            .spacing(5);
        if !self.backup && self.step < 2 {
            next_label = next_label.push(Icon::Next.tinted(14., next_color));
        }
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
                    "Обработка…".to_owned()
                } else if self.backup {
                    String::new()
                } else {
                    format!(
                        "{}   ·   {}   ·   Выбрано: {}",
                        self.section.label(),
                        self.format,
                        self.count()
                    )
                })
                .size(13)
                .color(muted),
                button(next_label)
                    .style(move |t, status| {
                        let mut style = tokens::control(t, status, true, false);
                        if status != button::Status::Disabled {
                            style.text_color = accent;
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
        let caption = |message: &'static str| text(message).size(12).color(muted);
        let mut hint = None;
        let mut main = column![].spacing(12);
        let mut top = column![].spacing(16);
        let mut steps = column![].width(176);
        if self.backup {
            main=main.push(text("В архив войдут заметки, кинотека, вложения, обложки, связи и корзина. Место сохранения вы выберете на следующем шаге.").size(15));
        } else {
            let filename = if self.importing {
                self.file
                    .as_deref()
                    .and_then(|p| p.file_name())
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Выберите файл".into())
            } else {
                self.export_name()
            };
            let info = if self.importing && self.file.is_none() {
                if self.section == Section::Cinema {
                    "TXT или XLSX".into()
                } else {
                    "TXT".into()
                }
            } else {
                let kind = match self.format.as_str() {
                    "XLSX" => "Таблица Excel",
                    "ZIP" => "Архив с вложениями",
                    _ => "Текстовый файл",
                };
                format!(
                    "{kind}   ·   Записей: {}   ·   {}",
                    self.count(),
                    if self.importing {
                        "Импорт"
                    } else if self.format == "ZIP" {
                        "С медиа"
                    } else if self.section == Section::Cinema {
                        "Без обложек"
                    } else {
                        "Без вложений"
                    }
                )
            };
            let hero = column![
                (if self.format == "ZIP" {
                    Icon::Archive
                } else {
                    Icon::FileText
                })
                .view()
                .width(40)
                .height(40)
                .style(move |_, _| iced::widget::svg::Style {
                    color: Some(accent)
                }),
                container(text(filename).size(21).font(bold))
                    .height(28)
                    .clip(true),
                text(info).size(12).color(muted)
            ]
            .spacing(5)
            .align_x(iced::Alignment::Center);

            let icons = [Icon::SourceFilter, Icon::FileOptions, Icon::ListChecks];
            for (i, label) in [
                if self.importing {
                    "Источник"
                } else {
                    "Выборка"
                },
                "Формат",
                "Проверка",
            ]
            .into_iter()
            .enumerate()
            {
                let current = i == self.step;
                let color = if i <= self.step { accent } else { muted };
                if i > 0 {
                    steps = steps.push(
                        container(container(Space::new()).width(2).height(30).style(move |_| {
                            container::Style::default().background(
                                color.scale_alpha(if i <= self.step { 1. } else { 0.28 }),
                            )
                        }))
                        .center_x(26),
                    );
                }
                let num = container(text((i + 1).to_string()).size(13).color(if current {
                    shell.theme().extended_palette().primary.base.text
                } else {
                    color
                }))
                .center(26)
                .style(move |_| container::Style {
                    background: current.then_some(accent.into()),
                    border: iced::border::rounded(13)
                        .width(1.)
                        .color(color.scale_alpha(0.65)),
                    ..Default::default()
                });
                let glyph = icons[i].tinted(16., color);
                let detail = match i {
                    0 if self.importing && self.file.is_none() => "Выберите файл".into(),
                    0 => format!("Выбрано: {}", self.count()),
                    1 if self.importing && self.file.is_none() => "По файлу".into(),
                    1 => self.format.clone(),
                    _ if self.importing => "К добавлению".into(),
                    _ => "Состав файла".into(),
                };
                let line = row![
                    num,
                    column![
                        text(label).size(14).color(if current {
                            accent
                        } else {
                            shell.theme().palette().text
                        }),
                        text(detail).size(12).color(muted)
                    ]
                    .spacing(2)
                    .width(Fill),
                    glyph
                ]
                .spacing(12)
                .align_y(iced::Alignment::Center);
                steps = steps.push(
                    container(
                        button(line)
                            .width(Fill)
                            .padding(iced::Padding::from([4, 0]).right(8))
                            .style(move |_, status| {
                                let alpha = match status {
                                    button::Status::Hovered => 0.09,
                                    button::Status::Pressed => 0.16,
                                    _ => 0.,
                                };
                                button::Style {
                                    background: Some(accent.scale_alpha(alpha).into()),
                                    border: iced::border::rounded(8),
                                    ..Default::default()
                                }
                            })
                            .on_press_maybe(self.can_visit(i).then(|| msg(Action::Step(i)))),
                    )
                    .id([
                        "exchange-step-0",
                        "exchange-step-1",
                        "exchange-step-2",
                    ][i]),
                );
            }
            top = top
                .push(container(hero).center_x(Fill))
                .push(iced::widget::rule::horizontal(1));
            match self.step {
                0 if self.importing => {
                    hint = Some(if self.section == Section::Cinema {
                        "Текстовый список TXT или книга XLSX с листом «Тайтлы»."
                    } else {
                        "Один TXT со всеми заметками и локальными номерами связей."
                    });
                    main = main.push(text("Исходный файл").size(15)).push(control(
                        "Выбрать файл…",
                        Action::SelectFile,
                        true,
                    ));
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
                    let group = motion(
                        MotionFx::Menu,
                        pick_list(groups, Some(self.group.clone()), |v| msg(Action::Group(v)))
                            .style(tokens::dropdown)
                            .menu_style(tokens::dropdown_menu)
                            .padding([8, 10])
                            .text_size(14)
                            .width(Fill),
                    );
                    let filter = motion(
                        MotionFx::Menu,
                        pick_list(filters, Some(self.filter.as_str()), |v| {
                            msg(Action::Filter(v.into()))
                        })
                        .style(tokens::dropdown)
                        .menu_style(tokens::dropdown_menu)
                        .padding([8, 10])
                        .text_size(14)
                        .width(Fill),
                    );
                    let group_label = text(if self.section == Section::Cinema {
                        "Группа"
                    } else {
                        "Коллекция"
                    })
                    .color(muted)
                    .size(12);
                    let filter_label = text("Фильтр").color(muted).size(12);
                    let locked = |value: &'a str| -> Element<'a, Message> {
                        iced::widget::tooltip(
                            text_input("", value)
                                .padding([8, 10])
                                .size(14)
                                .style(tokens::input),
                            text(value).size(13),
                            iced::widget::tooltip::Position::Top,
                        )
                        .into()
                    };
                    let group: Element<'a, Message> = if self.limit_current {
                        locked(&self.screen_group)
                    } else {
                        group
                    };
                    let filter: Element<'a, Message> = if self.limit_current {
                        locked(&self.screen_filter)
                    } else {
                        filter
                    };
                    let source = container(
                        row![
                            control("Из библиотеки", Action::Current(false), !self.limit_current),
                            control("С экрана", Action::Current(true), self.limit_current)
                        ]
                        .spacing(3),
                    )
                    .padding(3)
                    .style(tokens::card_frame);
                    let title = if self.section == Section::Cinema {
                        "Откуда взять тайтлы"
                    } else {
                        "Откуда взять заметки"
                    };
                    main = main
                        .push(text(title).size(15).font(bold))
                        .push(source)
                        .push(column![group_label, group].spacing(6))
                        .push(column![filter_label, filter].spacing(6));
                    main = main.push(container(caption(if self.limit_current {
                        "Используются текущие поиск и фильтры. Снимите галочки у лишних записей."
                    } else {
                        "Снимите галочки у записей, которые не нужно экспортировать."
                    })).id("exchange-tip"));
                }
                1 if self.importing => {
                    hint = Some("На следующем шаге можно проверить состав перед импортом.");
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
                    let notes = self.section == Section::Notes;
                    main = main.push(text("Формат файла").size(15).font(bold)).push(
                        container(
                            row![
                                control(
                                    if notes {
                                        "TXT · Без вложений"
                                    } else {
                                        "TXT · Текст"
                                    },
                                    Action::Format("TXT".into()),
                                    self.format == "TXT"
                                ),
                                control(
                                    if notes {
                                        "ZIP · С вложениями"
                                    } else {
                                        "XLSX · Excel"
                                    },
                                    Action::Format(other.into()),
                                    self.format == other
                                )
                            ]
                            .spacing(3),
                        )
                        .padding(3)
                        .style(tokens::card_frame),
                    );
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
                        main = main
                            .push(
                                container(text("Разделитель записей").size(14).font(bold))
                                    .padding(iced::Padding::ZERO.top(10)),
                            )
                            .push(opts);
                        if self.custom {
                            main = main.push(
                                text_input("Разделитель", &self.sep)
                                    .width(Fill)
                                    .on_input(|s| msg(Action::Delimiter(s)))
                                    .style(tokens::input),
                            )
                        }
                        main = main.push(
                            caption("Отдельная строка между записями. В описании такая строка сохраняется с отступом."),
                        );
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
                                "Проверить совпадения"
                            };
                            main = main.push(notice(column![
                                text(format!("Совпадения в описаниях и комментариях · {}",self.warnings.len())).size(14).font(bold),
                                text("Строка защищена отступом. Если удалить его вручную, импорт может разделить текст неверно.").size(12),
                                button(row![
                                    text(link).size(13).font(bold),
                                    (!self.review).then(|| Icon::ChevronRight.inline(14.))
                                ].align_y(iced::Alignment::Center).spacing(3)).padding(0).style(button::text).on_press(msg(Action::Review))
                            ].spacing(3),shell.light_theme));
                        }
                    } else if self.format == "ZIP" {
                        let progress = self.archive_motion.value();
                        let open = self.preview == Preview::Archive;
                        let selector_height = 88. * (1. - progress);
                        let selector = container(
                            iced::widget::pin(main)
                                .y(selector_height - 88.)
                                .height(selector_height),
                        )
                        .clip(true);
                        let label = row![
                            text("Содержимое архива").font(bold).size(15).width(Fill),
                            open.then(|| button(text("Скрыть").size(13).color(accent))
                                .padding([2, 0])
                                .style(button::text)
                                .on_press(msg(Action::ArchivePreview)))
                        ]
                        .height(24)
                        .align_y(iced::Alignment::Center);
                        let header = button(
                            row![
                                Icon::Archive
                                    .view()
                                    .width(16)
                                    .height(16)
                                    .style(move |_, _| iced::widget::svg::Style {
                                        color: Some(accent)
                                    }),
                                text(self.export_name())
                                    .width(Fill)
                                    .font(bold)
                                    .size(14)
                                    .color(accent),
                                (if open {
                                    Icon::ChevronUp
                                } else {
                                    Icon::ChevronDown
                                })
                                .tinted(15., accent)
                            ]
                            .spacing(9)
                            .align_y(iced::Alignment::Center),
                        )
                        .on_press(msg(Action::ArchivePreview))
                        .width(Fill)
                        .padding([8, 12])
                        .style(move |_, status| {
                            let hover =
                                matches!(status, button::Status::Hovered | button::Status::Pressed);
                            button::Style {
                                background: Some(
                                    accent.scale_alpha(if hover { 0.19 } else { 0.11 }).into(),
                                ),
                                text_color: if hover {
                                    accent
                                } else {
                                    iced::Color::TRANSPARENT
                                },
                                border: iced::Border::default()
                                    .width(1)
                                    .color(accent.scale_alpha(0.26))
                                    .rounded(if open || progress > 0. {
                                        iced::border::top(7)
                                    } else {
                                        iced::border::radius(7)
                                    }),
                                ..Default::default()
                            }
                        });
                        const RAIL_GAP: f32 = 8.;
                        let inset = iced::Padding::ZERO.right(RAIL_GAP + 6.);
                        let mut archive = column![
                            container(label).padding(inset),
                            container(header).padding(inset)
                        ]
                        .spacing(4);
                        if progress > 0. || open {
                            let mut folders = column![].spacing(6);
                            let mut page = self.archive_page().peekable();
                            if page.peek().is_none() {
                                folders = folders.push(
                                    text("На этой странице нет выбранных записей")
                                        .size(12)
                                        .color(muted),
                                );
                            }
                            for (index, i) in page {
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
                                        container(chevron.view().width(12).height(12))
                                            .center_x(GUTTER),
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
                                            container(iced::widget::rule::vertical(1))
                                                .center_x(GUTTER),
                                            entries
                                        ]
                                        .spacing(6)
                                    ]
                                    .spacing(2),
                                );
                            }
                            let tree = container(folders).width(Fill).padding([8, 12]).style(|t| {
                                container::Style {
                                    background: Some(t.palette().text.scale_alpha(0.045).into()),
                                    border: tokens::card_frame(t)
                                        .border
                                        .rounded(iced::border::bottom(7)),
                                    ..Default::default()
                                }
                            });
                            archive = archive.push(
                                super::scrollable(tree)
                                    .direction(scrollable::Direction::Vertical(
                                        super::scrollbar().spacing(RAIL_GAP),
                                    ))
                                    .height(Fill),
                            );
                        }
                        main = column![selector, archive];
                        hint = Some(if open && self.selected.len() > PAGE {
                            "Показаны выбранные папки текущей страницы. Листайте состав файла справа."
                        } else if open {
                            "Для заметки без заголовка имя папки состоит из даты и номера в архиве."
                        } else {
                            "Для каждой заметки в ZIP будет создана папка с описанием и вложениями."
                        });
                    } else {
                        hint = Some(
                            "Лист «Тайтлы». Одна строка на карточку, отдельные колонки для хронологии, произведения и порядка.",
                        )
                    }
                }
                _ => {
                    use crate::ui::icons::Icon;
                    let format_detail = match self.format.as_str() {
                        "ZIP" => "ZIP · отдельная папка на заметку".to_owned(),
                        "XLSX" => "XLSX · лист «Тайтлы»".to_owned(),
                        _ => format!("TXT · разделитель {}", self.sep),
                    };
                    let symbol = |icon: Icon, size, color| {
                        icon.view()
                            .width(size)
                            .height(size)
                            .style(move |_, _| iced::widget::svg::Style { color: Some(color) })
                    };
                    let point = |title: &'static str, detail: String| {
                        row![
                            symbol(Icon::Check, 18, accent),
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
                            if self.limit_current {
                                "Текущая выдача"
                            } else if self.group == "Все" {
                                self.section.label()
                            } else {
                                self.group.as_str()
                            },
                            self.count()
                        )
                    };
                    let mut checks = column![
                        container(
                            text(if self.importing {
                                "Перед импортом"
                            } else {
                                "Перед сохранением"
                            })
                            .font(bold)
                            .size(16)
                        )
                        .padding(iced::Padding::ZERO.bottom(6)),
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
                    .spacing(4);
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
                                            row![
                                                text(if self.review {
                                                    "Вернуться ко всей выборке".to_owned()
                                                } else {
                                                    format!(
                                                        "Проверить записи с совпадениями · {}",
                                                        self.warnings.len()
                                                    )
                                                })
                                                .size(13)
                                                .color(warn),
                                                (!self.review)
                                                    .then(|| Icon::ChevronRight.tinted(14., warn))
                                            ]
                                            .align_y(iced::Alignment::Center)
                                            .spacing(3)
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
                    hint = Some(if self.importing {
                        "Будут созданы новые карточки. Связи с пропущенными записями будут опущены."
                    } else {
                        "Место сохранения файла вы выберете после нажатия «Сохранить…»."
                    });
                    main = main.push(super::scrollable(checks).height(Fill));
                }
            }
        }
        let mut body: Element<'_, Message> = if !self.backup
            && (self.step == 0 || self.step == 1 && (self.importing || self.format != "ZIP"))
        {
            super::scrollable(main).height(Fill).into()
        } else {
            main.into()
        };
        if !self.backup {
            let warn = if shell.light_theme {
                iced::Color::from_rgb8(143, 83, 25)
            } else {
                iced::Color::from_rgb8(227, 174, 109)
            };
            let only_warn = self.review && self.format == "TXT";
            let heading = row![
                text(if only_warn {
                    "Проверка совпадений"
                } else {
                    if self.importing {
                        "К добавлению"
                    } else {
                        "Состав файла"
                    }
                })
                .font(bold)
                .size(15)
                .width(Fill),
                text(if only_warn {
                    format!("Совпадений: {}", self.warnings.len())
                } else {
                    format!("{} из {}", self.count(), self.selected.len())
                })
                .size(13)
                .color(accent)
            ]
            .align_y(iced::Alignment::Center);
            let mut side = column![].spacing(8);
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
                label = label.push(
                    container(text(sub).size(11).color(muted))
                        .height(15)
                        .clip(true),
                );
                let kept = self.keep(i);
                let check = iced::widget::checkbox(kept)
                    .size(16)
                    .on_toggle(move |_| msg(Action::ToggleRecord(i)))
                    .style(
                        move |theme: &iced::Theme, _| iced::widget::checkbox::Style {
                            background: if kept {
                                accent
                            } else {
                                theme.palette().background
                            }
                            .into(),
                            icon_color: theme.extended_palette().primary.base.text,
                            border: iced::border::rounded(4).width(1.).color(if kept {
                                accent
                            } else {
                                muted
                            }),
                            text_color: None,
                        },
                    );
                let mut item = row![motion(MotionFx::Check(kept), check), label]
                    .spacing(10)
                    .align_y(iced::Alignment::Center);
                if warning {
                    item = item.push(
                        button(
                            (if self.inspect == Some(i) {
                                Icon::ChevronDown
                            } else {
                                Icon::ChevronRight
                            })
                            .tinted(16., warn),
                        )
                        .padding([4, 8])
                        .style(button::text)
                        .on_press(msg(Action::Inspect(i))),
                    );
                }
                side = side.push(item);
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
                            Action::ToggleRecord(i),
                            self.keep(i),
                        ))
                    }
                }
            }
            let pagebar = (total > PAGE).then(|| {
                row![
                    text(format!(
                        "{}–{} из {}",
                        self.page * PAGE + 1,
                        ((self.page + 1) * PAGE).min(total),
                        total
                    ))
                    .size(12)
                    .color(muted)
                    .width(Fill),
                    button(Icon::ChevronLeft.inline(15.))
                        .style(|t, s| tokens::control(t, s, false, false))
                        .on_press_maybe(
                            (self.page > 0).then(|| msg(Action::Page(self.page.saturating_sub(1))))
                        ),
                    text(format!("{} / {}", self.page + 1, total.div_ceil(PAGE))).size(12),
                    button(Icon::ChevronRight.inline(15.))
                        .style(|t, s| tokens::control(t, s, false, false))
                        .on_press_maybe(
                            ((self.page + 1) * PAGE < total)
                                .then(|| msg(Action::Page(self.page + 1)))
                        )
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center)
            });
            if total == 0 {
                side = side.push(
                    text(if self.busy {
                        "Загрузка…"
                    } else if self.importing && self.file.is_none() {
                        "Здесь появятся записи из файла"
                    } else {
                        "Нет подходящих записей"
                    })
                    .size(13)
                    .color(muted),
                );
            }
            let list = super::scrollable(container(side).padding(iced::Padding::ZERO.right(14)))
                .id("exchange-rows")
                .height(Fill)
                .width(Fill);
            let records = column![
                container(heading).id("exchange-count"),
                iced::widget::rule::horizontal(1),
                list,
                pagebar
            ]
            .spacing(9)
            .width(248);
            let left = motion(
                MotionFx::Switch(
                    self.step,
                    format!("exchange-{}-{}", self.importing, self.step),
                ),
                column![body, hint.map(caption)].spacing(8).height(Fill),
            );
            body = row![
                steps,
                iced::widget::rule::vertical(1),
                container(left)
                    .id("exchange-options")
                    .width(Fill)
                    .height(Fill),
                iced::widget::rule::vertical(1),
                records
            ]
            .spacing(18)
            .into();
        }
        let mut panel = column![
            container(heading).padding([10, 18]),
            iced::widget::rule::horizontal(1),
            container(top.push(container(body).height(Fill)))
                .padding([12, 18])
                .width(Fill)
                .height(Fill)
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
                .push(container(footer).padding([10, 18])),
        )
        .padding(1)
        .height(if self.backup {
            220.
        } else {
            (shell.size.height - 40.).min(624.)
        })
        .width((shell.size.width - 40.).min(if self.backup { 456. } else { 844. }))
        .style(tokens::panel)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_source_uses_visible_ids_and_restores_library_filters() {
        let profile = Shell::create_demo_profile().unwrap();
        let session = Session::from_settings(&profile.path().join("settings"))
            .unwrap()
            .unwrap();
        let rows = files::load(&session.library.lock().unwrap(), Section::Notes).unwrap();
        let mut shell = Shell::with_demo(false);
        shell.loader.state = LoadState::Ready(session);
        let _ = shell.exchange_update(Action::Open(false));
        let state = shell.exchange.as_mut().unwrap();
        state.visible = [rows[0].source.clone()].into_iter().collect();
        state.library = Arc::new(rows);
        state.busy = false;
        let _ = shell.exchange_update(Action::Filter("С медиа".into()));
        assert_eq!(shell.exchange.as_ref().unwrap().count(), 0);
        let _ = shell.exchange_update(Action::Current(true));
        assert_eq!(shell.exchange.as_ref().unwrap().selected, vec![0]);
        let _ = shell.exchange_update(Action::Filter("Все".into()));
        let _ = shell.exchange_update(Action::Current(false));
        assert_eq!(shell.exchange.as_ref().unwrap().count(), 0);
    }

    #[test]
    fn archive_waits_for_confirmation_before_opening_the_picker() {
        let profile = Shell::create_demo_profile().unwrap();
        let mut shell = Shell::with_demo(false);
        shell.loader.state = LoadState::Ready(
            Session::from_settings(&profile.path().join("settings"))
                .unwrap()
                .unwrap(),
        );
        assert_eq!(shell.exchange_update(Action::Open(true)).units(), 0);
        let state = shell.exchange.as_ref().unwrap();
        assert!(state.backup && state.visible() && !state.running());
        assert!(shell.exchange_update(Action::Finish).units() > 0);
        let _ = shell.exchange_update(Action::Picked(None));
        assert!(shell.exchange.as_ref().unwrap().visible());
    }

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
#[cfg(test)]
mod selection_tests {
    use super::*;
    fn setup() -> (tempfile::TempDir, Shell) {
        let profile = Shell::create_demo_profile().unwrap();
        let session = Session::from_settings(&profile.path().join("settings"))
            .unwrap()
            .unwrap();
        let rows = files::load(&session.library.lock().unwrap(), Section::Cinema).unwrap();
        let mut shell = Shell::with_demo(true);
        let _ = shell.update(Message::Navigate(Intent::Page(Page::Cinema)));
        shell.loader.state = LoadState::Ready(session);
        let _ = shell.exchange_update(Action::Open(false));
        let generation = shell.exchange.as_ref().unwrap().generation;
        let _ = shell.exchange_update(Action::Loaded(generation, Ok(Arc::new(rows))));
        (profile, shell)
    }
    #[test]
    fn invalid_separator_can_be_corrected_after_going_back() {
        let (_profile, mut shell) = setup();
        for action in [
            Action::Step(1),
            Action::Format("TXT".into()),
            Action::Custom,
            Action::Delimiter(String::new()),
            Action::Step(0),
            Action::Step(2),
        ] {
            let _ = shell.exchange_update(action);
        }
        let s = shell.exchange.as_ref().unwrap();
        assert_eq!(s.step, 0);
        assert!(s.can_advance());
        let _ = shell.exchange_update(Action::Step(1));
        let s = shell.exchange.as_ref().unwrap();
        assert_eq!(s.step, 1);
        assert!(!s.can_advance());
        let _ = shell.exchange_update(Action::Preset("---".into()));
        assert!(shell.exchange.as_ref().unwrap().can_advance());
    }
    #[test]
    fn archive_pages_keep_global_folder_numbers_after_exclusions() {
        let (_profile, mut shell) = setup();
        let s = shell.exchange.as_mut().unwrap();
        s.selected = (1..=PAGE + 3).collect();
        s.skipped.extend([0, 2, PAGE + 1]);
        assert_eq!(s.archive_page().count(), PAGE - 1);
        s.page = 1;
        assert_eq!(
            s.archive_page().collect::<Vec<_>>(),
            [(PAGE - 1, PAGE + 2), (PAGE, PAGE + 3)]
        );
    }
    #[test]
    fn exclusions_survive_filters_and_match_the_export_count() {
        let (_profile, mut shell) = setup();
        let s = shell.exchange.as_mut().unwrap();
        let first = s.selected[0];
        s.toggle_record(first);
        s.limit_current = true;
        s.visible.clear();
        s.refresh();
        assert_eq!(s.count(), 0);
        s.limit_current = false;
        s.refresh();
        assert!(!s.keep(first));
        for i in s.selected.clone() {
            s.toggle_record(i);
            assert_eq!(s.count(), s.included().count());
        }
        assert_eq!(s.count(), 1);
        s.toggle_record(first);
        assert!(!s.can_advance());
        s.toggle_record(usize::MAX);
        assert_eq!(s.count(), 0);
    }
    #[test]
    fn manual_choice_drives_file_and_import() {
        let (_profile, mut shell) = setup();
        let _ = shell.exchange_update(Action::ToggleRecord(0));
        let dir = tempfile::tempdir().unwrap();
        for fmt in ["TXT", "XLSX"] {
            let _ = shell.exchange_update(Action::Format(fmt.into()));
            let s = shell.exchange.as_ref().unwrap();
            let LoadState::Ready(session) = &shell.loader.state else {
                panic!()
            };
            let path = dir.path().join(format!("test.{}", fmt.to_lowercase()));
            let ids = s.included().collect::<Vec<_>>();
            assert_eq!(ids.len(), s.count());
            assert_eq!(ids.len(), 6);
            files::export(
                &session.library.lock().unwrap(),
                s.section,
                s.rows(),
                &ids,
                fmt,
                "---",
                &path,
            )
            .unwrap();
            let (rows, _) = files::read(s.section, &path).unwrap();
            assert_eq!(rows.len(), 6);
            assert!(rows.iter().all(|row| row.name() != s.rows()[0].name()));
        }
        let _ = shell.exchange_update(Action::Mode(true));
        let s = shell.exchange.as_mut().unwrap();
        s.input = s.library.clone();
        s.duplicates = duplicate_indices(s.section, &s.library, &s.input);
        s.refresh();
        assert_eq!(s.count(), 0);
        let _ = shell.exchange_update(Action::ToggleRecord(0));
        assert_eq!(shell.exchange.as_ref().unwrap().count(), 1);
        let _ = shell.exchange_update(Action::Copy);
        assert_eq!(shell.exchange.as_ref().unwrap().count(), 7);
    }
    #[test]
    fn failed_replacement_clears_import_state() {
        let (_profile, mut shell) = setup();
        let _ = shell.exchange_update(Action::Mode(true));
        let s = shell.exchange.as_mut().unwrap();
        let generation = s.generation;
        s.step = 1;
        s.sep = "+++ ".into();
        s.file = Some("bad.txt".into());
        s.duplicates.insert(0);
        s.busy = true;
        let _ = shell.exchange_update(Action::Read(generation, Err("Ошибка".into())));
        let s = shell.exchange.as_ref().unwrap();
        assert_eq!((s.step, s.sep.as_str()), (0, "---"));
        assert!(s.file.is_none() && s.duplicates.is_empty() && !s.can_visit(1));
        assert_eq!(s.error, "Ошибка");
    }
    #[test]
    fn steps_preserve_selection_and_require_import_source() {
        let (_profile, mut shell) = setup();
        let _ = shell.exchange_update(Action::ToggleRecord(0));
        for i in [2, 0, 1, 2, 0] {
            let _ = shell.exchange_update(Action::Step(i));
            let s = shell.exchange.as_ref().unwrap();
            assert_eq!(s.step, i);
            assert!(!s.keep(0));
        }
        let _ = shell.exchange_update(Action::Mode(true));
        let s = shell.exchange.as_mut().unwrap();
        assert!(!s.can_visit(1) && !s.can_visit(2));
        s.input = s.library.clone();
        s.duplicates = duplicate_indices(s.section, &s.library, &s.input);
        s.file = Some("test.txt".into());
        s.refresh();
        assert_eq!(s.count(), 0);
        assert!(s.can_visit(1) && !s.can_visit(2));
    }
    #[test]
    #[ignore]
    fn render_exchange_steps() {
        let (_profile, mut s) = setup();
        for (w, h) in [(900., 640.), (1280., 850.)] {
            s.size = Size::new(w, h);
            for step in 0..=2 {
                let _ = s.exchange_update(Action::Step(step));
                let layout = super::super::visual_tests::render(&s, &format!("transfer-{step}"));
                assert!((layout.0["exchange-mode"].center_x() - w / 2.).abs() < 1.);
                assert!(
                    layout.0["exchange-count"].y + layout.0["exchange-count"].height
                        < layout.0["exchange-rows"].y
                );
            }
        }
        s.size = Size::new(900., 640.);
        s.light_theme = true;
        let _ = s.exchange_update(Action::Step(1));
        let _ = s.exchange_update(Action::Custom);
        super::super::visual_tests::render(&s, "transfer-custom");
        let _ = s.exchange_update(Action::Mode(true));
        super::super::visual_tests::render(&s, "transfer-import");
        let _ = s.exchange_update(Action::Close);
        let _ = s.update(Message::Navigate(Intent::Page(Page::List)));
        let _ = s.exchange_update(Action::Open(false));
        let generation = s.exchange.as_ref().unwrap().generation;
        let LoadState::Ready(session) = &s.loader.state else {
            panic!()
        };
        let notes = files::load(&session.library.lock().unwrap(), Section::Notes).unwrap();
        let _ = s.exchange_update(Action::Loaded(generation, Ok(Arc::new(notes))));
        let _ = s.exchange_update(Action::Step(1));
        let _ = s.exchange_update(Action::Format("ZIP".into()));
        super::super::visual_tests::render(&s, "transfer-zip");
    }
}
