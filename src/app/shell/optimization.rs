use super::*;
use crate::storage::{
    cinema::Cinema,
    media_quality::{self, Mode, RecordedQuality, Scan},
    queued_optimization::{self, Item, Plan, Prepared},
};
use crate::ui::labels;
use iced::widget::svg;
use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    time::Duration,
};
use uuid::Uuid;

// Image inspection takes most of the time. Reserve the final tenth for queue planning.
const SCAN_PROGRESS_END: usize = 900;
const CHECK_PROGRESS_END: usize = 1000;

#[derive(Debug, Clone)]
pub enum Event {
    Scanned(Uuid, Result<Arc<Scan>, String>),
    QualityRecorded(Uuid, Result<RecordedQuality, String>),
    Planned(Uuid, Result<Arc<Plan>, String>),
    Prepared(Uuid, Result<Arc<Prepared>, String>),
    Applied(Uuid, Result<Box<Applied>, String>),
    Pulse,
    Cancel,
    ToggleCollapsed,
}

#[derive(Debug, Clone)]
pub struct Applied {
    cinema: Option<Cinema>,
    manifest: Option<crate::domain::model::CardManifest>,
    reload_previews: bool,
    quality: Option<media_quality::Edits>,
    warning: Option<String>,
}

enum Phase {
    Checking,
    AwaitingQuality(Arc<Scan>),
    RecordingQuality(HashSet<CardId>),
    Planning,
    Idle,
    Preparing(Item, Instant),
    Ready(Item, Instant, Arc<Prepared>),
    Applying(Item, Instant),
    Finished,
}

pub(super) struct Run {
    id: Uuid,
    path: PathBuf,
    phase: Phase,
    cancelled: Arc<AtomicBool>,
    check_progress: Arc<AtomicUsize>,
    cache: Option<Arc<Plan>>,
    queue: VecDeque<Item>,
    excluded: HashSet<Item>,
    total: usize,
    completed: usize,
    skipped: usize,
    seconds_per_item: Option<f64>,
    first_error: Option<String>,
    refresh_covers: bool,
    collapsed: bool,
}

impl Run {
    fn new(path: PathBuf) -> Self {
        Self {
            id: Uuid::new_v4(),
            path,
            phase: Phase::Checking,
            cancelled: Arc::new(AtomicBool::new(false)),
            check_progress: Arc::new(AtomicUsize::new(0)),
            cache: None,
            queue: VecDeque::new(),
            excluded: HashSet::new(),
            total: 0,
            completed: 0,
            skipped: 0,
            seconds_per_item: None,
            first_error: None,
            refresh_covers: false,
            collapsed: false,
        }
    }

    fn checking(&self) -> bool {
        matches!(
            self.phase,
            Phase::Checking | Phase::RecordingQuality(_) | Phase::Planning
        )
    }

    fn progress_percent(&self) -> f32 {
        if self.checking() {
            self.check_progress.load(Ordering::Relaxed) as f32 * 100.0 / CHECK_PROGRESS_END as f32
        } else {
            (self.completed + self.skipped) as f32 * 100.0 / self.total.max(1) as f32
        }
    }

    fn active(&self) -> Option<(Item, Instant)> {
        match self.phase {
            Phase::Preparing(item, start)
            | Phase::Ready(item, start, _)
            | Phase::Applying(item, start) => Some((item, start)),
            _ => None,
        }
    }

    fn estimate(&self) -> Option<Duration> {
        let estimate = self.seconds_per_item?;
        let remaining = self.queue.len() as f64 * estimate;
        let current = self.active().map_or(0., |(_, start)| {
            (estimate - start.elapsed().as_secs_f64()).max(0.)
        });
        Some(Duration::from_secs_f64(remaining + current))
    }

    fn complete(&mut self, started: Instant) {
        let seconds = started.elapsed().as_secs_f64();
        self.seconds_per_item = Some(
            self.seconds_per_item
                .map_or(seconds, |mean| mean * 0.75 + seconds * 0.25),
        );
        self.completed += 1;
        self.phase = Phase::Idle;
    }
}

