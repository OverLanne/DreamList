use super::*;
use crate::storage::{
    cinema::Cinema,
    media_quality::{self, Mode, RecordedQuality, Scan},
    queued_optimization::{self, Item, Plan, Prepared},
};
use crate::ui::labels;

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
    StampDone(Uuid, bool),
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
    fold: Option<(Instant, f32)>,
    stamp: Option<(bool, Instant)>,
    checked: bool,
    completed_stamp: bool,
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
            fold: None,
            stamp: None,
            checked: false,
            completed_stamp: false,
        }
    }

    fn fold_value(&self, now: Instant) -> f32 {
        let target = if self.collapsed { 1. } else { 0. };
        let Some((start, from)) = self.fold else {
            return target;
        };
        let t = (now.saturating_duration_since(start).as_secs_f32() / 0.43).min(1.);
        target + (from - target) * (1. - t).powi(3)
    }

    fn show_stamp(&mut self, check: bool) -> Task<Message> {
        let id = self.id;
        self.stamp = Some((check, Instant::now()));
        self.fold = None;
        if check {
            self.checked = true;
        }
        // A preflight stamp before quality selection isn't a terminal notice.
        // An empty, already planned queue needs only the check stamp.
        self.completed_stamp = !check || (matches!(self.phase, Phase::Idle) && self.total == 0);
        Task::perform(
            async {
                async_io::Timer::after(Duration::from_millis(1320)).await;
            },
            move |_| Message::Optimization(Event::StampDone(id, check)),
        )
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
    iced::futures::stream::unfold((), |()| async {
        async_io::Timer::after(Duration::from_secs(1)).await;
        Some((Message::Optimization(Event::Pulse), ()))
    })
}

pub(super) fn progress_ring(progress: f32, light: bool, paused: bool) -> Element<'static, Message> {
    const SIZE: f32 = 49.;
    let progress = progress.clamp(0., 100.);
    motion(
        MotionFx::Ring(progress / 100., tokens::accent(light), tokens::muted(light)),
        container(if paused {
            Element::from(Icon::Pause.view().width(17).height(17))
        } else {
            Element::from(text(format!("{}%", progress as u32)).size(14))
        })
        .center(SIZE),
    )
}

impl Shell {
    pub(super) fn folding_optimization(&self) -> bool {
        self.optimization
            .as_ref()
            .is_some_and(|run| run.fold.is_some())
            && self.startup_optimization_running()
    }
    pub(super) fn tick_optimization(&mut self, now: Instant) {
        let enabled = self.motion_enabled();
        if let Some(run) = &mut self.optimization
            && let Some((start, _)) = run.fold
            && (!enabled || now.saturating_duration_since(start) >= Duration::from_millis(430))
        {
            run.fold = None;
        }
    }
    fn can_show_quality_forecast(&self) -> bool {
        !self.recovering()
            && !self.editing
            && !self.nav.saving
            && !self.cinema.saving
            && !self.cinema_present()
            && !self.cinema_upgrade_prompt()
            && self.migration.is_none()
            && self.compatibility_restore.is_none()
            && self.pending_motion.is_none()
            && !self.storage.confirming_deletion()
            && !self.storage.copying()
            && !self
                .exchange
                .as_deref()
                .is_some_and(|s| s.visible() || s.confirming())
            && matches!(self.nav.dialog, None | Some(Dialog::Storage))
    }

    // Publishing a cover takes the cinema write lock. Don't acquire it
    // between the start of an exit and the deferred Close command.
    fn defer_cover_commit(&self) -> bool {
        self.pending_motion
            .as_ref()
            .is_some_and(PendingMotion::closing)
            && (self.cinema_present() || self.atlas_popup())
            && self
                .optimization
                .as_ref()
                .is_some_and(|run| matches!(run.phase, Phase::Ready(Item::Title(_), ..)))
    }

