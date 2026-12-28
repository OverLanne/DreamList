use super::super::super::worker;
use super::*;
use crate::storage::compact::{self as store, Inventory, LIMITS, PRESETS, Plan};
use iced::widget::image::Handle;
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
mod activity;
mod inspector;
mod limit;
mod view;
const OPENING: &str = "Проверяем состав библиотеки…";
const CHECK: &str = "Проверяем качество и размер файлов…";
const PREVIEW: &str = "Загружаем изображение…";
use crate::ui::effects::ReviewStyle;

const STYLES: [ReviewStyle; 3] = [
    ReviewStyle::Cascade,
    ReviewStyle::Scan,
    ReviewStyle::Assemble,
];

#[derive(Default)]
pub(super) struct ReviewStyles {
    remaining: Vec<ReviewStyle>,
    last: Option<ReviewStyle>,
}
impl ReviewStyles {
    fn next(&mut self) -> ReviewStyle {
        if self.remaining.is_empty() {
            self.remaining.extend(STYLES);
        }
        let mut i = Uuid::new_v4().as_bytes()[0] as usize % self.remaining.len();
        if Some(self.remaining[i]) == self.last {
            i = (i + 1) % self.remaining.len();
        }
        let style = self.remaining.swap_remove(i);
        self.last = Some(style);
        style
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Close,
    Step(usize),
    Group(usize),
    Prev,
    Next,
    Zoom,
    Example,
    Reset,
    Keep(usize),
    Edit(usize),
    Details,
    Inspect(usize),
    Folder,
    Create,
    Replace,
    ShowCopy,
}
#[derive(Debug, Clone)]
pub enum Event {
    Click(Click),
    Choice(usize, usize),
    Inspect(inspector::Update),
    Cut(u8),
    Name(String),
    CustomLimit(String),
    Folder(Option<PathBuf>),
    Loaded(Result<Arc<Inventory>, String>),
    Preview(Result<Arc<Sample>, String>),
    Reviewed(Arc<Plan>, [Option<Handle>; 2]),
    Prepared(Result<Arc<Plan>, String>),
    Replaced(Result<Box<Replacement>, String>),
    Created(Result<(PathBuf, u64), String>),
    FinderFailed(PathBuf, String),
    Location(Uuid, Result<(PathBuf, u64), String>),
}
fn msg(e: Event) -> Message {
    Message::Storage(Action::Wizard(e))
}
fn focus(c: Click) -> Focus {
    Focus::StorageControl(Control::Wizard(c))
}
#[derive(Debug)]
struct Picture {
    handle: Handle,
    size: (u32, u32),
    bytes: u64,
}
#[derive(Debug)]
pub struct Sample {
    before: Picture,
    after: Option<Picture>,
    rejected_bytes: Option<u64>,
}
fn picture(data: &[u8]) -> store_result::Result<Picture> {
    scaled_picture(data, 2048)
}
fn scaled_picture(data: &[u8], edge: u32) -> store_result::Result<Picture> {
    use ::image::{DynamicImage, ImageDecoder, ImageReader};
    let mut limits = ::image::Limits::default();
    limits.max_alloc = Some(128 * 1024 * 1024);
    let mut reader = ImageReader::new(std::io::Cursor::new(data)).with_guessed_format()?;
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    let size = (image.width(), image.height());
    if size.0.max(size.1) > edge {
        image = image.thumbnail(edge, edge)
    }
    Ok(Picture {
        handle: Handle::from_rgba(image.width(), image.height(), image.into_rgba8().into_raw()),
        size,
        bytes: data.len() as u64,
    })
}
use crate::storage::transaction as store_result;
#[derive(Default)]
pub(super) struct Wizard {
    inv: Option<Arc<Inventory>>,
    plan: Option<Arc<Plan>>,
    sample: Option<Arc<Sample>>,
    step: usize,
    group: usize,
    indices: [usize; 2],
    thumbs: [Option<Handle>; 2],
    profiles: [usize; 2],
    limit: usize,
    custom_limit: String,
    keep: HashSet<usize>,
    cut: u8,
    zoom: bool,
    details: Option<inspector::Inspector>,
    style: ReviewStyle,
    started: Option<Instant>,
    reveal: Option<Instant>,
    displayed: Option<(usize, usize, usize)>,
    notice: Option<&'static str>,
    folder: Option<PathBuf>,
    name: String,
    dest: Option<(PathBuf, u64)>,
    version: Uuid,
    checking_location: Option<Uuid>,
    error: Option<String>,
    busy: Option<&'static str>,
    cancel: Arc<AtomicBool>,
    done: Option<Completion>,
    refresh_on_close: bool,
}

#[derive(Debug, Clone)]
pub struct Replacement {
    session: Session,
    info: StorageInfo,
    size: u64,
    warning: Option<String>,
}

fn replace_session(
    shared: Arc<std::sync::Mutex<crate::storage::library::Library>>,
    reduce: bool,
    inv: &Inventory,
    plan: &Plan,
    keep: &HashSet<usize>,
    cancel: &AtomicBool,
) -> Result<Box<Replacement>, String> {
    let mut live = shared
        .lock()
        .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA.to_string())?;
    let ((session, info), size, warning) =
        store::replace(&mut live, inv, plan, keep, cancel, |candidate| {
            let mut session = Session::snapshot(candidate, shared.clone(), reduce)?;
            session
                .cinema
                .as_mut()
                .map_err(|e| e.clone())?
                .relocate_covers(candidate.root(), &inv.root)?;
            session.path = inv.root.clone();
            Ok((session, candidate.storage_info()?))
        })
        .map_err(|e| e.to_string())?;
    Ok(Box::new(Replacement {
        session,
        info,
        size,
        warning,
    }))
}