pub(super) fn pulses() -> impl iced::futures::Stream<Item = Message> {
    let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if sender
                .unbounded_send(Message::Optimization(Event::Pulse))
                .is_err()
            {
                break;
            }
        }
    });
    receiver
}

pub(super) fn progress_ring(progress: f32, light: bool, paused: bool) -> Element<'static, Message> {
    const SIZE: f32 = 49.;
    const CENTER: f32 = SIZE / 2.;
    const RADIUS: f32 = 22.5;

    let progress = progress.clamp(0., 100.);
    let color = |color: iced::Color| {
        let [r, g, b, _] = color.into_rgba8();
        format!("#{r:02x}{g:02x}{b:02x}")
    };
    let track = color(tokens::muted(light));
    let accent = color(tokens::accent(light));
    let arc = if progress > 0. {
        let circumference = std::f32::consts::TAU * RADIUS;
        let filled = circumference * (progress / 100.);
        let empty = circumference - filled;
        format!(
            r#"<circle cx="{CENTER}" cy="{CENTER}" r="{RADIUS}" stroke="{accent}"
                 stroke-dasharray="{filled:.4} {empty:.4}" transform="rotate(-90 {CENTER} {CENTER})"/>"#
        )
    } else {
        String::new()
    };
    let graphic = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {SIZE} {SIZE}" fill="none" stroke-width="4">
            <circle cx="{CENTER}" cy="{CENTER}" r="{RADIUS}" stroke="{track}" stroke-opacity="0.24"/>
            {arc}
        </svg>"#
    );
    stack![
        svg(svg::Handle::from_memory(graphic.into_bytes()))
            .width(SIZE)
            .height(SIZE),
        container(if paused {
            Element::from(Icon::Pause.view().width(17).height(17))
        } else {
            Element::from(text(format!("{}%", progress as u32)).size(14))
        })
        .center(SIZE),
    ]
    .into()
}

impl Shell {
    pub(super) fn startup_optimization_running(&self) -> bool {
        self.optimization.as_ref().is_some_and(|run| {
            !matches!(run.phase, Phase::Finished)
                && matches!(&self.loader.state, LoadState::Ready(session) if session.path == run.path)
        })
    }