    pub(super) fn needs_optimization_pulse(&self) -> bool {
        self.startup_optimization_running()
            && self.optimization.as_ref().is_some_and(|run| {
                if run.stamp.is_some() || run.cancelled.load(Ordering::Relaxed) {
                    return false;
                }
                // Iced recomputes subscriptions after every update. A blocked
                // phase resumes when its blocker closes, without polling it.
                match run.phase {
                    Phase::AwaitingQuality(_) => self.can_show_quality_forecast(),
                    Phase::Idle | Phase::Ready(..) => {
                        !self.nav.saving && !self.cinema.saving && !self.defer_cover_commit()
                    }
                    Phase::Finished => false,
                    // Workers publish their own results. Poll only for visible progress.
                    _ => self.window_focused,
                }
            })
    }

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
            // A partial or disabled startup may not install a replacement run.
            // Detach it now so returning to this path can start a fresh check.
            self.optimization = None;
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
    pub(super) fn reserve_audit_titles(&mut self, ids: &[Uuid]) -> bool {
        if !self.startup_optimization_running() {
            return true;
        }
        let run = self.optimization.as_mut().unwrap();
        if let Some((Item::Title(active), _)) = run.active()
            && ids.contains(&active)
        {
            // Reject the whole change before touching any other queued cover.
            return self.reserve_optimization_item(Item::Title(active));
        }
        run.excluded.extend(ids.iter().copied().map(Item::Title));
        let before = run.queue.len();
        run.queue.retain(|item| !run.excluded.contains(item));
        run.skipped += before - run.queue.len();
        true
    }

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
        if !run.excluded.insert(item) {
            return true;
        }
        let before = run.queue.len();
        run.queue.retain(|queued| *queued != item);
        run.skipped += before - run.queue.len();
        true
    }

    pub(super) fn update_optimization(&mut self, event: Event) -> Task<Message> {
        let animate = self.motion_enabled();
        let gallery_visible = self.media_section_open();
        let Some(run) = &mut self.optimization else {
            return Task::none();
        };
        if matches!(run.phase, Phase::Finished) {
            return Task::none();
        }
        let mut reload_gallery = false;
        match event {
            Event::Cancel => {
                run.stamp = None;
                run.fold = None;
                run.cancelled.store(true, Ordering::Relaxed);
            }
            Event::StampDone(id, check)
                if id == run.id && run.stamp.is_some_and(|(stage, _)| stage == check) =>
            {
                run.stamp = None;
            }
            Event::ToggleCollapsed => {
                if run.stamp.is_some() || matches!(run.phase, Phase::Finished) {
                    return Task::none();
                }
                let now = Instant::now();
                run.fold = animate.then(|| (now, run.fold_value(now)));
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
                            self.cinema.replace_optimized_cinema(data);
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
        let animate = self.motion_enabled();
        let defer_cover = self.defer_cover_commit();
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
        if !cancelled && run.stamp.is_some() {
            return Task::none();
        }
        if !cancelled && run.first_error.is_none() && matches!(run.phase, Phase::Idle) {
            if !run.checked && run.cache.is_some() {
                if animate {
                    return run.show_stamp(true);
                }
                run.checked = true;
            }
            if run.queue.is_empty() && run.total > 0 && !run.completed_stamp && animate {
                return run.show_stamp(false);
            }
        }
        if cancelled || (matches!(run.phase, Phase::Idle) && run.queue.is_empty()) {
            run.fold = None;
            run.stamp = None;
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
            } else if empty && !run.completed_stamp {
                self.activity_toast(labels::OPTIMIZATSIYA_ZAVERSHENA_FAYLY_UZHE_PROVERENY, false);
            } else if !empty && !run.completed_stamp {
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
        if let Phase::AwaitingQuality(scan) = &run.phase {
            if matches!(
                self.nav.dialog,
                Some(Dialog::QualityForecast | Dialog::QualityReview)
            ) {
                return Task::none();
            }
            if !scan.candidates.iter().any(|f| {
                f.card
                    .is_some_and(|id| !run.excluded.contains(&Item::Note(id)))
            }) {
                return self.confirm_optimization_quality(HashMap::new());
            }
            if self.can_show_quality_forecast() {
                let run = self.optimization.as_mut().unwrap();
                if !run.checked && animate {
                    return run.show_stamp(true);
                }
                run.checked = true;
                self.show_quality_forecast();
            }
            return Task::none();
        }
        if self.nav.saving || self.cinema.saving || defer_cover {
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
            let cancelled = run.cancelled.clone();
            return super::super::worker::run(
                move || {
                    let library = library
                        .lock()
                        .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA.to_owned())?;
                    // Cancellation may have arrived while waiting for the library.
                    // Once publication starts, allow the transaction to finish.
                    if cancelled.load(Ordering::Relaxed) {
                        return Err(labels::FONOVAYA_OPTIMIZATSIYA_OSTANOVLENA.to_owned());
                    }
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
        // The notification sits above clickable cards, including while it folds.
        self.optimization_content().map(opaque)
    }

    fn optimization_content(&self) -> Option<Element<'_, Message>> {
        let run = self
            .optimization
            .as_ref()
            .filter(|_| self.startup_optimization_running())?;
        let processed = run.completed + run.skipped;
        let cancelled = run.cancelled.load(Ordering::Relaxed);
        let accent = tokens::accent(self.light_theme);
        let muted = tokens::muted(self.light_theme);
        if let Some((check, started)) = run.stamp {
            let stamp = motion(
                MotionFx::Stamp(started, accent),
                container(Icon::Check.view().width(32).height(32).style(move |_, _| {
                    iced::widget::svg::Style {
                        color: Some(accent),
                    }
                }))
                .center(56),
            );
            if run.collapsed {
                return Some(motion(
                    MotionFx::StampExit(started),
                    container(stamp).padding(4).style(|theme| {
                        let mut style = tokens::panel(theme);
                        style.border.radius = 32.into();
                        style
                    }),
                ));
            }
            let (title, detail) = if check {
                let found = if let Phase::AwaitingQuality(scan) = &run.phase {
                    scan.candidates
                        .iter()
                        .filter(|f| {
                            f.card
                                .is_some_and(|id| !run.excluded.contains(&Item::Note(id)))
                        })
                        .count()
                } else {
                    0
                };
                (
                    "Проверка завершена",
                    if found > 0 {
                        format!("Найдено изображений — {found}")
                    } else if run.total > 0 {
                        format!("К обработке — {}", run.total)
                    } else {
                        "Все файлы проверены".into()
                    },
                )
            } else {
                (
                    "Оптимизация завершена",
                    format!(
                        "Обработано — {} · Пропущено — {}",
                        run.completed, run.skipped
                    ),
                )
            };
            return Some(motion(
                MotionFx::StampExit(started),
                container(
                    row![
                        stamp,
                        iced::widget::column![
                            text(title).size(15),
                            text(detail).size(12).color(muted)
                        ]
                        .spacing(3)
                    ]
                    .spacing(12)
                    .align_y(iced::Alignment::Center),
                )
                .width(380)
                .padding([14, 16])
                .style(tokens::panel),
            ));
        }
        if matches!(run.phase, Phase::AwaitingQuality(_)) {
            return None;
        }
        let checking = run.checking() && !run.checked;
        let progress = if run.checked && run.checking() {
            0.
        } else {
            run.progress_percent()
        };
        let stage = if checking {
            labels::OPTIMIZATION_CHECK_STAGE
        } else {
            labels::OPTIMIZATION_APPLY_STAGE
        };
        let toggle = Message::Optimization(Event::ToggleCollapsed);
        let fold = run.fold_value(Instant::now());
        let size = 56. - 7. * fold;
        let ring = motion(
            MotionFx::LiveRing(progress / 100., accent, muted),
            container(text(format!("{}%", progress as u32)).size(14).color(accent)).center(size),
        );
        if run.collapsed && run.fold.is_none() {
            let open = button(ring)
                .padding(6)
                .style(|t, s| button::Style {
                    background: Some(tokens::surface(t).into()),
                    border: iced::Border::default().rounded(32).width(1).color(
                        if matches!(s, button::Status::Hovered | button::Status::Pressed) {
                            tokens::highlight(t)
                        } else {
                            tokens::panel(t).border.color
                        },
                    ),
                    ..Default::default()
                })
                .on_press(toggle.clone());
            let label = "Развернуть оптимизацию";
            return Some(
                crate::ui::tooltip::hint(
                    self.accessible_control(
                        "optimization-expand".into(),
                        label,
                        true,
                        toggle,
                        open,
                    ),
                    label,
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
        let detail = if checking || cancelled {
            None
        } else if run.checking() {
            Some("Подготовка очереди".into())
        } else {
            let count = format!("{processed} из {}", run.total);
            Some(match eta {
                Some(eta) => format!("{count} · {eta}"),
                None => count,
            })
        };
        let alpha = (1. - fold * 1.6).max(0.);
        let width = 380. - 319. * fold;
        let lines = iced::widget::column![
            text(format!("Этап {stage}"))
                .wrapping(iced::widget::text::Wrapping::None)
                .size(12)
                .color(muted.scale_alpha(alpha)),
            text(title)
                .size(15)
                .wrapping(iced::widget::text::Wrapping::None)
                .color(
                    if self.light_theme {
                        iced::Color::from_rgb8(26, 39, 46)
                    } else {
                        tokens::TEXT
                    }
                    .scale_alpha(alpha)
                ),
            detail.map(|d| text(d)
                .size(12)
                .wrapping(iced::widget::text::Wrapping::None)
                .color(muted.scale_alpha(alpha)))
        ]
        .spacing(2)
        .width(Fill);
        let controls = (fold < 0.12).then(|| {
            row![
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
            .spacing(1)
        });
        let inner = row![
            ring,
            (alpha > 0.).then(|| container(lines).clip(true).width(Fill)),
            controls
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);
        Some(
            container(inner)
                .width(width)
                .center_y(84. - 23. * fold)
                .padding(iced::Padding::from([14. - 8. * fold, 16. - 10. * fold]))
                .style(move |theme| {
                    let mut style = tokens::panel(theme);
                    style.border.radius = (12. + 20. * fold).into();
                    style
                })
                .into(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_and_stamp_release_frames_and_wait_for_the_correct_dialog() {
        let settings = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
        let mut shell = Shell::with_demo(false);
        let run = Run::new(session.path.clone());
        let id = run.id;
        shell.loader.state = LoadState::Ready(session);
        shell.optimization = Some(run);
        shell.window_focused = true;
        shell.system_reduce = false;
        shell.reduce = false;
        let _ = shell.update_optimization(Event::ToggleCollapsed);
        assert!(shell.folding_optimization());
        let run = shell.optimization.as_ref().unwrap();
        let start = run.fold.unwrap().0;
        assert_eq!(run.fold_value(start), 0.);
        assert!((0.0..1.0).contains(&run.fold_value(start + Duration::from_millis(150))));
        shell.tick_optimization(start + Duration::from_millis(431));
        assert!(!shell.folding_optimization());
        shell.reduce = true;
        let _ = shell.update_optimization(Event::ToggleCollapsed);
        assert!(!shell.folding_optimization());
        assert!(!shell.optimization.as_ref().unwrap().collapsed);
        shell.reduce = false;
        let mut scan = Scan::default();
        let media = MediaId::new();
        scan.candidates.push(media_quality::Candidate::from_encoded(
            Some(CardId::new()),
            crate::domain::model::Media {
                id: media,
                path: format!("media/{media}.png"),
                original_name: "test.png".into(),
                kind: crate::domain::model::MediaKind::Photo,
                width: 100,
                height: 100,
                duration_ms: None,
            },
            "test".into(),
            100,
            media_quality::Encoded {
                bytes: vec![1; 25],
                width: 50,
                height: 50,
                source_size: (100, 100),
                preview: None,
            },
            None,
        ));
        let _ = shell.update_optimization(Event::Scanned(id, Ok(Arc::new(scan))));
        assert!(shell.optimization.as_ref().unwrap().stamp.is_some());
        assert!(shell.nav.dialog.is_none());
        // The exchange panel can open during the check stamp. It lives above
        // navigation dialogs, so a forecast underneath would steal keyboard focus.
        let _ = shell.exchange_update(exchange::Action::Open(false));
        assert!(shell.exchange.is_some());
        let _ = shell.update_optimization(Event::StampDone(id, true));
        let _ = shell.update_optimization(Event::Pulse);
        assert!(shell.nav.dialog.is_none());
        assert!(!shell.needs_optimization_pulse());
        shell.exchange = None;
        assert!(shell.needs_optimization_pulse());
        let _ = shell.update_optimization(Event::Pulse);
        assert_eq!(shell.nav.dialog, Some(Dialog::QualityForecast));
        assert!(!shell.needs_optimization_pulse());
        let _ = shell.update_quality(quality::Action::ConfigureRun);
        let _ = shell.update_quality(quality::Action::Choose(Mode::Original));
        let _ = shell.update_optimization(Event::Pulse);
        assert_eq!(shell.nav.dialog, Some(Dialog::QualityReview));
        assert_eq!(shell.quality.mode_for(media), Mode::Original);
        let _ = shell.update_quality(quality::Action::Back);
        let _ = shell.update_quality(quality::Action::Back);
        assert!(!shell.startup_optimization_running());
    }

    #[test]
    fn cover_publication_waits_for_audit_exit_without_polling() {
        use cinema::journal::Command::{Audit, Close};
        let settings = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
        let mut shell = Shell::with_demo(false);
        shell.system_reduce = false;
        let mut run = Run::new(session.path.clone());
        run.phase = Phase::Ready(
            Item::Title(Uuid::new_v4()),
            Instant::now(),
            Arc::new(Prepared::Unchanged),
        );
        shell.optimization = Some(run);
        shell.loader.state = LoadState::Ready(session);
        let _ = shell.update(Message::Cinema(cinema::Action::Journal(Audit)));
        let close = Message::Cinema(cinema::Action::Journal(Close));
        let _ = shell.update(Message::Animate(Box::new(close), false));
        let end = shell.pending_motion.as_ref().unwrap().end;
        assert!(!shell.needs_optimization_pulse());
        let _ = shell.advance_optimization();
        assert!(!shell.cinema.saving);
        let _ = shell.update(Message::Tick(end));
        assert!(!shell.cinema_present());
        assert!(shell.needs_optimization_pulse());
    }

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
        assert!(shell.startup_optimization_running());
        assert!(!shell.needs_optimization_pulse());
        let id = shell.optimization.as_ref().unwrap().id;
        let _ = shell.update_optimization(Event::Prepared(id, Ok(Arc::new(Prepared::Unchanged))));
        assert!(!shell.startup_optimization_running());
        assert_eq!(shell.optimization.as_ref().unwrap().queue, [third]);
    }

    #[test]
    fn empty_queue_reports_completion_once_with_or_without_motion() {
        let settings = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
        let path = session.path.clone();
        let mut shell = Shell::with_demo(false);
        shell.loader.state = LoadState::Ready(session);
        shell.window_focused = true;
        shell.system_reduce = false;
        for (reduce, reviewed) in [(true, false), (false, false), (false, true)] {
            shell.reduce = reduce;
            shell.activity_notice = None;
            let mut run = Run::new(path.clone());
            run.phase = Phase::Planning;
            run.checked = reviewed;
            let id = run.id;
            let plan =
                queued_optimization::plan(&path, Vec::new(), &Cinema::default(), &run.cancelled)
                    .unwrap();
            shell.optimization = Some(run);
            let _ = shell.update_optimization(Event::Planned(id, Ok(Arc::new(plan))));
            if !reduce && !reviewed {
                assert!(shell.optimization.as_ref().unwrap().stamp.is_some());
                let _ = shell.update_optimization(Event::StampDone(Uuid::new_v4(), true));
                let _ = shell.update_optimization(Event::StampDone(id, false));
                let _ = shell.update_optimization(Event::Pulse);
                assert!(shell.startup_optimization_running());
                let _ = shell.update_optimization(Event::StampDone(id, true));
                assert!(shell.activity_notice.is_none());
            } else {
                assert_eq!(
                    shell.activity_notice.as_ref().map(|n| n.0.as_str()),
                    Some(labels::OPTIMIZATSIYA_ZAVERSHENA_FAYLY_UZHE_PROVERENY)
                );
            }
            assert!(!shell.startup_optimization_running());
            shell.activity_notice = None;
            let _ = shell.update_optimization(Event::StampDone(id, true));
            let _ = shell.update_optimization(Event::Pulse);
            assert!(shell.activity_notice.is_none());
        }
    }

    #[test]
    fn switching_libraries_detaches_cancelled_run_and_ignores_late_result() {
        let settings = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
        let run = Run::new(session.path.clone());
        let id = run.id;
        let cancelled = run.cancelled.clone();
        let mut shell = Shell::with_demo(false);
        shell.loader.state = LoadState::Ready(session);
        shell.optimization = Some(run);
        shell.stop_old_optimization(settings.path());
        assert!(cancelled.load(Ordering::Relaxed));
        assert!(shell.optimization.is_none());
        let _ = shell.run_optimization();
        assert!(shell.startup_optimization_running());
        let _ = shell.update_optimization(Event::Scanned(id, Err("old".into())));
        let run = shell.optimization.as_ref().unwrap();
        assert_ne!(run.id, id);
        assert!(matches!(run.phase, Phase::Checking));
        assert!(run.first_error.is_none());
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
        shell.optimization.as_mut().unwrap().stamp =
            Some((false, Instant::now() - Duration::from_millis(480)));
        super::super::visual_tests::render(&shell, "optimization-stamp-light");
        shell.light_theme = false;
        let run = shell.optimization.as_mut().unwrap();
        run.stamp = None;
        run.collapsed = true;
        super::super::visual_tests::render(&shell, "optimization-folded");
        shell.optimization.as_mut().unwrap().stamp = Some((true, Instant::now()));
        super::super::visual_tests::render(&shell, "optimization-stamp-folded");
    }
}
