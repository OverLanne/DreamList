//! Two-page shell. --demo exercises navigation without touching a user library.
use super::card_session::{CardSession, SaveNotice};
use super::navigation::{Dialog, Effect, Intent, LeaveChoice, Navigation, Overlay, Page};
use super::{
    loading::{LoadState, Loader},
    session::Session,
};
use crate::{
    domain::{
        ids::CardId,
        model::{CardManifest, SavedCard},
        rich_text::Document,
    },
    ui::{card_layout::Density, motion::Transition, theme as tokens},
};
use iced::{
    Element, Fill, Size, Subscription, Task,
    widget::{
        button, column, container, float, mouse_area, opaque, row, scrollable, stack, text,
        text_input,
    },
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Instant,
};
#[derive(Debug, Clone, PartialEq, Eq)]
enum Focus {
    Home,
    List,
    Settings,
    New,
    Search,
    Tab(usize),
    Card(CardId),
    Close,
    Title,
    Note,
    Edit,
    Save,
    Reduce,
    ConfirmSave,
    Discard,
    Cancel,
}
#[derive(Debug, Clone)]
pub enum Message {
    Loaded(
        super::navigation::RequestToken,
        Result<Option<Session>, String>,
    ),
    Editable(CardId, Result<Arc<Mutex<CardSession>>, String>),
    Persisted(Result<(SavedCard, SaveNotice), String>),
    Navigate(Intent),
    Key(iced::keyboard::Event),
    Resize(Size),
    Tick(Instant),
    Hover(CardId),
    Leave(CardId),
    Search(String),
    Tab(usize),
    Scroll(f32),
    Positions(bool, crate::ui::positions::Positions),
    Title(String),
    Note(String),
    Edit,
    Save,
    Reduce,
    Choice(LeaveChoice),
    Noop,
    Dismiss,
}
pub struct Shell {
    nav: Navigation,
    loader: Loader<Session>,
    card_session: Option<Arc<Mutex<CardSession>>>,
    demo: bool,
    cards: Vec<SavedCard>,
    tabs: Vec<crate::domain::model::Tab>,
    size: Size,
    focus: Option<Focus>,
    return_focus: Option<Focus>,
    dialog_focus: Option<Focus>,
    hover: Option<CardId>,
    motion: HashMap<CardId, (Transition, Transition)>,
    density: Transition,
    last: Option<Instant>,
    reduce: bool,
    system_reduce: bool,
    editing: bool,
    title: String,
    note: String,
    original_reduce: bool,
    tab: usize,
    error: String,
}
impl Default for Shell {
    fn default() -> Self {
        Self::with_demo(std::env::args().any(|arg| arg == "--demo"))
    }
}
impl Shell {
    pub fn with_demo(demo: bool) -> Self {
        let tabs = crate::domain::model::Catalog::default().tabs;
        let mut cards = vec![];
        if demo {
            let source: CardManifest =
                serde_json::from_str(include_str!("../../tests/fixtures/no_title/card.json"))
                    .expect("fixture");
            for (index, title) in [
                Some("Тихий берег"),
                None,
                Some("Лестница в облаках"),
                Some("Возвращение"),
                Some("Свет в окне"),
                Some("Ночной поезд"),
            ]
            .into_iter()
            .enumerate()
            {
                let mut manifest = source.clone();
                manifest.id = CardId::new();
                manifest.number = crate::domain::ids::CardNumber::new(index as u64 + 1).unwrap();
                manifest.title = title.map(str::to_owned);
                manifest.tabs = if index % 3 == 0 {
                    tabs.iter().map(|t| t.id).collect()
                } else {
                    vec![tabs[index % 2].id]
                };
                cards.push(SavedCard { manifest, description: Document::from_plain("Небольшой фрагмент сна.\n\nЗдесь остаются детали, которые хочется запомнить."), note: "Замечание к воспоминанию".into() });
            }
        }
        #[cfg(target_os = "macos")]
        let system_reduce = crate::platform::macos::reduced_motion(
            objc2::MainThreadMarker::new().expect("main thread"),
        );
        #[cfg(not(target_os = "macos"))]
        let system_reduce = false;
        Self {
            nav: Navigation::default(),
            loader: Loader::default(),
            card_session: None,
            demo,
            cards,
            tabs,
            size: Size::new(1280., 850.),
            focus: None,
            return_focus: None,
            dialog_focus: None,
            hover: None,
            motion: HashMap::new(),
            density: Transition::default(),
            last: None,
            reduce: false,
            system_reduce,
            editing: false,
            title: String::new(),
            note: String::new(),
            original_reduce: false,
            tab: 0,
            error: String::new(),
        }
    }
}
impl Shell {
    pub fn boot_demo() -> (Self, Task<Message>) {
        let task = Self::window_setup();
        (Self::with_demo(true), task)
    }
    fn window_setup() -> Task<Message> {
        iced::window::latest().then(|id| match id {
            Some(id) => iced::window::run(id, |window| {
                #[cfg(target_os = "macos")]
                if let Ok(handle) = window.window_handle()
                    && let raw_window_handle::RawWindowHandle::AppKit(handle) = handle.as_raw()
                {
                    // SAFETY: this callback borrows the live NSView on the window event thread.
                    let view =
                        unsafe { &*handle.ns_view.as_ptr().cast::<objc2::runtime::AnyObject>() };
                    crate::platform::macos::install_window_menu(
                        objc2::MainThreadMarker::new().expect("event thread"),
                        view,
                    );
                }
                Message::Noop
            }),
            None => Task::none(),
        })
    }
    pub fn boot() -> (Self, Task<Message>) {
        let task = Self::window_setup();
        let mut shell = Self::default();
        let load = if shell.demo {
            Task::none()
        } else {
            shell.load_library()
        };
        (shell, Task::batch([task, load]))
    }
    fn load_library(&mut self) -> Task<Message> {
        let token = self.loader.switch_library();
        super::worker::run(
            || {
                crate::storage::settings::SettingsStore::application_support_path()
                    .map_err(|e| e.to_string())
                    .and_then(|path| Session::from_settings(&path))
            },
            move |result| Message::Loaded(token, result),
        )
    }