struct Completion {
    replaced: bool,
    path: PathBuf,
    original: u64,
    size: u64,
    started: Instant,
}

impl Shell {
    pub(in crate::app::shell) fn inspecting(&self) -> bool {
        self.storage
            .wizard
            .as_ref()
            .is_some_and(|w| w.details.is_some())
    }
}
impl Wizard {
    fn hint(&self) -> Option<&'static str> {
        if self.inv.is_none()
            || self.done.is_some()
            || self.busy.is_some()
            || self.error.is_some()
            || self.details.is_some()
        {
            return None;
        }
        match self.step {
            0 if self.limit_bytes().is_none() => {
                Some("Укажите лимит от 0,01 МБ. После запятой допускаются две цифры.")
            }
            0 if self.profiles == [0, 0] && self.limit == 0 => {
                Some("Исходное качество. Для сравнения выберите лимит или измените профиль.")
            }
            1 if self.profiles != [0, 0] => Some(
                "Сжатие с потерями. Проверьте мелкий текст и линии. При замене оригиналы сохранятся в архиве.",
            ),
            1 => Some("Копия без сжатия. Размер изображений и их качество сохранятся."),
            2 if self.replacing() => None,
            2 if self.dest.is_some() => {
                Some("Расположение выбрано. При создании будут проверены файлы и связи.")
            }
            2 if self.folder.is_none() => Some("Сначала выберите папку назначения."),
            _ => None,
        }
    }
    fn id(&self) -> Option<usize> {
        self.selected(self.group)
    }
    fn can_toggle_original(&self, id: usize) -> bool {
        self.sample.as_ref().is_some_and(|s| {
            s.after.is_some()
                || self.keep.contains(&id)
                || self
                    .inv
                    .as_ref()
                    .is_some_and(|inv| inv.originals.contains(&id))
        })
    }
    fn selected(&self, group: usize) -> Option<usize> {
        self.inv
            .as_ref()?
            .assets
            .iter()
            .enumerate()
            .filter(|(_, a)| a.group == group)
            .nth(self.indices[group])
            .map(|(i, _)| i)
    }
    fn sizes(&self, inv: &Inventory) -> [u64; 3] {
        if let Some(plan) = &self.plan {
            return plan.sizes(inv, &self.keep);
        }
        self.estimate(inv, self.profiles)
    }
    fn estimate(&self, inv: &Inventory, profiles: [usize; 2]) -> [u64; 3] {
        let mut sizes = inv.sizes;
        if profiles == [0, 0] {
            return sizes;
        }
        let rates = [[0, 48, 46, 38][profiles[0]], [0, 70, 50, 44][profiles[1]]];
        for (id, a) in inv.assets.iter().enumerate() {
            let percent = rates[a.group];
            if percent != 0 && !self.keep.contains(&id) {
                sizes[a.group] -= store::disk(a.bytes) * percent / 100;
            }
        }
        sizes
    }
    #[cfg(test)]
    fn over(&self) -> bool {
        let Some(limit) = self.limit_bytes() else {
            return false;
        };
        limit != 0
            && self.plan.is_some()
            && self
                .inv
                .as_ref()
                .is_some_and(|i| self.sizes(i).iter().sum::<u64>() > limit)
    }
    fn replacing(&self) -> bool {
        let Some(inv) = &self.inv else { return false };
        match &self.dest {
            Some((dest, _)) => dest == &inv.root,
            None => self
                .folder
                .as_ref()
                .is_some_and(|dir| store::requests_replacement(&inv.root, dir, &self.name)),
        }
    }
    fn create_button(&self) -> Click {
        if self.replacing() {
            Click::Replace
        } else {
            Click::Create
        }
    }
    fn can_create(&self) -> bool {
        self.step == 2
            && self.limit_bytes().is_some()
            && self.plan.is_some()
            && self.dest.is_some()
            && !self.refresh_on_close
            && self.done.is_none()
            && self.busy.is_none()
    }
    pub(super) fn targets(&self) -> Vec<Focus> {
        if let Some(panel) = &self.details {
            return panel.targets();
        }
        let mut t = vec![focus(Click::Close)];
        if self.done.is_some() {
            t.push(focus(Click::ShowCopy));
        } else if self.busy.is_none() && self.inv.is_some() {
            for i in 0..=2 {
                if self.allowed(i) {
                    t.push(focus(Click::Step(i)))
                }
            }
            match self.step {
                0 => {
                    t.extend(
                        [
                            Click::Group(0),
                            Click::Group(1),
                            Click::Prev,
                            Click::Next,
                            Click::Zoom,
                            Click::Example,
                            Click::Reset,
                        ]
                        .map(focus),
                    );
                    if let Some(id) = self.id()
                        && self.can_toggle_original(id)
                    {
                        t.push(focus(Click::Keep(id)))
                    }
                }
                1 => t.extend([Click::Edit(0), Click::Edit(1), Click::Details].map(focus)),
                _ => {
                    t.push(focus(Click::Folder));
                    if self.can_create() {
                        t.push(focus(self.create_button()))
                    }
                }
            }
        }
        t
    }
    fn allowed(&self, i: usize) -> bool {
        i == 0
            || i == 1 && self.limit_bytes().is_some()
            || i == 2 && self.limit_bytes().is_some() && self.step >= 1 && self.plan.is_some()
    }
    fn location(&mut self) -> Task<Message> {
        self.version = Uuid::new_v4();
        self.dest = None;
        let (Some(parent), Some(inv)) = (self.folder.clone(), self.inv.clone()) else {
            return Task::none();
        };
        // Keep only the latest edit while the disk is responding.
        if self.checking_location.is_some() {
            return Task::none();
        }
        self.checking_location = Some(self.version);
        let name = self.name.clone();
        let ver = self.version;
        worker::run(
            move || {
                let dest = store::wizard_destination(&inv.root, &parent, &name)
                    .map_err(|e| e.to_string())?;
                let free = store::available(&parent).map_err(|e| e.to_string())?;
                if free
                    < if dest == inv.root {
                        store::replacement_space(&inv)
                    } else {
                        store::required(&inv)
                    }
                {
                    return Err("Недостаточно свободного места. Выберите другой диск.".into());
                }
                Ok((dest, free))
            },
            move |r| msg(Event::Location(ver, r)),
        )
    }
}
impl Shell {
    pub(super) fn open_wizard(&mut self) -> Task<Message> {
        let LoadState::Ready(session) = &self.loader.state else {
            return Task::none();
        };
        if self.catalog_scanning || session.partial || self.startup_optimization_running() {
            self.storage.warning = Some("Дождитесь завершения проверки библиотеки".into());
            return Task::none();
        }
        let path = session.path.clone();
        let w = Wizard {
            started: Some(Instant::now()),
            name: "DreamList — копия".into(),
            cut: 50,
            busy: Some(OPENING),
            style: self.storage.styles.next(),
            ..Default::default()
        };
        let cancel = w.cancel.clone();
        self.storage.wizard = Some(w);
        self.focus = None;
        self.nav.saving = true;
        worker::run(
            move || {
                Inventory::scan(&path, &cancel)
                    .map(Inventory::for_wizard)
                    .map(Arc::new)
                    .map_err(|e| e.to_string())
            },
            |r| msg(Event::Loaded(r)),
        )
    }
    pub(super) fn request_wizard_close(&mut self) -> Task<Message> {
        if self.storage.wizard.is_none() {
            return Task::none();
        }
        if self.nav.saving {
            // Signal cancellation now. Keep the window until the worker confirms.
            return self.update_wizard(Event::Click(Click::Close));
        }
        if self.motion_enabled() {
            self.settings_notice = None;
            return self.update(Message::Animate(
                Box::new(Message::Storage(Action::FinishWizardClose)),
                true,
            ));
        }
        self.finish_wizard_close()
    }

