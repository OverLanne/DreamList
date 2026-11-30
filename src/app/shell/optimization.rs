use super::*;
use crate::storage::{
    cinema::Cinema,
    queued_optimization::{self, Item, Plan, Prepared},
};
use crate::ui::labels;
use iced::widget::column;
use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub enum Event {
    Planned(Uuid, Result<Arc<Plan>, String>),
    Prepared(Uuid, Result<Arc<Prepared>, String>),
    Applied(Uuid, Result<Box<Applied>, String>),
    Pulse,
    Cancel,
}

#[derive(Debug, Clone)]
pub struct Applied {
    cinema: Option<Cinema>,
    manifest: Option<crate::domain::model::CardManifest>,
    warning: Option<String>,
}

enum Phase {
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
    cache: Option<Arc<Plan>>,
    queue: VecDeque<Item>,
    excluded: HashSet<Item>,
    total: usize,
    completed: usize,
    skipped: usize,
    seconds_per_item: Option<f64>,
    first_error: Option<String>,
    refresh_covers: bool,
}

impl Run {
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
        let id = Uuid::new_v4();
        let path = session.path.clone();
        self.stop_old_optimization(&path);
        let notes = self
            .cards
            .iter()
            .rev()
            .map(|card| card.manifest.id)
            .collect();
        let cinema = self.cinema.optimization_snapshot();
        let cancelled = Arc::new(AtomicBool::new(false));
        self.optimization = Some(Run {
            id,
            path: path.clone(),
            phase: Phase::Planning,
            cancelled: cancelled.clone(),
            cache: None,
            queue: VecDeque::new(),
            excluded: HashSet::new(),
            total: 0,
            completed: 0,
            skipped: 0,
            seconds_per_item: None,
            first_error: None,
            refresh_covers: false,
        });
        super::super::worker::run(
            move || {
                queued_optimization::plan(&path, notes, &cinema, &cancelled)
                    .map(Arc::new)
                    .map_err(|error| error.to_string())
            },
            move |result| Message::Optimization(Event::Planned(id, result)),
        )
    }

    /// Claim the card for the user for the rest of this run.
    pub(super) fn reserve_optimization_item(&mut self, item: Item) -> bool {
        if !self.startup_optimization_running() {
            return true;
        }
        let run = self.optimization.as_mut().unwrap();
        if run.active().is_some_and(|(current, _)| current == item) {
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
        let Some(run) = &mut self.optimization else {
            return Task::none();
        };
        match event {
            Event::Cancel => run.cancelled.store(true, Ordering::Relaxed),
            Event::Pulse => {}
            Event::Planned(id, result) if run.id == id && matches!(run.phase, Phase::Planning) => {
                run.phase = Phase::Idle;
                match result {
                    Ok(plan) => {
                        run.total = plan.items.len();
                        run.queue.extend(
                            plan.items
                                .iter()
                                .copied()
                                .filter(|item| !run.excluded.contains(item)),
                        );
                        run.skipped = run.total - run.queue.len();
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
        self.advance_optimization()
    }

    fn advance_optimization(&mut self) -> Task<Message> {
        let Some(run) = &mut self.optimization else {
            return Task::none();
        };
        if matches!(
            run.phase,
            Phase::Finished | Phase::Planning | Phase::Preparing(..) | Phase::Applying(..)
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
            return Task::batch([covers, storage]);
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
            run.refresh_covers |= matches!(prepared.as_ref(), Prepared::Note { previews, .. } if !previews.is_empty());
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
                    Ok(Box::new(Applied {
                        cinema,
                        manifest,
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
        let planning = matches!(run.phase, Phase::Planning);
        let percent = (processed.saturating_mul(100) / run.total.max(1)).min(100);
        let detail = if cancelled {
            labels::OSTANAVLIVAEM.into()
        } else if planning {
            labels::PROVERYAEM_BIBLIOTEKU.into()
        } else {
            format!("{processed} / {}", run.total)
        };
        let eta = (!planning && !cancelled)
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
        Some(
            container(
                column![
                    row![
                        text(labels::OPTIMIZATSIYA_V_FONE).size(14).width(Fill),
                        self.accessible_control(
                            "cancel-optimization".into(),
                            labels::OTMENIT_OPTIMIZATSIYU,
                            !cancelled,
                            Message::Optimization(Event::Cancel),
                            framed_icon(
                                labels::OTMENIT_OPTIMIZATSIYU,
                                Icon::Close,
                                (!cancelled).then_some(Message::Optimization(Event::Cancel)),
                                false
                            ),
                        ),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                    row![
                        column![
                            text(if planning {
                                "—".into()
                            } else {
                                format!("{percent}%")
                            })
                            .size(26),
                            text(detail).size(12).color(tokens::muted(self.light_theme)),
                        ]
                        .width(Fill)
                        .spacing(2),
                        eta.map(|eta| container(text(format!("≈ {eta}")).size(12))
                            .padding([4, 8])
                            .style(tokens::chip_surface)),
                    ]
                    .align_y(iced::Alignment::Center)
                    .spacing(8),
                    iced::widget::progress_bar(0.0..=run.total.max(1) as f32, processed as f32)
                        .girth(4),
                ]
                .spacing(7),
            )
            .width(290)
            .padding([8, 12])
            .style(tokens::panel)
            .into(),
        )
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
        shell.optimization = Some(Run {
            id: Uuid::new_v4(),
            path,
            phase: Phase::Preparing(first, Instant::now()),
            cancelled: Arc::new(AtomicBool::new(false)),
            cache: None,
            queue: VecDeque::from([second, third]),
            excluded: HashSet::new(),
            total: 3,
            completed: 0,
            skipped: 0,
            seconds_per_item: None,
            first_error: None,
            refresh_covers: false,
        });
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
}