    pub(super) fn stop_old_optimization(&mut self, path: &std::path::Path) {
        if let Some(run) = &self.optimization
            && run.path != path
        {
            run.cancelled.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn startup_optimize(&mut self) -> Task<Message> {
        if self.storage.copying() || std::env::args_os().any(|arg| arg == "--no-auto-optimize") {
            return Task::none();
        }
        self.run_optimization()
    }
    pub(super) fn run_optimization(&mut self) -> Task<Message> {
        let LoadState::Ready(session) = &self.loader.state else {
            return Task::none();
        };
        if self.demo
            || session.partial
            || self
                .optimization
                .as_ref()
                .is_some_and(|run| run.path == session.path)
        {
            return Task::none();
        }
        let path = session.path.clone();
        self.stop_old_optimization(&path);
        let notes: Vec<_> = self
            .cards
            .iter()
            .rev()
            .map(|card| card.manifest.id)
            .collect();
        let run = Run::new(path.clone());
        let id = run.id;
        let cancelled = run.cancelled.clone();
        let check_progress = run.check_progress.clone();
        self.optimization = Some(run);
        super::super::worker::run(
            move || {
                media_quality::scan(&path, &notes, &cancelled, |fraction| {
                    check_progress.store(
                        (fraction * SCAN_PROGRESS_END as f64) as usize,
                        Ordering::Relaxed,
                    );
                })
                .map(Arc::new)
                .map_err(|error| error.to_string())
            },
            move |result| Message::Optimization(Event::Scanned(id, result)),
        )
    }

    pub(super) fn pending_quality_files(&self) -> Option<Vec<media_quality::Candidate>> {
        let run = self.optimization.as_ref()?;
        let Phase::AwaitingQuality(scan) = &run.phase else {
            return None;
        };
        Some(
            scan.candidates
                .iter()
                .filter(|file| {
                    file.card
                        .is_some_and(|id| !run.excluded.contains(&Item::Note(id)))
                })
                .cloned()
                .collect(),
        )
    }

    pub(super) fn confirm_optimization_quality(
        &mut self,
        choices: HashMap<MediaId, Mode>,
    ) -> Task<Message> {
        let Some(run) = self.optimization.as_mut() else {
            return Task::none();
        };
        let Phase::AwaitingQuality(scan) = &run.phase else {
            return Task::none();
        };
        let LoadState::Ready(session) = &self.loader.state else {
            return Task::none();
        };
        if session.path != run.path || run.cancelled.load(Ordering::Relaxed) {
            return Task::none();
        }
        let library = session.library.clone();
        let scan = scan.clone();
        let excluded: HashSet<_> = run
            .excluded
            .iter()
            .filter_map(|item| match item {
                Item::Note(id) => Some(*id),
                _ => None,
            })
            .collect();
        let id = run.id;
        let cancelled = run.cancelled.clone();
        run.phase = Phase::RecordingQuality(
            scan.external_cards()
                .filter(|id| !excluded.contains(id))
                .collect(),
        );
        super::super::worker::run(
            move || {
                Ok(library
                    .lock()
                    .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA.to_owned())?
                    .record_media_quality(&scan, &choices, &excluded, &cancelled))
            },
            move |result| Message::Optimization(Event::QualityRecorded(id, result)),
        )
    }

    /// Claim the card for the user for the rest of this run.
    pub(super) fn reserve_optimization_item(&mut self, item: Item) -> bool {
        if !self.startup_optimization_running() {
            return true;
        }
        let run = self.optimization.as_mut().unwrap();
        let registering = matches!((&run.phase, item),
            (Phase::RecordingQuality(cards), Item::Note(id)) if cards.contains(&id));
        if registering || run.active().is_some_and(|(current, _)| current == item) {
            self.activity_toast(
                labels::ETA_KARTOCHKA_SEYCHAS_OPTIMIZIRUETSYA_POPROBUYTE,
                false,
            );
            return false;
        }
        run.excluded.insert(item);
        let before = run.queue.len();
        run.queue.retain(|queued| *queued != item);
        run.skipped += before - run.queue.len();
        true
    }

    pub(super) fn update_optimization(&mut self, event: Event) -> Task<Message> {
        let gallery_visible = self.media_section_open();
        let Some(run) = &mut self.optimization else {
            return Task::none();
        };
        let mut reload_gallery = false;
        match event {
            Event::Cancel => run.cancelled.store(true, Ordering::Relaxed),
            Event::ToggleCollapsed => {
                run.collapsed = !run.collapsed;
                return Task::none();
            }
            Event::Pulse => {}
            Event::Scanned(id, result) if run.id == id && matches!(run.phase, Phase::Checking) => {
                match result {
                    Ok(scan) => run.phase = Phase::AwaitingQuality(scan),
                    Err(error) => {
                        run.first_error = Some(error);
                        run.phase = Phase::Idle;
                    }
                }
            }
            Event::QualityRecorded(id, result)
                if run.id == id && matches!(run.phase, Phase::RecordingQuality(_)) =>
            {
                run.phase = Phase::Idle;
                match result {
                    Err(error) => run.first_error = Some(error),
                    Ok(report) => {
                        let LoadState::Ready(session) = &mut self.loader.state else {
                            return self.advance_optimization();
                        };
                        if session.path != run.path {
                            return self.advance_optimization();
                        }
                        run.refresh_covers |= !report.cards.is_empty();
                        for updated in report.cards.into_values() {
                            self.search_index.update(&updated);
                            session.search_index.update(&updated);
                            for card in self
                                .cards
                                .iter_mut()
                                .chain(session.cards.iter_mut())
                                .filter(|card| card.manifest.id == updated.manifest.id)
                            {
                                *card = updated.clone();
                            }
                            if self.nav.overlay == Some(Overlay::Card(updated.manifest.id))
                                && !self.editing
                            {
                                self.media.items.clone_from(&updated.manifest.media);
                                reload_gallery = gallery_visible;
                            }
                        }
                        run.first_error = report.warning;
                        if run.first_error.is_none() && !run.cancelled.load(Ordering::Relaxed) {
                            let plan = self.plan_optimization();
                            let gallery = if reload_gallery {
                                self.load_media_previews(true)
                            } else {
                                Task::none()
                            };
                            return Task::batch([plan, gallery]);
                        }
                    }
                }
            }
            Event::Planned(id, result) if run.id == id && matches!(run.phase, Phase::Planning) => {
                run.phase = Phase::Idle;
                match result {
                    Ok(plan) => {
                        run.queue.extend(
                            plan.items
                                .iter()
                                .copied()
                                .filter(|item| !run.excluded.contains(item)),
                        );
                        run.total = run.queue.len();
                        run.cache = Some(plan);
                    }
                    Err(error) => run.first_error = Some(error),
                }
            }
            Event::Prepared(id, result) if run.id == id => {
                let Phase::Preparing(item, started) = run.phase else {
                    return Task::none();
                };
                match result {
                    Ok(prepared)
                        if !matches!(*prepared, Prepared::Unchanged)
                            && !run.cancelled.load(Ordering::Relaxed) =>
                    {
                        run.phase = Phase::Ready(item, started, prepared);
                    }
                    Ok(_) => run.complete(started),
                    Err(error) => {
                        run.first_error.get_or_insert(error);
                        run.complete(started);
                    }
                }
            }
            Event::Applied(id, result) if run.id == id => {
                let Phase::Applying(item, started) = run.phase else {
                    return Task::none();
                };
                let current_session = matches!(&self.loader.state, LoadState::Ready(session) if session.path == run.path);
                if current_session && matches!(item, Item::Title(_)) {
                    self.cinema.saving = false;
                }
                match result {
                    Ok(applied) if current_session => {
                        if let Some(warning) = applied.warning {
                            run.first_error.get_or_insert(warning);
                        }
                        if let Some(data) = applied.cinema {
                            self.cinema.replace_data(data);
                        }
                        if let Some(manifest) = applied.manifest
                            && let LoadState::Ready(session) = &mut self.loader.state
                        {
                            for card in self
                                .cards
                                .iter_mut()
                                .chain(session.cards.iter_mut())
                                .filter(|c| c.manifest.id == manifest.id)
                            {
                                card.manifest.media.clone_from(&manifest.media);
                            }
                            if self.nav.overlay == Some(Overlay::Card(manifest.id)) && !self.editing
                            {
                                self.media.items.clone_from(&manifest.media);
                                if let Some(decisions) = applied.quality {
                                    self.media.quality = decisions;
                                }
                                if applied.reload_previews {
                                    self.media.posters.clear();
                                    self.media_sizes.clear();
                                    self.media_generation += 1;
                                    reload_gallery = true;
                                }
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(error) => {
                        run.first_error.get_or_insert(error);
                    }
                }
                run.complete(started);
            }
            _ => return Task::none(),
        }
        let gallery = if reload_gallery {
            self.load_media_previews(self.media_section_open())
        } else {
            Task::none()
        };
        Task::batch([gallery, self.advance_optimization()])
    }

    fn plan_optimization(&mut self) -> Task<Message> {
        let run = self.optimization.as_mut().unwrap();
        let notes = self
            .cards
            .iter()
            .rev()
            .map(|card| card.manifest.id)
            .collect();
        let cinema = self.cinema.optimization_snapshot();
        let id = run.id;
        let path = run.path.clone();
        let cancelled = run.cancelled.clone();
        let check_progress = run.check_progress.clone();
        run.phase = Phase::Planning;
        super::super::worker::run(
            move || {
                queued_optimization::plan_with_progress(
                    &path,
                    notes,
                    &cinema,
                    &cancelled,
                    |fraction| {
                        let remaining = CHECK_PROGRESS_END - SCAN_PROGRESS_END;
                        let done = SCAN_PROGRESS_END + (fraction * remaining as f64) as usize;
                        check_progress.store(done, Ordering::Relaxed);
                    },
                )
                .map(Arc::new)
                .map_err(|error| error.to_string())
            },
            move |result| Message::Optimization(Event::Planned(id, result)),
        )
    }

    fn advance_optimization(&mut self) -> Task<Message> {
        let Some(run) = &mut self.optimization else {
            return Task::none();
        };
        if matches!(
            run.phase,
            Phase::Finished
                | Phase::Checking
                | Phase::RecordingQuality(_)
                | Phase::Planning
                | Phase::Preparing(..)
                | Phase::Applying(..)
        ) {
            return Task::none();
        }
        let session = match &self.loader.state {
            LoadState::Ready(session) if session.path == run.path => Some(session),
            _ => None,
        };
        let cancelled = run.cancelled.load(Ordering::Relaxed) || session.is_none();
        if cancelled || (matches!(run.phase, Phase::Idle) && run.queue.is_empty()) {
            run.phase = Phase::Finished;
            run.cache = None;
            if session.is_none() {
                return Task::none();
            }
            let error = run.first_error.take();
            let refresh_covers = run.refresh_covers;
            let empty = run.total == 0;
            if cancelled {
                self.activity_toast(labels::FONOVAYA_OPTIMIZATSIYA_OSTANOVLENA, false);
            } else if let Some(error) = error {
                self.activity_toast(
                    labels::format_label!(FORMAT_OPTIMIZATSIYA_ZAVERSHILAS_S_OSHIBKOY[error]),
                    true,
                );
            } else if empty {
                self.activity_toast(labels::OPTIMIZATSIYA_ZAVERSHENA_FAYLY_UZHE_PROVERENY, false);
            } else {
                self.activity_toast(labels::FONOVAYA_OPTIMIZATSIYA_ZAVERSHENA, false);
            }
            let covers = if refresh_covers {
                self.load_covers()
            } else {
                Task::none()
            };
            let storage = if self.nav.dialog == Some(Dialog::Storage) && !self.nav.saving {
                self.storage_operation(None)
            } else {
                Task::none()
            };
            let next = if std::mem::take(&mut self.quality_requeue) && !cancelled {
                self.optimization = None;
                self.startup_optimize()
            } else {
                Task::none()
            };
            return Task::batch([covers, storage, next]);
        }
        if matches!(run.phase, Phase::AwaitingQuality(_)) {
            if self
                .pending_quality_files()
                .is_none_or(|files| files.is_empty())
            {
                return self.confirm_optimization_quality(HashMap::new());
            }
            if !self.editing
                && !self.nav.saving
                && !self.cinema.saving
                && !self.cinema_present()
                && !self.cinema_upgrade_prompt()
                && self.migration.is_none()
                && matches!(self.nav.dialog, None | Some(Dialog::Storage))
            {
                self.show_quality_forecast();
            }
            return Task::none();
        }
        if self.nav.saving || self.cinema.saving {
            return Task::none();
        }
        let session = session.unwrap();
        let id = run.id;
        if let Phase::Ready(item, started, prepared) =
            std::mem::replace(&mut run.phase, Phase::Idle)
        {
            run.phase = Phase::Applying(item, started);
            let reload_previews = matches!(prepared.as_ref(), Prepared::Note { previews, .. } if !previews.is_empty());
            run.refresh_covers |= reload_previews;
            if matches!(item, Item::Title(_)) {
                self.cinema.saving = true;
            }
            let library = session.library.clone();
            return super::super::worker::run(
                move || {
                    let library = library
                        .lock()
                        .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA.to_owned())?;
                    let result = library.apply_queued_optimization(&prepared);
                    // Refresh the attachment paths even if cleanup after commit was deferred.
                    let manifest = match item {
                        Item::Note(id) => library
                            .read_card(id)
                            .ok()
                            .map(|card| card.card().manifest.clone()),
                        Item::Title(_) => None,
                    };
                    let (cinema, warning) = match result {
                        Ok(cinema) => (cinema, None),
                        Err(error) => (None, Some(error.to_string())),
                    };
                    let quality = manifest.as_ref().and_then(|card| {
                        media_quality::Policies::load(library.root())
                            .ok()
                            .map(|policy| policy.for_note(card.id))
                    });
                    Ok(Box::new(Applied {
                        cinema,
                        manifest,
                        reload_previews,
                        quality,
                        warning,
                    }))
                },
                move |result| Message::Optimization(Event::Applied(id, result)),
            );
        }
        let Some(item) = run.queue.pop_front() else {
            return Task::none();
        };
        let plan = run.cache.as_ref().unwrap().clone();
        let path = run.path.clone();
        let cancel = run.cancelled.clone();
        let cinema = matches!(item, Item::Title(_)).then(|| self.cinema.optimization_snapshot());
        run.phase = Phase::Preparing(item, Instant::now());
        super::super::worker::run(
            move || {
                queued_optimization::prepare(&path, item, cinema.as_ref(), &plan.cache, &cancel)
                    .map(Arc::new)
                    .map_err(|error| error.to_string())
            },
            move |result| Message::Optimization(Event::Prepared(id, result)),
        )
    }

    pub(super) fn optimization_toast(&self) -> Option<Element<'_, Message>> {
        let run = self
            .optimization
            .as_ref()
            .filter(|_| self.startup_optimization_running())?;
        let processed = run.completed + run.skipped;
        let cancelled = run.cancelled.load(Ordering::Relaxed);
        if matches!(run.phase, Phase::AwaitingQuality(_)) {
            return None;
        }
        let checking = run.checking();
        let progress = run.progress_percent();
        let stage = if checking {
            labels::OPTIMIZATION_CHECK_STAGE
        } else {
            labels::OPTIMIZATION_APPLY_STAGE
        };
        let toggle = Message::Optimization(Event::ToggleCollapsed);
        if run.collapsed {
            let open = button(progress_ring(progress, self.light_theme, false))
                .padding(2)
                .style(|t, _| button::Style {
                    background: Some(tokens::surface(t).into()),
                    border: iced::Border::default().rounded(32),
                    ..Default::default()
                })
                .on_press(toggle.clone());
            return Some(
                crate::ui::tooltip::hint(
                    self.accessible_control(
                        "optimization-expand".into(),
                        "Развернуть оптимизацию",
                        true,
                        toggle,
                        open,
                    ),
                    "Развернуть оптимизацию",
                    iced::widget::tooltip::Position::Left,
                )
                .into(),
            );
        }
        let eta = (!checking && !cancelled)
            .then(|| run.estimate())
            .flatten()
            .map(|duration| {
                if duration.as_secs() >= 60 {
                    labels::format_label!(FORMAT_MIN [], duration.as_secs().div_ceil(60))
                } else if duration.as_secs() < 5 {
                    labels::MEN_SHE_5_S.into()
                } else {
                    labels::format_label!(FORMAT_S_2 [], duration.as_secs().div_ceil(5) * 5)
                }
            });
        let title = if cancelled {
            labels::OSTANAVLIVAEM
        } else if checking {
            labels::PROVERYAEM_BIBLIOTEKU
        } else {
            "Обработка файлов"
        };
        let detail = if checking {
            format!("Этап {stage}")
        } else {
            let count = format!("{processed} из {}", run.total);
            match eta {
                Some(eta) => format!("{count} · {eta}"),
                None => count,
            }
        };
        let header = if checking {
            labels::OPTIMIZATSIYA_V_FONE.to_owned()
        } else {
            format!("{} · {stage}", labels::OPTIMIZATSIYA_V_FONE)
        };
        let controls = row![
            self.progress_icon(
                "cancel-optimization",
                Icon::Stop,
                labels::OTMENIT_OPTIMIZATSIYU,
                Message::Optimization(Event::Cancel),
                !cancelled
            ),
            self.progress_icon(
                "optimization-collapse",
                Icon::ChevronDown,
                "Свернуть в кружок",
                toggle,
                true
            )
        ]
        .spacing(1);
        Some(self.progress_card(
            progress::Card {
                header: header.into(),
                title,
                detail,
                percent: Some(progress),
                attention: cancelled,
            },
            controls.into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_skip_queued_cards_and_wait_only_for_the_active_card() {
        let settings = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
        let path = session.path.clone();
        let mut shell = Shell::with_demo(false);
        shell.loader.state = LoadState::Ready(session);
        let (first, second, third) = (
            Item::Note(CardId::new()),
            Item::Note(CardId::new()),
            Item::Title(Uuid::new_v4()),
        );
        let mut run = Run::new(path);
        run.phase = Phase::Preparing(first, Instant::now());
        run.queue = VecDeque::from([second, third]);
        run.total = 3;
        shell.optimization = Some(run);
        assert!(!shell.reserve_optimization_item(first));
        assert!(shell.reserve_optimization_item(second));
        let newly_created = Item::Note(CardId::new());
        assert!(shell.reserve_optimization_item(newly_created));
        let run = shell.optimization.as_ref().unwrap();
        assert_eq!(run.queue, [third]);
        assert_eq!(run.skipped, 1);
        assert!(run.excluded.contains(&newly_created));
        let _ = shell.update_optimization(Event::Cancel);
        let id = shell.optimization.as_ref().unwrap().id;
        let _ = shell.update_optimization(Event::Prepared(id, Ok(Arc::new(Prepared::Unchanged))));
        assert!(!shell.startup_optimization_running());
        assert_eq!(shell.optimization.as_ref().unwrap().queue, [third]);
    }

    #[test]
    fn completed_check_resets_progress_for_the_actual_optimization_queue() {
        let settings = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
        let mut run = Run::new(session.path.clone());
        assert_eq!(run.progress_percent(), 0.0);
        run.check_progress.store(450, Ordering::Relaxed);
        assert_eq!(run.progress_percent(), 45.0);
        run.phase = Phase::Planning;
        run.check_progress
            .store(CHECK_PROGRESS_END, Ordering::Relaxed);
        assert_eq!(run.progress_percent(), 100.0);

        let excluded = Item::Note(CardId::new());
        let first = Item::Note(CardId::new());
        let second = Item::Note(CardId::new());
        run.excluded.insert(excluded);
        let mut plan = queued_optimization::plan(
            &session.path,
            Vec::new(),
            &Cinema::default(),
            &run.cancelled,
        )
        .unwrap();
        plan.items = vec![excluded, first, second];
        let id = run.id;
        let mut shell = Shell::with_demo(false);
        shell.loader.state = LoadState::Ready(session);
        shell.nav.saving = true;
        shell.optimization = Some(run);
        let _ = shell.update_optimization(Event::Planned(id, Ok(Arc::new(plan))));
        let run = shell.optimization.as_mut().unwrap();
        assert_eq!(run.queue, [first, second]);
        assert_eq!(run.progress_percent(), 0.0);
        run.queue.pop_front();
        run.complete(Instant::now());
        assert_eq!(run.progress_percent(), 50.0);
    }

    #[test]
    #[ignore = "render the background optimization toast in both stages"]
    fn render_optimization_progress() {
        let settings = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
        let run = Run::new(session.path.clone());
        run.check_progress.store(460, Ordering::Relaxed);
        let mut shell = Shell::with_demo(true);
        shell.size = Size::new(900., 640.);
        shell.loader.state = LoadState::Ready(session);
        shell.optimization = Some(run);
        super::super::visual_tests::render(&shell, "optimization-check");

        let run = shell.optimization.as_mut().unwrap();
        run.phase = Phase::Idle;
        run.completed = 42;
        run.total = 100;
        run.queue = (0..58).map(|_| Item::Note(CardId::new())).collect();
        run.seconds_per_item = Some(0.6);
        super::super::visual_tests::render(&shell, "optimization-apply");

        shell.light_theme = true;
        super::super::visual_tests::render(&shell, "optimization-apply-light");
    }
}