    fn animating(&self) -> bool {
        self.density.active() || self.motion.values().any(|(a, b)| a.active() || b.active())
    }
    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::event::listen_with(|event, status, _| {
                if let iced::Event::Keyboard(event) = event {
                    let global = match &event {
                        iced::keyboard::Event::KeyPressed { key, modifiers, .. } => {
                            matches!(
                                key,
                                iced::keyboard::Key::Named(
                                    iced::keyboard::key::Named::Escape
                                        | iced::keyboard::key::Named::Tab
                                )
                            ) || (modifiers.command()
                                && matches!(key, iced::keyboard::Key::Character(value) if value.as_str().eq_ignore_ascii_case("q") || value.as_str().eq_ignore_ascii_case("s")))
                        }
                        _ => false,
                    };
                    if global || status == iced::event::Status::Ignored {
                        return Some(Message::Key(event));
                    }
                }
                None
            }),
            iced::window::resize_events().map(|(_, s)| Message::Resize(s)),
            iced::window::close_requests().map(|_| Message::Navigate(Intent::Quit)),
            if self.animating() {
                iced::window::frames().map(Message::Tick)
            } else {
                Subscription::none()
            },
        ])
    }
    fn targets(&self) -> Vec<Focus> {
        if self.nav.dialog == Some(Dialog::ConfirmLeave) {
            return vec![Focus::ConfirmSave, Focus::Discard, Focus::Cancel];
        }
        if self.nav.dialog.is_some() {
            return vec![Focus::Close];
        }
        if let Some(overlay) = self.nav.overlay {
            return match overlay {
                Overlay::Settings => vec![Focus::Close, Focus::Reduce, Focus::Save],
                _ if self.editing => vec![Focus::Close, Focus::Title, Focus::Note, Focus::Save],
                _ => vec![Focus::Close, Focus::Edit],
            };
        }
        let mut targets = vec![Focus::Home, Focus::List, Focus::Settings];
        if self.demo {
            targets.push(Focus::New);
        }
        if self.nav.page == Page::List {
            targets.push(Focus::Search);
            targets.extend((0..=self.tabs.len()).map(Focus::Tab));
        }
        targets.extend(
            self.visible_cards()
                .iter()
                .map(|c| Focus::Card(c.manifest.id)),
        );
        targets
    }
    fn focus_task(&self) -> Task<Message> {
        iced::widget::operation::focus(match self.focus {
            Some(Focus::Search) => "search",
            Some(Focus::Title) => "title",
            Some(Focus::Note) => "note",
            _ => "no-text-focus",
        })
    }
    fn activate(&mut self) -> Task<Message> {
        let message = match self.focus.clone() {
            Some(Focus::Home) => Message::Navigate(Intent::Page(Page::Home)),
            Some(Focus::List) => Message::Navigate(Intent::Page(Page::List)),
            Some(Focus::Settings) => Message::Navigate(Intent::Open(Overlay::Settings)),
            Some(Focus::New) => Message::Navigate(Intent::Open(Overlay::NewCard)),
            Some(Focus::Card(id)) => Message::Navigate(Intent::Open(Overlay::Card(id))),
            Some(Focus::Tab(tab)) => Message::Tab(tab),
            Some(Focus::Close) if self.nav.dialog.is_some() => Message::Dismiss,
            Some(Focus::Close) => Message::Navigate(Intent::Close),
            Some(Focus::Edit) => Message::Edit,
            Some(Focus::Save) => Message::Save,
            Some(Focus::Reduce) => Message::Reduce,
            Some(Focus::ConfirmSave) => Message::Choice(LeaveChoice::Save),
            Some(Focus::Discard) => Message::Choice(LeaveChoice::Discard),
            Some(Focus::Cancel) => Message::Choice(LeaveChoice::Cancel),
            _ => Message::Noop,
        };
        self.update(message)
    }
    fn effect(&mut self, effect: Effect) -> Task<Message> {
        match effect {
            Effect::Quit => iced::exit(),
            Effect::Save if !self.demo && self.card_session.is_some() => self.save_card(),
            Effect::Save => {
                let success = self.save_demo();
                let next = self.nav.saved(success);
                self.effect(next)
            }
            _ => Task::none(),
        }
    }
    fn update_dirty(&mut self) {
        self.nav.dirty = if let Some(Overlay::Card(id)) = self.nav.overlay {
            let base = self.cards.iter().find(|c| c.manifest.id == id);
            base.is_none_or(|card| {
                card.manifest.title != crate::domain::model::normalized_title(Some(&self.title))
                    || card.note != self.note
            })
        } else {
            !self.title.trim().is_empty() || !self.note.trim().is_empty()
        };
    }
    fn save_card(&mut self) -> Task<Message> {
        let (Some(editor), LoadState::Ready(session)) = (&self.card_session, &self.loader.state)
        else {
            self.error = "Библиотека недоступна".into();
            self.nav.saved(false);
            return Task::none();
        };
        let editor = editor.clone();
        let library = session.library.clone();
        let title = self.title.clone();
        let note = self.note.clone();
        self.nav.saving = true;
        super::worker::run(
            move || {
                let mut editor = editor
                    .lock()
                    .map_err(|_| "Сессия карточки недоступна".to_string())?;
                let draft = editor.draft_mut()?;
                draft.title = crate::domain::model::normalized_title(Some(&title));
                draft.note = note;
                let mut library = library
                    .lock()
                    .map_err(|_| "Сессия библиотеки недоступна".to_string())?;
                let notice = editor.save(&mut library, &HashMap::new())?;
                Ok((
                    editor
                        .saved()
                        .expect("successful save produces a snapshot")
                        .clone(),
                    notice,
                ))
            },
            Message::Persisted,
        )
    }
    fn save_demo(&mut self) -> bool {
        if self.nav.overlay == Some(Overlay::Settings) {
            self.original_reduce = self.reduce;
        } else if self.nav.overlay == Some(Overlay::NewCard)
            && self.title.trim().is_empty()
            && self.note.trim().is_empty()
        {
            self.error = "Добавьте название или замечание".into();
            return false;
        } else if let Some(Overlay::Card(id)) = self.nav.overlay {
            if let Some(card) = self.cards.iter_mut().find(|c| c.manifest.id == id) {
                card.manifest.title = crate::domain::model::normalized_title(Some(&self.title));
                card.note.clone_from(&self.note);
            }
        } else if self.nav.overlay == Some(Overlay::NewCard) && self.demo {
            let mut manifest: CardManifest =
                serde_json::from_str(include_str!("../../tests/fixtures/no_title/card.json"))
                    .expect("fixture");
            manifest.id = CardId::new();
            manifest.number = crate::domain::ids::CardNumber::new(
                self.cards
                    .iter()
                    .map(|c| c.manifest.number.get())
                    .max()
                    .unwrap_or(0)
                    + 1,
            )
            .unwrap();
            manifest.title = crate::domain::model::normalized_title(Some(&self.title));
            manifest.created_at = chrono::Utc::now();
            manifest.updated_at = manifest.created_at;
            manifest.dream_at = chrono::Local::now().fixed_offset();
            manifest.tabs = self.nav.list.tab.into_iter().collect();
            let id = manifest.id;
            self.cards.push(SavedCard {
                manifest,
                description: Document::default(),
                note: self.note.clone(),
            });
            self.nav.overlay = Some(Overlay::Card(id));
        }
        self.nav.dirty = false;
        self.editing = false;
        true
    }
    pub fn update(&mut self, message: Message) -> Task<Message> {
        let old_overlay = self.nav.overlay;
        let old_page = self.nav.page;
        let old_dialog = self.nav.dialog;
        let was_animating = self.animating();
        let mut task = Task::none();
        match message {
            Message::Loaded(token, result) => {
                if self.loader.complete(token, result) {
                    if let LoadState::Ready(session) = &self.loader.state {
                        self.cards = session.cards.clone();
                        self.tabs = session.tabs.clone();
                        self.reduce = session.reduce_motion;
                    } else {
                        self.cards.clear();
                    }
                }
            }

            Message::Navigate(intent) => {
                if matches!(intent, Intent::Open(_)) && self.nav.overlay.is_none() {
                    self.return_focus = Some(match intent {
                        Intent::Open(Overlay::Card(id)) => Focus::Card(id),
                        Intent::Open(Overlay::Settings) => Focus::Settings,
                        Intent::Open(Overlay::NewCard) => Focus::New,
                        _ => self.focus.clone().unwrap_or(Focus::Home),
                    });
                }
                let effect = self.nav.request(intent);
                task = self.effect(effect);
            }
            Message::Choice(choice) => {
                if matches!(choice, LeaveChoice::Discard)
                    && self.nav.overlay == Some(Overlay::Settings)
                {
                    self.reduce = self.original_reduce;
                }
                let effect = self.nav.resolve(choice);
                task = self.effect(effect);
            }
            Message::Key(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                use iced::keyboard::{Key, key::Named};
                match key {
                    Key::Named(Named::Tab) => {
                        let targets = self.targets();
                        let index = self
                            .focus
                            .as_ref()
                            .and_then(|f| targets.iter().position(|v| v == f));
                        let next = if modifiers.shift() {
                            index
                                .map(|i| (i + targets.len() - 1) % targets.len())
                                .unwrap_or(targets.len() - 1)
                        } else {
                            index.map(|i| (i + 1) % targets.len()).unwrap_or(0)
                        };
                        self.focus = Some(targets[next].clone());
                        task = self.focus_task();
                    }
                    Key::Named(Named::Enter) | Key::Named(Named::Space)
                        if !matches!(
                            self.focus,
                            Some(Focus::Search | Focus::Title | Focus::Note)
                        ) =>
                    {
                        return self.activate();
                    }
                    Key::Named(Named::Escape) => {
                        let effect = self.nav.escape();
                        task = self.effect(effect);
                    }
                    Key::Character(value)
                        if modifiers.command() && value.as_str().eq_ignore_ascii_case("q") =>
                    {
                        let effect = self.nav.request(Intent::Quit);
                        task = self.effect(effect);
                    }
                    Key::Character(value)
                        if modifiers.command() && value.as_str().eq_ignore_ascii_case("s") =>
                    {
                        return self.update(Message::Save);
                    }
                    _ => {}
                }
            }
            Message::Dismiss => {
                let effect = self.nav.escape();
                task = self.effect(effect);
            }
            Message::Key(_) | Message::Noop => {}
            Message::Resize(size) => self.size = size,
            Message::Hover(id) => self.hover = Some(id),
            Message::Leave(id) => {
                if self.hover == Some(id) {
                    self.hover = None;
                }
            }
            Message::Search(value) => {
                self.focus = Some(Focus::Search);
                self.nav.list.search = value;
                self.nav.list.reset_scroll();
                task = Self::scroll_list(0.);
            }
            Message::Tab(tab) => {
                self.nav.list.tab = tab
                    .checked_sub(1)
                    .and_then(|i| self.tabs.get(i))
                    .map(|t| t.id);
                self.tab = tab;
                self.nav.list.reset_scroll();
                task = Self::scroll_list(0.);
            }
            Message::Positions(restore, positions) => {
                if self.nav.page == Page::List {
                    if restore {
                        task = Self::scroll_list(self.nav.list.restore_positions(&positions.cards));
                    } else {
                        self.nav
                            .list
                            .remember_positions(&positions.cards, self.nav.list.scroll_y);
                    }
                }
            }
            Message::Scroll(y) => {
                if self.nav.page == Page::List && self.nav.overlay.is_none() {
                    self.nav.list.scroll_y = y;
                    task = self.measure_positions(false);
                }
            }
            Message::Title(value) => {
                self.focus = Some(Focus::Title);
                self.title = value;
                self.update_dirty();
            }
            Message::Note(value) => {
                self.focus = Some(Focus::Note);
                self.note = value;
                self.update_dirty();
            }
            Message::Edit => {
                if self.demo {
                    self.editing = true;
                    self.focus = Some(Focus::Title);
                    task = self.focus_task();
                } else if let (Some(Overlay::Card(id)), LoadState::Ready(session)) =
                    (self.nav.overlay, &self.loader.state)
                {
                    if self.nav.saving {
                        return Task::none();
                    }
                    self.nav.saving = true;
                    let library = session.library.clone();
                    task = super::worker::run(
                        move || {
                            let library = library
                                .lock()
                                .map_err(|_| "Сессия библиотеки недоступна".to_string())?;
                            let mut editor = CardSession::open(&library, id)?;
                            editor.begin_edit();
                            Ok(Arc::new(Mutex::new(editor)))
                        },
                        move |result| Message::Editable(id, result),
                    );
                }
            }
            Message::Editable(id, result) => {
                self.nav.saving = false;
                if self.nav.overlay == Some(Overlay::Card(id)) {
                    match result {
                        Ok(session) => {
                            if let Ok(editor) = session.lock()
                                && let Some(draft) = editor.draft()
                            {
                                self.title = draft.title.clone().unwrap_or_default();
                                self.note = draft.note.clone();
                                if let Some(base) = editor.saved()
                                    && let Some(card) =
                                        self.cards.iter_mut().find(|c| c.manifest.id == id)
                                {
                                    *card = base.clone();
                                }
                            }
                            self.card_session = Some(session);
                            self.editing = true;
                            self.focus = Some(Focus::Title);
                            task = self.focus_task();
                        }
                        Err(error) => {
                            self.error = error;
                            self.nav.dialog = Some(Dialog::Error);
                        }
                    }
                }
            }
            Message::Persisted(result) => match result {
                Ok((card, notice)) => {
                    if let Some(existing) = self
                        .cards
                        .iter_mut()
                        .find(|c| c.manifest.id == card.manifest.id)
                    {
                        *existing = card;
                    }
                    self.editing = false;
                    self.card_session = None;
                    self.focus = Some(Focus::Edit);
                    let effect = self.nav.saved(true);
                    task = self.effect(effect);
                    if let Some(error) = notice.index_error {
                        self.error =
                            format!("Карточка сохранена. Индекс требует восстановления: {error}");
                        self.nav.dialog = Some(Dialog::Error);
                    }
                }
                Err(error) => {
                    self.error = error;
                    self.nav.saved(false);
                }
            },
            Message::Save => {
                if self.nav.saving {
                    return Task::none();
                }
                if !self.demo && self.card_session.is_some() {
                    task = self.save_card();
                } else if self.nav.overlay.is_some()
                    && (self.editing || self.nav.overlay == Some(Overlay::Settings))
                    && !self.save_demo()
                {
                    self.nav.dialog = Some(Dialog::Error);
                }
            }
            Message::Reduce => {
                self.reduce = !self.reduce;
                self.nav.dirty = self.reduce != self.original_reduce;
            }
            Message::Tick(now) => {
                let dt = self
                    .last
                    .map(|last| now.duration_since(last).as_secs_f32())
                    .unwrap_or(0.);
                self.last = Some(now);
                self.density.tick(dt);
                for (a, b) in self.motion.values_mut() {
                    a.tick(dt);
                    b.tick(dt);
                }
            }
        }
        if old_page != self.nav.page && self.nav.page == Page::List {
            task = Task::batch([task, self.measure_positions(true)]);
        }
        if old_overlay != self.nav.overlay {
            self.card_session = None;
            self.hover = None;
            self.editing = false;
            match self.nav.overlay {
                Some(Overlay::Settings) => {
                    self.original_reduce = self.reduce;
                    self.focus = Some(Focus::Reduce);
                }
                Some(Overlay::Card(id)) => {
                    if let Some(card) = self.cards.iter().find(|c| c.manifest.id == id) {
                        self.title = card.manifest.title.clone().unwrap_or_default();
                        self.note = card.note.clone();
                    }
                    self.focus = Some(Focus::Edit);
                }
                Some(Overlay::NewCard) => {
                    self.title.clear();
                    self.note.clear();
                    self.editing = true;
                    self.focus = Some(Focus::Title);
                }
                None => {
                    self.focus = self.return_focus.take();
                    task = Task::batch([task, self.measure_positions(true)]);
                }
            }
            task = Task::batch([task, self.focus_task()]);
        }
        if old_dialog != self.nav.dialog {
            if old_dialog.is_none() {
                self.dialog_focus = self.focus.clone();
            }
            self.focus = match self.nav.dialog {
                Some(Dialog::ConfirmLeave) => Some(Focus::Cancel),
                Some(_) => Some(Focus::Close),
                None if old_overlay == self.nav.overlay => self.dialog_focus.take(),
                None => {
                    self.dialog_focus = None;
                    self.focus.clone()
                }
            };
            task = Task::batch([task, self.focus_task()]);
        }
        if self.nav.page == Page::List
            && self.nav.overlay.is_none()
            && let Some(Focus::Card(id)) = self.focus
        {
            self.nav.list.focus = Some(id);
        }
        let reduce = self.reduce || self.system_reduce;
        self.density.target(
            if Density::for_window(self.size.width, self.size.height) == Density::Compact {
                1.
            } else {
                0.
            },
            tokens::CARD_SECONDS,
            reduce,
        );
        for card in &self.cards {
            let target = if self.nav.overlay.is_none()
                && (self.hover == Some(card.manifest.id)
                    || self.focus == Some(Focus::Card(card.manifest.id)))
            {
                1.
            } else {
                0.
            };
            let (a, b) = self.motion.entry(card.manifest.id).or_default();
            a.target(target, tokens::CARD_SECONDS, reduce);
            b.target(target, tokens::COVER_SECONDS, reduce);
        }
        if !was_animating {
            self.last = None;
        }
        task
    }
    fn measure_positions(&self, restore: bool) -> Task<Message> {
        if self.nav.page != Page::List {
            return Task::none();
        }
        let positions = crate::ui::positions::Positions::new(
            self.visible_cards().iter().map(|c| c.manifest.id),
        );
        iced::advanced::widget::operate(positions).map(move |p| Message::Positions(restore, p))
    }
    fn scroll_list(y: f32) -> Task<Message> {
        iced::widget::operation::scroll_to(
            "list",
            iced::widget::operation::AbsoluteOffset {
                x: None,
                y: Some(y),
            },
        )
    }
    fn visible_cards(&self) -> Vec<&SavedCard> {
        let query = crate::domain::model::name_key(&self.nav.list.search);
        let mut cards: Vec<_> = self
            .cards
            .iter()
            .filter(|c| {
                self.nav.page == Page::Home
                    || (self
                        .nav
                        .list
                        .tab
                        .is_none_or(|id| c.manifest.tabs.contains(&id))
                        && self.nav.list.filter.matches(&c.manifest)
                        && (query.is_empty()
                            || c.manifest
                                .number
                                .get()
                                .to_string()
                                .contains(query.trim_start_matches('№'))
                            || crate::domain::model::name_key(
                                c.manifest.title.as_deref().unwrap_or(""),
                            )
                            .contains(&query)
                            || crate::domain::model::name_key(&c.description.plain())
                                .contains(&query)))
            })
            .collect();
        let sort = if self.nav.page == Page::Home {
            crate::domain::query::SortBy::Created
        } else {
            self.nav.list.sort
        };
        let direction = if self.nav.page == Page::Home {
            crate::domain::query::Direction::Descending
        } else {
            self.nav.list.direction
        };
        cards.sort_by(|a, b| {
            crate::domain::query::compare(&a.manifest, &b.manifest, sort, direction)
        });
        if self.nav.page == Page::Home {
            cards.truncate(6);
        }
        cards
    }
    fn action<'a>(
        &self,
        label: &'a str,
        focus: Focus,
        message: Message,
        active: bool,
    ) -> Element<'a, Message> {
        let focused = self.focus.as_ref() == Some(&focus);
        button(text(label).size(14))
            .padding([8, 12])
            .on_press(message)
            .style(move |_, status| tokens::control(status, active, focused))
            .into()
    }
    pub fn view(&self) -> Element<'_, Message> {
        let padding = if self.size.width < 1100. {
            tokens::COMPACT_PADDING
        } else {
            tokens::PAGE_PADDING
        };
        let header = container(
            row![
                text("DreamList").size(20),
                self.action(
                    "Главная",
                    Focus::Home,
                    Message::Navigate(Intent::Page(Page::Home)),
                    self.nav.page == Page::Home
                ),
                self.action(
                    "Список",
                    Focus::List,
                    Message::Navigate(Intent::Page(Page::List)),
                    self.nav.page == Page::List
                ),
                iced::widget::Space::new().width(Fill),
                self.action(
                    "Настройки",
                    Focus::Settings,
                    Message::Navigate(Intent::Open(Overlay::Settings)),
                    false
                )
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        )
        .height(tokens::HEADER_HEIGHT)
        .padding([12., padding])
        .style(tokens::panel);
        let title = if self.nav.page == Page::Home {
            "Библиотека снов"
        } else {
            "Список"
        };
        let mut content = column![
            row![
                text(title).size(tokens::TITLE_SIZE),
                iced::widget::Space::new().width(Fill)
            ]
            .align_y(iced::Alignment::Center)
        ]
        .spacing(tokens::SECTION_GAP);
        if self.demo {
            content = content.push(row![
                text("Демонстрационная библиотека · изменения не записываются на диск")
                    .size(13)
                    .color(tokens::MUTED),
                iced::widget::Space::new().width(Fill),
                self.action(
                    "Создать карточку",
                    Focus::New,
                    Message::Navigate(Intent::Open(Overlay::NewCard)),
                    false
                )
            ]);
        }
        if self.nav.page == Page::Home {
            content = content.push(
                container(
                    column![
                        text(format!("{} карточек", self.cards.len())).size(30),
                        text(if self.cards.is_empty() {
                            "Сохранённые сны появятся здесь"
                        } else {
                            "Последние воспоминания"
                        })
                        .color(tokens::MUTED)
                    ]
                    .spacing(12),
                )
                .width(Fill)
                .padding(24)
                .style(tokens::panel),
            );
        } else {
            let mut tabs = row![self.action(
                "Все карточки",
                Focus::Tab(0),
                Message::Tab(0),
                self.tab == 0
            )]
            .spacing(8);
            for (index, tab) in self.tabs.iter().enumerate() {
                tabs = tabs.push(self.action(
                    &tab.name,
                    Focus::Tab(index + 1),
                    Message::Tab(index + 1),
                    self.nav.list.tab == Some(tab.id),
                ));
            }
            content = content.push(tabs.wrap());
            content = content.push(
                text_input("Поиск по снам", &self.nav.list.search)
                    .id("search")
                    .on_input_maybe(
                        self.nav
                            .overlay
                            .is_none()
                            .then_some(Message::Search as fn(String) -> Message),
                    )
                    .padding(14)
                    .size(16),
            );
        }
        if let LoadState::Ready(session) = &self.loader.state {
            for diagnostic in &session.diagnostics {
                content = content.push(text(diagnostic).color(tokens::MUTED));
            }
        }
        let cards = self.visible_cards();
        if cards.is_empty() {
            let (heading, detail) = match &self.loader.state {
                LoadState::Loading if !self.demo => {
                    ("Загрузка библиотеки…", "Проверяем файлы и индекс")
                }
                LoadState::Failed(error) if !self.demo => {
                    ("Не удалось открыть библиотеку", error.as_str())
                }
                LoadState::Unconfigured if !self.demo => (
                    "Библиотека не подключена",
                    "Подключите папку с вашей библиотекой в настройках",
                ),
                _ => ("Ничего не найдено", "Попробуйте изменить поиск или вкладку"),
            };
            content = content.push(
                container(
                    column![text(heading).size(20), text(detail).color(tokens::MUTED)].spacing(12),
                )
                .width(Fill)
                .padding(32)
                .style(tokens::panel),
            );
        } else {
            let available = self.size.width - 2. * padding;
            let columns = ((available + tokens::GAP) / (200. + tokens::GAP))
                .floor()
                .max(1.);
            let width = ((available - (columns - 1.) * tokens::GAP) / columns).clamp(180., 220.);
            let height = width * (2.5 - 0.9 * self.density.value());
            let mut grid = row![].spacing(tokens::GAP);
            for card in cards {
                grid = grid.push(self.tile(card, width, height));
            }
            content = content.push(grid.wrap());
        }
        let page = column![
            header,
            scrollable(container(content).padding(padding).width(Fill))
                .id(if self.nav.page == Page::List {
                    "list"
                } else {
                    "home"
                })
                .on_scroll(|v| Message::Scroll(v.absolute_offset().y))
                .height(Fill)
        ];
        let mut layers = stack![page];
        if let Some(overlay) = self.nav.overlay {
            layers = layers.push(self.overlay(overlay));
        }
        if self.nav.dialog == Some(Dialog::ConfirmLeave) {
            let dialog = container(
                column![
                    text("Сохранить изменения?").size(24),
                    text("Изменения ещё не сохранены.").color(tokens::MUTED),
                    row![
                        self.action(
                            "Сохранить",
                            Focus::ConfirmSave,
                            Message::Choice(LeaveChoice::Save),
                            true
                        ),
                        self.action(
                            "Не сохранять",
                            Focus::Discard,
                            Message::Choice(LeaveChoice::Discard),
                            false
                        ),
                        self.action(
                            "Отмена",
                            Focus::Cancel,
                            Message::Choice(LeaveChoice::Cancel),
                            false
                        )
                    ]
                    .spacing(12)
                ]
                .spacing(24),
            )
            .padding(28)
            .width(580)
            .style(tokens::panel);
            layers = layers.push(self.backdrop(dialog.into()));
        }
        if self.nav.dialog == Some(Dialog::Error) {
            layers = layers.push(
                self.backdrop(
                    container(
                        column![
                            text("Сообщение").size(24),
                            text(&self.error),
                            self.action("Закрыть", Focus::Close, Message::Dismiss, false)
                        ]
                        .spacing(20),
                    )
                    .padding(28)
                    .width(560)
                    .style(tokens::panel)
                    .into(),
                ),
            );
        }
        layers.into()
    }
    fn backdrop<'a>(&self, panel: Element<'a, Message>) -> Element<'a, Message> {
        let shade = mouse_area(
            container(iced::widget::Space::new())
                .width(Fill)
                .height(Fill)
                .style(|_| container::Style {
                    background: Some(iced::Color::from_rgba(0., 0., 0., 0.75).into()),
                    ..Default::default()
                }),
        )
        .on_press(Message::Noop);
        stack![
            opaque(shade),
            container(opaque(panel)).center_x(Fill).center_y(Fill)
        ]
        .into()
    }
    fn overlay(&self, overlay: Overlay) -> Element<'_, Message> {
        let mut body = column![].spacing(20);
        let title = match overlay {
            Overlay::Settings => "Настройки",
            Overlay::NewCard => "Новая карточка",
            Overlay::Card(_) => "Карточка",
        };
        body = body.push(row![
            text(title).size(24),
            iced::widget::Space::new().width(Fill),
            self.action(
                "Закрыть",
                Focus::Close,
                Message::Navigate(Intent::Close),
                false
            )
        ]);
        if self.nav.saving {
            body = body.push(text("Выполняется операция…").size(13).color(tokens::MUTED));
        }
        match overlay {
            Overlay::Settings => {
                body = body.push(
                    text(if self.demo {
                        "Демонстрационная библиотека"
                    } else {
                        "Папка библиотеки не выбрана"
                    })
                    .color(tokens::MUTED),
                );
                body = body.push(self.action(
                    if self.reduce {
                        "Уменьшение анимации: включено"
                    } else {
                        "Уменьшение анимации: выключено"
                    },
                    Focus::Reduce,
                    Message::Reduce,
                    self.reduce,
                ));
                body = body.push(self.action("Применить", Focus::Save, Message::Save, true));
            }
            _ if self.editing => {
                body = body.push(text("Название").size(13)).push(
                    text_input("Необязательное название", &self.title)
                        .id("title")
                        .on_input_maybe(
                            (!self.nav.saving).then_some(Message::Title as fn(String) -> Message),
                        )
                        .padding(12),
                );
                body = body.push(text("Замечание").size(13)).push(
                    text_input("Отдельное замечание", &self.note)
                        .id("note")
                        .on_input_maybe(
                            (!self.nav.saving).then_some(Message::Note as fn(String) -> Message),
                        )
                        .padding(12),
                );
                body = body.push(self.action("Сохранить", Focus::Save, Message::Save, true));
            }
            Overlay::Card(id) => {
                if let Some(card) = self.cards.iter().find(|c| c.manifest.id == id) {
                    body = body.push(
                        text(format!(
                            "№{} · {}",
                            card.manifest.number.get(),
                            card.manifest.dream_at.format("%d.%m.%Y %H:%M")
                        ))
                        .size(13)
                        .color(tokens::MUTED),
                    );
                    body = body.push(text(card.manifest.title.as_deref().unwrap_or("")).size(30));
                    let note = container(
                        column![
                            text("Замечание").size(20),
                            text(&card.note),
                            text("Связи").size(20),
                            text("Связей пока нет").color(tokens::MUTED)
                        ]
                        .spacing(16),
                    )
                    .padding(20)
                    .style(tokens::panel);
                    if self.size.width >= 1100. {
                        body = body.push(
                            row![
                                container(text(card.description.plain())).width(Fill),
                                note.width(280)
                            ]
                            .spacing(24),
                        );
                    } else {
                        body = body
                            .push(text(card.description.plain()))
                            .push(note.width(Fill));
                    }
                    body =
                        body.push(self.action("Редактировать", Focus::Edit, Message::Edit, false));
                }
            }
            _ => {}
        }
        let panel = container(scrollable(body).height((self.size.height - 180.).max(320.)))
            .padding(28)
            .width((self.size.width - 80.).min(1100.))
            .style(tokens::panel);
        self.backdrop(panel.into())
    }
    fn tile<'a>(&self, card: &'a SavedCard, width: f32, height: f32) -> Element<'a, Message> {
        let id = card.manifest.id;
        let (outer, inner) = self
            .motion
            .get(&id)
            .map(|(a, b)| (a.value(), b.value()))
            .unwrap_or_default();
        let focused = self.focus == Some(Focus::Card(id));
        let details = container(
            column![
                text(
                    self.tabs
                        .iter()
                        .filter(|t| card.manifest.tabs.contains(&t.id))
                        .map(|t| t.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" · ")
                )
                .size(13),
                text(
                    card.description
                        .plain()
                        .chars()
                        .take(48)
                        .collect::<String>()
                )
                .size(13),
                text(format!(
                    "Медиа: {} · Связи: {}",
                    card.manifest.media.len(),
                    card.manifest.outgoing.len()
                ))
                .size(13)
            ]
            .spacing(6),
        )
        .height(100. * inner)
        .clip(true);
        let tile = container(
            column![
                text(format!("№{}", card.manifest.number.get()))
                    .size(13)
                    .color(tokens::MUTED),
                iced::widget::Space::new().height(Fill),
                text(card.manifest.title.as_deref().unwrap_or("")).size(22),
                text(card.manifest.dream_at.format("%d.%m.%Y %H:%M").to_string())
                    .size(13)
                    .color(tokens::MUTED),
                details
            ]
            .spacing(12),
        )
        .id(format!("tile-{id}"))
        .padding(12)
        .width(width)
        .height(height)
        .style(move |_| container::Style {
            background: Some(
                iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
                    .add_stop(0., iced::Color::from_rgb8(25, 23, 31))
                    .add_stop(1., tokens::PANEL)
                    .into(),
            ),
            border: iced::Border {
                color: if focused {
                    tokens::PRIMARY
                } else {
                    iced::Color::from_rgba(1., 1., 1., 0.05 + outer * 0.15)
                },
                width: if focused { 2. } else { 1. },
                radius: tokens::RADIUS.into(),
            },
            ..Default::default()
        });
        mouse_area(float(tile).scale(if self.reduce || self.system_reduce {
            1.
        } else {
            1. + 0.025 * outer
        }))
        .on_enter(Message::Hover(id))
        .on_exit(Message::Leave(id))
        .on_press(Message::Navigate(Intent::Open(Overlay::Card(id))))
        .into()
    }
}