    pub(super) fn finish_wizard_close(&mut self) -> Task<Message> {
        if let Some(w) = &mut self.storage.wizard
            && !self.nav.saving
            && w.cancel.load(Ordering::Relaxed)
        {
            w.busy = None;
        }
        self.update_wizard(Event::Click(Click::Close))
    }

    pub(super) fn update_wizard(&mut self, e: Event) -> Task<Message> {
        let previous = self.storage.wizard.as_ref().map(|w| w.step);
        let was_waiting = self
            .storage
            .wizard
            .as_ref()
            .is_some_and(|w| matches!(w.busy, Some(OPENING | CHECK)));
        let mut task = self.wizard_event(e);
        if let Some(w) = &mut self.storage.wizard
            && (was_waiting || previous != Some(w.step))
            && !matches!(w.busy, Some(OPENING | CHECK))
            && w.inv.is_some()
        {
            w.reveal = Some(Instant::now());
        }
        if let Some(w) = &self.storage.wizard
            && (previous != Some(w.step) || !was_waiting && w.busy == Some(CHECK))
        {
            task = Task::batch([
                task,
                iced::widget::operation::snap_to(
                    iced::widget::Id::new("compact-page"),
                    iced::widget::scrollable::RelativeOffset::START,
                ),
            ]);
        }
        if let Some(w) = self.storage.wizard.as_mut() {
            if w.details.is_some() || w.busy == Some(CHECK) || w.step == 2 && w.error.is_some() {
                self.settings_notice = None;
            }
            if w.busy.is_none() && w.details.is_none() {
                let hint = w.hint();
                if w.notice != hint {
                    w.notice = hint;
                    if let Some(hint) = hint {
                        self.settings_toast(hint.to_owned())
                    } else {
                        self.settings_notice = None
                    }
                }
            }
        } else {
            self.settings_notice = None
        }
        task
    }
    fn wizard_event(&mut self, e: Event) -> Task<Message> {
        let Some(w) = &mut self.storage.wizard else {
            return Task::none();
        };
        // A late preview or location reply must never release the saving guard
        // while the worker owns both libraries.
        if w.refresh_on_close && !matches!(e, Event::Replaced(_) | Event::Click(Click::Close)) {
            return Task::none();
        }
        // A completed result is immutable. A delayed preview or validation reply
        // must not reattach thumbnails or reenable the copy controls.
        if let Some(done) = &w.done
            && !matches!(e, Event::Click(Click::Close))
        {
            match e {
                Event::Click(Click::ShowCopy) => {
                    let path = done.path.clone();
                    w.error = None;
                    return Self::on_window(move |_| {
                        match crate::platform::macos::open_library_in_finder(
                            objc2::MainThreadMarker::new().expect("window thread"),
                            &path,
                        ) {
                            Ok(()) => Message::Noop,
                            Err(error) => msg(Event::FinderFailed(path, error)),
                        }
                    });
                }
                Event::FinderFailed(path, error) if path == done.path => w.error = Some(error),
                _ => {}
            }
            return Task::none();
        }
        if matches!(e, Event::FinderFailed(..) | Event::Click(Click::ShowCopy)) {
            return Task::none();
        }
        if let Event::Location(ver, result) = e {
            if w.checking_location != Some(ver) {
                return Task::none();
            }
            w.checking_location = None;
            if w.step != 2 || w.busy.is_some() {
                return Task::none();
            }
            if ver != w.version {
                return w.location();
            }
            match result {
                Ok(d) => {
                    w.dest = Some(d);
                    w.error = None
                }
                Err(err) => w.error = Some(err),
            }
            return Task::none();
        }
        if let Event::Inspect(event) = e {
            return w
                .details
                .as_mut()
                .map_or_else(Task::none, |panel| panel.update(event));
        }
        if let Some(panel) = &mut w.details {
            match e {
                Event::Click(Click::Close | Click::Details) => {
                    self.focus = Some(focus(Click::Details));
                    w.details = None;
                    return Task::none();
                }
                Event::Click(Click::Inspect(id)) => {
                    self.focus = Some(focus(Click::Inspect(id)));
                    return panel.select(id);
                }
                Event::Click(Click::Keep(id)) if panel.editable() == Some(id) => {}
                _ => return Task::none(),
            }
        }
        // A check never publishes files. Discard even a successful result if
        // cancellation raced with completion, without closing the wizard.
        if w.busy == Some(CHECK)
            && w.cancel.load(Ordering::Relaxed)
            && matches!(e, Event::Reviewed(..) | Event::Prepared(_))
        {
            self.nav.saving = false;
            w.cancel = Arc::default();
            w.busy = None;
            w.started = None;
            w.step = 0;
            w.notice = None;
            self.focus = None;
            return Task::none();
        }
        let e = match e {
            Event::Reviewed(plan, thumbs) => {
                w.thumbs = thumbs;
                Event::Prepared(Ok(plan))
            }
            Event::Folder(None) => return Task::none(),
            e => e,
        };
        if matches!(e, Event::Click(Click::Close)) {
            if w.busy.is_some() {
                w.cancel.store(true, Ordering::Relaxed);
                if w.busy != Some(CHECK) {
                    w.busy = Some("Завершаем операцию…");
                }
                return Task::none();
            }
            let refresh = w.refresh_on_close;
            let warning = w.error.take();
            self.storage.wizard = None;
            self.focus = Some(Focus::StorageControl(Control::Copy));
            return if refresh {
                let refresh = self.storage_operation(None);
                self.storage.warning = warning;
                refresh
            } else {
                Task::none()
            };
        }
        if let Event::Replaced(result) = e {
            if !w.refresh_on_close || w.busy.is_none() {
                return Task::none();
            }
            return match result {
                Ok(data) => {
                    let Replacement {
                        session,
                        info,
                        size,
                        warning,
                    } = *data;
                    w.refresh_on_close = false;
                    let path = session.path.clone();
                    self.storage.info = Some(info);
                    self.storage.warning = warning.clone();
                    // Connected already reloads the covers for the new session.
                    self.storage.reload_previews = false;
                    self.optimization = None;
                    let finish = self.wizard_event(Event::Created(Ok((path, size))));
                    if let Some(w) = &mut self.storage.wizard {
                        w.error = warning;
                    }
                    Task::batch([finish, self.update(Message::Connected(Ok(session)))])
                }
                Err(err) => {
                    // A registered ZIP changes the inventory even when the
                    // switch fails. Discard the stale plan and refresh archives.
                    if !w.cancel.swap(true, Ordering::Relaxed) {
                        w.error = Some(format!("Не удалось заменить библиотеку. {err}"));
                    }
                    self.nav.saving = false;
                    self.request_wizard_close()
                }
            };
        }
        let opening = matches!(&e, Event::Loaded(Ok(_)));
        let started = w.started;
        if matches!(
            e,
            Event::Loaded(_) | Event::Preview(_) | Event::Prepared(_) | Event::Created(_)
        ) {
            self.nav.saving = false;
            if w.cancel.load(Ordering::Relaxed) && !matches!(e, Event::Created(Ok(_))) {
                return self.request_wizard_close();
            }
            w.busy = None;
            w.started = None;
        } else if w.busy.is_some() {
            return Task::none();
        }
        if !matches!(e, Event::Cut(_) | Event::Click(Click::Zoom | Click::Folder)) {
            w.error = None
        }
        match e {
            Event::Loaded(Ok(inv)) => {
                w.keep.clone_from(&inv.originals);
                if !inv.assets.iter().any(|a| a.group == 0) {
                    w.group = 1
                }
                w.inv = Some(inv)
            }
            Event::Prepared(Ok(plan)) => {
                // Manual choices belong to the wizard, even when a new
                // profile offers no smaller replacement for this file.
                w.plan = Some(plan);
                w.step = 1;
                self.focus = None;
                return Task::none();
            }
            Event::Preview(Ok(sample)) => {
                w.displayed = w
                    .id()
                    .map(|id| (id, w.indices[w.group], w.profiles[w.group]));
                w.thumbs[w.group] = Some(sample.before.handle.clone());
                w.sample = Some(sample);
                return Task::none();
            }
            Event::Created(Ok((path, size))) => {
                let replaced = w.replacing();
                let Some(inv) = w.inv.take() else {
                    return Task::none();
                };
                w.done = Some(Completion {
                    replaced,
                    path,
                    original: inv.sizes.iter().sum(),
                    size,
                    started: Instant::now(),
                });
                w.sample = None;
                w.thumbs = [None, None];
                w.plan = None;
                self.focus = None;
                return Task::none();
            }
            Event::Loaded(Err(err))
            | Event::Preview(Err(err))
            | Event::Prepared(Err(err))
            | Event::Created(Err(err)) => {
                if w.step == 0
                    && w.sample.is_some()
                    && w.displayed
                        .is_some_and(|(id, _, p)| Some(id) != w.id() || p != w.profiles[w.group])
                {
                    w.sample = None;
                    w.displayed = None;
                }
                w.error = Some(err);
                return Task::none();
            }
            Event::Name(name) if w.step == 2 => {
                self.focus = None;
                w.name = name;
                return w.location();
            }
            Event::Folder(Some(folder)) if w.step == 2 => {
                w.folder = Some(folder);
                return w.location();
            }
            Event::Cut(c) => {
                w.cut = c;
                return Task::none();
            }
            Event::Click(Click::Example) if w.limit_bytes().is_none() => return Task::none(),
            Event::CustomLimit(value) if w.step == 0 && w.limit == limit::CUSTOM => {
                w.custom_limit = value;
                return Task::none();
            }
            Event::Choice(0, limit::CUSTOM) if w.step == 0 => {
                w.limit = limit::CUSTOM;
                self.focus = None;
                return iced::widget::operation::focus("compact-limit");
            }
            Event::Choice(field, index)
                if w.step == 0
                    && ((field == 0 && index < LIMITS.len())
                        || ((1..=2).contains(&field) && index < 4)) =>
            {
                if field == 0 {
                    w.limit = index;
                    w.profiles = PRESETS[index]
                } else {
                    w.group = field - 1;
                    w.profiles[w.group] = index
                }
                w.plan = None;
            }
            Event::Click(c) if w.inv.is_some() => {
                let inv = w.inv.as_ref().unwrap().clone();
                self.focus = None;
                match c {
                    Click::Step(step) if w.allowed(step) => {
                        if step == 1 && w.plan.is_none() {
                            self.nav.saving = true;
                            w.style = self.storage.styles.next();
                            w.busy = Some(CHECK);
                            w.started = Some(Instant::now());
                            let profiles = w.profiles;
                            let selected = [w.selected(0), w.selected(1)];
                            let cancel = w.cancel.clone();
                            return worker::run(
                                move || {
                                    let plan = Plan::prepare(&inv, profiles, &cancel)
                                        .map_err(|e| e.to_string())?;
                                    let thumbs = selected.map(|id| {
                                        store::check(&cancel).ok()?;
                                        let data = inv.read(id?).ok()?;
                                        Some(scaled_picture(&data, 128).ok()?.handle)
                                    });
                                    Ok((Arc::new(plan), thumbs))
                                },
                                |r| {
                                    msg(match r {
                                        Ok((plan, thumbs)) => Event::Reviewed(plan, thumbs),
                                        Err(e) => Event::Prepared(Err(e)),
                                    })
                                },
                            );
                        }
                        w.step = step;
                        if step == 2 {
                            return w.location();
                        }
                        return Task::none();
                    }
                    Click::Replace if w.can_create() && w.replacing() => {
                        let LoadState::Ready(session) = &self.loader.state else {
                            return Task::none();
                        };
                        let shared = session.library.clone();
                        let reduce = self.reduce;
                        let plan = w.plan.clone().unwrap();
                        let keep = w.keep.clone();
                        let cancel = w.cancel.clone();
                        self.nav.saving = true;
                        w.started = Some(Instant::now());
                        w.refresh_on_close = true;
                        w.busy = Some("Создаём архив и проверяем новую библиотеку…");
                        return worker::run(
                            move || replace_session(shared, reduce, &inv, &plan, &keep, &cancel),
                            |r| msg(Event::Replaced(r)),
                        );
                    }
                    Click::Create if w.can_create() && !w.replacing() => {
                        let dest = w.dest.clone().unwrap().0;
                        let plan = w.plan.clone().unwrap();
                        let keep = w.keep.clone();
                        // The displayed budget is advisory. The destination's
                        // free-space and integrity checks still run in publish.
                        let limit = 0;
                        self.nav.saving = true;
                        w.started = Some(Instant::now());
                        w.busy = Some("Создаём копию и проверяем файлы и связи…");
                        let cancel = w.cancel.clone();
                        return worker::run(
                            move || {
                                store::publish(&inv, &plan, &keep, &dest, limit, &cancel)
                                    .map(|size| (dest, size))
                                    .map_err(|e| e.to_string())
                            },
                            |r| msg(Event::Created(r)),
                        );
                    }
                    Click::Folder if w.step == 2 => {
                        return Self::on_window(|_| {
                            msg(Event::Folder(crate::platform::macos::pick_directory(
                                objc2::MainThreadMarker::new().expect("window thread"),
                                true,
                                "Выберите папку для копии или текущую библиотеку для замены",
                            )))
                        });
                    }
                    Click::Details if w.step == 1 => {
                        if let Some(plan) = w.plan.clone() {
                            let (panel, task) =
                                inspector::Inspector::open(inv, plan, &w.keep, w.id());
                            w.details = Some(panel);
                            return task;
                        }
                        return Task::none();
                    }
                    Click::Zoom => {
                        w.zoom = !w.zoom;
                        return Task::none();
                    }
                    Click::Group(i) | Click::Edit(i) if i < 2 => {
                        w.step = 0;
                        w.group = i;
                        if matches!(c, Click::Edit(_)) {
                            w.zoom = true
                        }
                    }
                    Click::Prev | Click::Next => {
                        let count = inv.assets.iter().filter(|a| a.group == w.group).count();
                        if count == 0 {
                            return Task::none();
                        }
                        let i = &mut w.indices[w.group];
                        *i = (*i + if c == Click::Prev { count - 1 } else { 1 }) % count;
                    }
                    Click::Example | Click::Reset => {
                        if c == Click::Reset {
                            w.limit = 0;
                            w.custom_limit.clear();
                            w.keep.clone_from(&inv.originals)
                        } else if w.limit == 0 {
                            w.limit = 3
                        }
                        let Some(profiles) = w.suggested_profiles(&inv) else {
                            return Task::none();
                        };
                        if profiles != w.profiles {
                            w.plan = None;
                        }
                        w.profiles = profiles;
                    }
                    Click::Keep(id) if id < inv.assets.len() => {
                        if w.step == 0 {
                            if w.id() != Some(id) || !w.can_toggle_original(id) {
                                return Task::none();
                            }
                            self.focus = Some(focus(Click::Keep(id)));
                        } else if w.details.is_none() {
                            return Task::none();
                        }
                        if !w.keep.remove(&id) {
                            w.keep.insert(id);
                        }
                        return Task::none();
                    }
                    _ => return Task::none(),
                }
            }
            _ => return Task::none(),
        }
        let inv = w.inv.as_ref().unwrap().clone();
        w.cut = 50;
        let Some(id) = w.id() else {
            w.sample = None;
            w.displayed = None;
            return Task::none();
        };
        let group = w.group;
        let profile = w.profiles[group];
        let cancel = w.cancel.clone();
        if w.displayed
            .is_some_and(|(old, _, p)| old == id && p == profile)
        {
            return Task::none();
        }
        self.nav.saving = true;
        // Keep the initial animation continuous through decoding the first photo.
        // Subsequent previews update only the image area.
        w.busy = Some(if opening { OPENING } else { PREVIEW });
        w.started = if opening {
            started
        } else {
            Some(Instant::now())
        };
        worker::run(
            move || {
                let bytes = inv.read(id).map_err(|e| e.to_string())?;
                store::check(&cancel).map_err(|e| e.to_string())?;
                let before = picture(&bytes).map_err(|e| e.to_string())?;
                store::check(&cancel).map_err(|e| e.to_string())?;
                let (after, rejected_bytes) =
                    match store::encode(&bytes, group, profile).map_err(|e| e.to_string())? {
                        store::Encoding::Smaller(x) => {
                            (Some(picture(&x.bytes).map_err(|e| e.to_string())?), None)
                        }
                        store::Encoding::NotSmaller(n) => (None, Some(n)),
                        store::Encoding::Skipped => (None, None),
                    };
                Ok(Arc::new(Sample {
                    before,
                    after,
                    rejected_bytes,
                }))
            },
            |r| msg(Event::Preview(r)),
        )
    }
}

#[cfg(test)]
mod tests;
