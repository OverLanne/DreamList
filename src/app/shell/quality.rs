use super::*;
use crate::storage::media_quality::{Candidate, Mode};
use iced::widget::{column, rule, scrollable};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ConfigureImport,
    HideImport,
    ConfigureRun,
    Start,
    Apply,
    Preview,
    Back,
    Select(usize),
    Choose(Mode),
    Shield(MediaId),
}

#[derive(Default)]
pub(super) struct State {
    pub(super) returning: Option<Dialog>,
    pub(super) upload_notice: bool,
    pub(super) files: Vec<Candidate>,
    pub(super) index: usize,
    pub(super) choices: HashMap<MediaId, Mode>,
    pub(super) in_run: bool,
    reviewed: HashSet<MediaId>,
    pub(super) opening: bool,
    copies: Arc<std::sync::OnceLock<tempfile::TempDir>>,
}

impl State {
    pub(super) fn mode_for(&self, id: MediaId) -> Mode {
        self.choices.get(&id).copied().unwrap_or(Mode::Compact)
    }

    pub(super) fn summary(&self) -> String {
        let mut reviewed = 0;
        let mut original = 0;
        for file in &self.files {
            let id = file.media.id;
            reviewed += usize::from(self.reviewed.contains(&id));
            original += usize::from(self.mode_for(id) == Mode::Original);
        }
        format!(
            "{} {reviewed} {} {} · {original} {}",
            labels::QUALITY_REVIEWED,
            labels::QUALITY_OUT_OF,
            self.files.len(),
            labels::QUALITY_WITHOUT_LOSS,
        )
    }
}
const RAIL: &str = "attachment-quality-rail";
const THUMB: f32 = 62.;
const GAP: f32 = 7.;

impl Shell {
    pub(super) fn show_quality_forecast(&mut self) {
        self.quality.returning = self.nav.dialog;
        self.quality.files = self.pending_quality_files().unwrap_or_default();
        self.quality.index = 0;
        self.quality.choices.clear();
        self.quality.reviewed.clear();
        self.quality.in_run = true;
        self.nav.dialog = Some(Dialog::QualityForecast);
    }

    pub(super) fn quality_targets(&self) -> Vec<Focus> {
        let controls = if self.nav.dialog == Some(Dialog::QualityForecast) {
            vec![Action::ConfigureRun, Action::Start, Action::Back]
        } else {
            let mut targets: Vec<_> = (0..self.quality.files.len()).map(Action::Select).collect();
            if !self.quality.opening {
                targets.push(Action::Preview);
            }
            targets.extend([
                Action::Choose(Mode::Compact),
                Action::Choose(Mode::Original),
                Action::Back,
                Action::Apply,
            ]);
            targets
        };
        controls.into_iter().map(Focus::Quality).collect()
    }

    pub(super) fn update_quality(&mut self, action: Action) -> Task<Message> {
        if self.nav.saving {
            return Task::none();
        }
        let dialog = self.nav.dialog;
        match action {
            Action::Preview if dialog == Some(Dialog::QualityReview) && !self.quality.opening => {
                let Some(file) = self.quality.files.get(self.quality.index).cloned() else {
                    return Task::none();
                };
                let LoadState::Ready(session) = &self.loader.state else {
                    return Task::none();
                };
                let root = session.path.clone();
                let staged = match self.media.payloads.get(&file.media.id) {
                    Some(crate::storage::card::MediaPayload::File { source, .. }) => {
                        Some(source.clone())
                    }
                    _ => None,
                };
                // Closing or saving the editor releases its import jobs. Hold the
                // selected staging directory until the worker has read the snapshot.
                let import = staged.as_ref().and_then(|source| {
                    self.media
                        .jobs
                        .iter()
                        .find(|job| job.prepared().iter().any(|item| &item.path == source))
                        .cloned()
                });
                self.quality.opening = true;
                let copies = self.quality.copies.clone();
                return super::super::worker::run(
                    move || {
                        if copies.get().is_none() {
                            let dir = tempfile::Builder::new()
                                .prefix("DreamList-Preview-")
                                .tempdir()
                                .map_err(|e| e.to_string())?;
                            let _ = copies.set(dir);
                        }
                        let dir = copies.get().ok_or("Не удалось создать папку просмотра")?;
                        let path = file
                            .preview_copy(&root, staged.as_deref(), dir.path())
                            .map_err(|e| format!("Не удалось открыть изображение. {e}"))?;
                        drop(import);
                        let mut command = std::process::Command::new("/usr/bin/open");
                        command.args(["-b", "com.apple.Preview"]).arg(path);
                        launch_preview(&mut command, std::time::Duration::from_secs(20))
                    },
                    Message::QualityOpened,
                );
            }
            Action::HideImport => self.quality.upload_notice = false,
            Action::ConfigureImport
                if dialog.is_none() && self.editing && !self.media.candidates.is_empty() =>
            {
                self.quality.upload_notice = false;
                self.quality.in_run = false;
                self.quality.files.clone_from(&self.media.candidates);
                self.quality.choices = self
                    .media
                    .quality
                    .iter()
                    .map(|(&id, d)| (id, d.mode))
                    .collect();
                self.quality
                    .reviewed
                    .clone_from(&self.media.quality_reviewed);
                self.quality.index = 0;
                self.nav.dialog = Some(Dialog::QualityReview);
            }
            Action::ConfigureRun if dialog == Some(Dialog::QualityForecast) => {
                self.quality.index = 0;
                self.nav.dialog = Some(Dialog::QualityReview);
            }
            Action::Start if dialog == Some(Dialog::QualityForecast) => {
                let choices = self
                    .quality
                    .files
                    .iter()
                    .map(|file| (file.media.id, Mode::Compact))
                    .collect();
                self.nav.dialog = self.quality.returning.take();
                self.quality.files.clear();
                return self.confirm_optimization_quality(choices);
            }
            Action::Select(index)
                if dialog == Some(Dialog::QualityReview) && index < self.quality.files.len() =>
            {
                self.quality.index = index;
                self.focus = Some(Focus::Quality(Action::Select(index)));
                return self.quality_scroll_to(index);
            }
            Action::Choose(mode @ (Mode::Compact | Mode::Original))
                if dialog == Some(Dialog::QualityReview) =>
            {
                if let Some(file) = self.quality.files.get(self.quality.index) {
                    self.quality.choices.insert(file.media.id, mode);
                    self.quality.reviewed.insert(file.media.id);
                    self.focus = Some(Focus::Quality(action));
                }
            }
            Action::Apply if dialog == Some(Dialog::QualityReview) => {
                if self.quality.in_run {
                    let choices = self
                        .quality
                        .files
                        .iter()
                        .map(|file| (file.media.id, self.quality.mode_for(file.media.id)))
                        .collect();
                    self.nav.dialog = self.quality.returning.take();
                    self.quality.files.clear();
                    return self.confirm_optimization_quality(choices);
                }
                for (id, mode) in self.quality.choices.drain() {
                    if let Some(decision) = self.media.quality.get_mut(&id) {
                        self.media.quality_dirty |= decision.mode != mode;
                        decision.mode = mode;
                    }
                }
                self.media
                    .quality_reviewed
                    .extend(self.quality.reviewed.drain());
                self.quality.files.clear();
                self.nav.dialog = None;
                self.update_dirty();
            }
            Action::Back if dialog == Some(Dialog::QualityReview) => {
                if self.quality.in_run {
                    self.quality.choices.clear();
                    self.quality.reviewed.clear();
                    self.nav.dialog = Some(Dialog::QualityForecast);
                } else {
                    self.nav.dialog = None;
                    self.quality.files.clear();
                }
            }
            Action::Back if dialog == Some(Dialog::QualityForecast) => {
                self.nav.dialog = self.quality.returning.take();
                self.quality.files.clear();
                return self.update_optimization(optimization::Event::Cancel);
            }
            Action::Shield(id) if dialog.is_none() && self.media_section_open() => {
                if !self.editing {
                    return Task::done(Message::EditForMedia(Box::new(Message::Quality(action))));
                }
                if let Some(decision) = self.media.quality.get_mut(&id) {
                    decision.mode = match decision.mode {
                        Mode::Compact => Mode::Original,
                        Mode::Original => Mode::Compact,
                        _ => return Task::none(),
                    };
                    self.media.quality_dirty = true;
                    self.media.quality_reviewed.insert(id);
                    self.update_dirty();
                }
            }
            _ => {}
        }
        Task::none()
    }

    pub(super) fn quality_scroll_to(&self, index: usize) -> Task<Message> {
        let center = index as f32 * (THUMB + GAP) + THUMB / 2.;
        iced::widget::operation::scroll_to(
            RAIL,
            scrollable::AbsoluteOffset {
                x: 0.,
                y: (center - self.quality_height() / 2.).max(0.),
            },
        )
    }
    fn quality_height(&self) -> f32 {
        (self.size.height - 204.).clamp(272., 348.)
    }
    fn quality_width(&self) -> f32 {
        (self.size.width - 48.).min(720.)
    }

    pub(super) fn quality_shield(&self, id: MediaId) -> Option<Element<'_, Message>> {
        let mode = self.media.quality.get(&id)?.mode;
        if !matches!(mode, Mode::Original | Mode::Compact) {
            return None;
        }
        let protected = mode == Mode::Original;
        let action = Action::Shield(id);
        let label = labels::QUALITY_ORIGINAL_BUTTON;
        let focused = self.keyboard_focus && self.focus == Some(Focus::Quality(action));
        let control = button(
            row![
                Icon::Shield
                    .view()
                    .width(16)
                    .height(16)
                    .style(move |theme, _| iced::widget::svg::Style {
                        color: protected.then_some(theme.palette().primary)
                    }),
                text(label).size(13)
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        )
        .padding([7, 9])
        .on_press_maybe((!self.nav.saving).then_some(Message::Quality(action)))
        .style(move |theme, status| quality_button(theme, status, protected, focused));
        Some(
            row![
                text(labels::QUALITY_FILE)
                    .size(12)
                    .color(tokens::muted(self.light_theme))
                    .width(Fill),
                self.accessible_control(
                    format!("quality-shield:{id}"),
                    label,
                    !self.nav.saving,
                    Message::Quality(action),
                    control
                ),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center)
            .into(),
        )
    }

    pub(super) fn quality_import_toast(&self) -> Option<Element<'_, Message>> {
        if !self.quality.upload_notice || !self.editing || self.nav.dialog.is_some() {
            return None;
        }
        let eligible: Vec<_> = self
            .media
            .candidates
            .iter()
            .filter(|file| {
                self.media
                    .quality
                    .get(&file.media.id)
                    .is_some_and(|decision| decision.mode == Mode::Compact)
            })
            .collect();
        if eligible.is_empty() {
            return None;
        }
        let mut names = eligible
            .iter()
            .take(2)
            .map(|file| quality_filename(&file.media.original_name, 16))
            .collect::<Vec<_>>()
            .join(", ");
        if eligible.len() > 2 {
            names += &format!(" {} {}", labels::QUALITY_MORE, eligible.len() - 2);
        }
        let amber = if self.light_theme {
            iced::Color::from_rgb8(114, 70, 31)
        } else {
            iced::Color::from_rgb8(237, 194, 138)
        };
        let heading = row![
            text(labels::QUALITY_IMPORT_LOSSY)
                .size(14)
                .color(amber)
                .width(Fill),
            framed_icon(
                labels::ZAKRYT,
                Icon::Close,
                Some(Message::Quality(Action::HideImport)),
                false
            ),
        ]
        .align_y(iced::Alignment::Center);
        Some(
            container(
                column![
                    heading,
                    row![
                        text(names)
                            .width(Fill)
                            .size(13)
                            .color(tokens::muted(self.light_theme)),
                        self.action(
                            labels::QUALITY_CONFIGURE,
                            Focus::Quality(Action::ConfigureImport),
                            Message::Quality(Action::ConfigureImport),
                            true
                        ),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                ]
                .spacing(6),
            )
            .padding([9, 12])
            .width(326)
            .style(tokens::panel)
            .into(),
        )
    }

    pub(super) fn quality_dialog(&self) -> Element<'_, Message> {
        let forecast = self.nav.dialog == Some(Dialog::QualityForecast);
        let muted = tokens::muted(self.light_theme);
        let accent = tokens::accent(self.light_theme);
        let heading = row![
            text(if forecast {
                "Проверка завершена"
            } else {
                "Настройка изображений"
            })
            .size(19)
            .width(Fill),
            self.accessible_control(
                "quality-action:Back".into(),
                labels::ZAKRYT,
                true,
                Message::Quality(Action::Back),
                framed_icon(
                    labels::ZAKRYT,
                    Icon::Close,
                    Some(Message::Quality(Action::Back)),
                    self.keyboard_focus && self.focus == Some(Focus::Quality(Action::Back))
                )
            )
        ]
        .align_y(iced::Alignment::Center);
        let control = |action: Action,
                       label: &'static str,
                       content: Element<'static, Message>,
                       primary: bool| {
            let enabled = !self.nav.saving
                && !self.cinema.saving
                && (action != Action::Preview || !self.quality.opening);
            let focused = self.keyboard_focus && self.focus == Some(Focus::Quality(action));
            let message = Message::Quality(action);
            let button = button(content)
                .padding([8, 12])
                .on_press_maybe(enabled.then_some(message.clone()))
                .style(move |t: &iced::Theme, s| {
                    let mut style = tokens::neutral_control(t, s, focused);
                    if primary {
                        style.background = Some(tokens::action_fill(t, s).into());
                        style.text_color = tokens::on_action(t);
                        if focused {
                            style.border.color = style.text_color;
                        }
                    } else if !focused {
                        style.border = tokens::panel(t).border;
                    }
                    style
                });
            self.accessible_control(
                format!("quality-action:{action:?}"),
                label,
                enabled,
                message,
                button,
            )
        };
        let body: Element<'_, Message> = if forecast {
            let before: u64 = self.quality.files.iter().map(|f| f.before).sum();
            let after: u64 = self.quality.files.iter().map(|f| f.after).sum();
            let saved = before.saturating_sub(after);
            let fraction = saved as f32 / before.max(1) as f32;
            let ring = motion(
                MotionFx::Ring(fraction, accent, muted),
                container(
                    text(format!("{}%", (fraction * 100.).round() as u32))
                        .color(accent)
                        .size(19),
                )
                .center(84),
            );
            let warning = confirm::accent(self.light_theme, Tone::Warning);
            let size_row = |title: &'static str, value: String| {
                row![
                    text(title).size(14).color(muted).width(Fill),
                    text(value).size(15)
                ]
                .align_y(iced::Alignment::Center)
            };
            column![
                heading,
                container(
                    row![
                        ring,
                        column![
                            text("Можно освободить").size(13).color(muted),
                            text(format!("≈ {}", storage_manager::size_text(saved)))
                                .size(25)
                                .color(accent),
                            text(quality_found(self.quality.files.len())).size(13)
                        ]
                        .spacing(4)
                    ]
                    .spacing(20)
                    .align_y(iced::Alignment::Center)
                )
                .padding(14)
                .width(Fill)
                .style(tokens::card_frame),
                size_row(labels::QUALITY_BEFORE, storage_manager::size_text(before)),
                size_row(
                    labels::QUALITY_AFTER,
                    format!("≈ {}", storage_manager::size_text(after))
                ),
                container(
                    row![
                        Icon::Warning
                            .view()
                            .width(17)
                            .height(17)
                            .style(move |_, _| iced::widget::svg::Style {
                                color: Some(warning)
                            }),
                        text(labels::QUALITY_LOSS_WARNING).size(13).color(warning)
                    ]
                    .spacing(9)
                )
                .padding([10, 12])
                .width(Fill)
                .style(move |_| container::Style {
                    background: Some(warning.scale_alpha(0.11).into()),
                    border: iced::border::rounded(8),
                    ..Default::default()
                }),
                row![
                    iced::widget::Space::new().width(Fill),
                    control(
                        Action::ConfigureRun,
                        labels::QUALITY_CONFIGURE,
                        row![
                            Icon::Settings.view().width(16).height(16),
                            text(labels::QUALITY_CONFIGURE).size(14)
                        ]
                        .spacing(7)
                        .align_y(iced::Alignment::Center)
                        .into(),
                        false
                    ),
                    control(
                        Action::Start,
                        labels::QUALITY_COMPRESS,
                        text(labels::QUALITY_COMPRESS).size(14).into(),
                        true
                    )
                ]
                .spacing(8)
            ]
            .spacing(14)
            .into()
        } else if let Some(file) = self.quality.files.get(self.quality.index) {
            let index = self.quality.index;
            let selection = self.quality.mode_for(file.media.id);
            let mut thumbs = column![].spacing(GAP);
            for (i, candidate) in self.quality.files.iter().enumerate() {
                let action = Action::Select(i);
                let active = i == index;
                let focused = self.keyboard_focus && self.focus == Some(Focus::Quality(action));
                let original = self.quality.mode_for(candidate.media.id) == Mode::Original;
                let status = if original {
                    "Без потерь"
                } else {
                    labels::QUALITY_MODE_COMPACT
                };
                let tile = button(
                    row![
                        self.quality_image(candidate, 54., 44., iced::ContentFit::Cover),
                        column![
                            container(
                                text(quality_filename(&candidate.media.original_name, 22))
                                    .size(13)
                                    .wrapping(iced::widget::text::Wrapping::None)
                            )
                            .height(19)
                            .width(Fill)
                            .clip(true),
                            text(status).size(12).color(muted)
                        ]
                        .width(Fill)
                        .spacing(3),
                        (original || active).then(|| if original {
                            Icon::Shield
                        } else {
                            Icon::Next
                        }
                        .view()
                        .width(16)
                        .height(16))
                    ]
                    .spacing(10)
                    .align_y(iced::Alignment::Center),
                )
                .width(Fill)
                .height(THUMB)
                .padding(8)
                .on_press(Message::Quality(action))
                .style(move |t, s| quality_button(t, s, active, focused));
                thumbs = thumbs.push(self.accessible_control(
                    format!("quality-item:{i}"),
                    &format!("{} · {status}", candidate.media.original_name),
                    true,
                    Message::Quality(action),
                    tile,
                ));
            }
            let height = self.quality_height();
            let rail = super::scrollable(thumbs)
                .id(RAIL)
                .width(Fill)
                .height(height)
                .direction(scrollable::Direction::Vertical(scrollbar().spacing(6)));
            let choice = |mode, title: &'static str, detail: String| {
                let action = Action::Choose(mode);
                let active = mode == selection;
                let focused = self.keyboard_focus && self.focus == Some(Focus::Quality(action));
                let b = button(
                    row![
                        (if active {
                            Icon::RadioOn
                        } else {
                            Icon::RadioOff
                        })
                        .tinted(
                            17.,
                            if active {
                                tokens::accent(self.light_theme)
                            } else {
                                muted
                            }
                        ),
                        column![text(title).size(14), text(detail).size(12).color(muted)]
                            .spacing(2)
                    ]
                    .spacing(9)
                    .align_y(iced::Alignment::Center),
                )
                .padding([7, 10])
                .width(Fill)
                .height(58)
                .on_press(Message::Quality(action))
                .style(move |t, s| quality_button(t, s, active, focused));
                self.accessible_control(
                    format!("quality-mode:{mode:?}"),
                    title,
                    true,
                    Message::Quality(action),
                    b,
                )
            };
            let view = "Открыть в «Просмотре»";
            let preview = button(self.quality_image(
                file,
                (self.quality_width() - 52.) / 2.,
                height - 198.,
                iced::ContentFit::Contain,
            ))
            .padding(0)
            .on_press_maybe((!self.quality.opening).then_some(Message::Quality(Action::Preview)))
            .style(|t, s| tokens::control(t, s, false, false));
            let panel = column![
                crate::ui::tooltip::hint(preview, view, iced::widget::tooltip::Position::Top),
                crate::ui::tooltip::hint(
                    container(
                        text(quality_filename(&file.media.original_name, 34))
                            .size(14)
                            .wrapping(iced::widget::text::Wrapping::None)
                    )
                    .height(19)
                    .width(Fill)
                    .clip(true),
                    &file.media.original_name,
                    iced::widget::tooltip::Position::Top
                ),
                text(format!(
                    "{} × {} · {}",
                    file.media.width,
                    file.media.height,
                    storage_manager::size_text(file.before)
                ))
                .size(12)
                .color(muted),
                choice(
                    Mode::Compact,
                    labels::QUALITY_COMPRESS,
                    format!(
                        "{} × {} · ≈ {}",
                        file.dimensions.0,
                        file.dimensions.1,
                        storage_manager::size_text(file.after)
                    )
                ),
                choice(
                    Mode::Original,
                    "Без потерь",
                    "Исходное разрешение и качество".to_owned()
                )
            ]
            .spacing(8)
            .width(Fill);
            let apply = if self.quality.in_run {
                labels::QUALITY_APPLY_AND_START
            } else {
                labels::PRIMENIT
            };
            column![
                heading,
                row![rail, panel].spacing(16),
                rule::horizontal(1),
                row![
                    text(self.quality.summary())
                        .width(Fill)
                        .size(12)
                        .color(muted),
                    control(
                        Action::Preview,
                        view,
                        row![
                            Icon::Eye.view().width(16).height(16),
                            text("Просмотр").size(13)
                        ]
                        .spacing(6)
                        .align_y(iced::Alignment::Center)
                        .into(),
                        false
                    ),
                    control(Action::Apply, apply, text(apply).size(14).into(), true)
                ]
                .spacing(9)
                .align_y(iced::Alignment::Center)
            ]
            .spacing(13)
            .into()
        } else {
            iced::widget::Space::new().into()
        };
        let width = if forecast {
            self.quality_width().min(454.)
        } else {
            self.quality_width()
        };
        self.backdrop_with(
            container(body)
                .width(width)
                .padding(18)
                .style(tokens::panel)
                .into(),
            Message::Noop,
        )
    }

    fn quality_image(
        &self,
        file: &Candidate,
        w: f32,
        h: f32,
        fit: iced::ContentFit,
    ) -> Element<'static, Message> {
        if let Some(preview) = &file.preview {
            crate::ui::poster::Poster {
                handle: preview.clone(),
                size: Size::new(w, h),
                fit,
                radius: 5.,
            }
            .into()
        } else {
            container(Icon::Attach.view().width(17).height(17))
                .center_x(w)
                .center_y(h)
                .style(tokens::card_frame)
                .into()
        }
    }
}

// The worker waits for the launcher, not the Preview application. A stalled
// launcher must not leave the review's Preview action permanently disabled.
fn launch_preview(
    command: &mut std::process::Command,
    timeout: std::time::Duration,
) -> Result<(), String> {
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return if status.success() {
                Ok(())
            } else {
                Err("Не удалось открыть файл в «Просмотре»".into())
            };
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err("«Просмотр» не ответил. Попробуйте открыть изображение ещё раз.".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

#[test]
fn stalled_preview_launcher_releases_review_controls() {
    let mut command = std::process::Command::new("/bin/sleep");
    command.arg("5");
    let error = launch_preview(&mut command, std::time::Duration::ZERO).unwrap_err();
    assert!(error.contains("не ответил"));
    let mut shell = Shell::with_demo(true);
    shell.nav.dialog = Some(Dialog::QualityReview);
    shell.quality.opening = true;
    let preview = Focus::Quality(Action::Preview);
    assert!(!shell.quality_targets().contains(&preview));
    let _ = shell.update(Message::QualityOpened(Err(error)));
    assert!(shell.quality_targets().contains(&preview));
}

// Retain the distinguishing suffix and extension without splitting emoji or accents.
fn quality_filename(name: &str, limit: usize) -> std::borrow::Cow<'_, str> {
    use unicode_segmentation::UnicodeSegmentation;
    if limit < 3 || name.len() <= limit || name.graphemes(true).nth(limit).is_none() {
        return name.into();
    }
    let tail = limit / 2;
    let start = name.grapheme_indices(true).nth(limit - tail - 1).unwrap().0;
    let end = name.grapheme_indices(true).nth_back(tail - 1).unwrap().0;
    format!("{}…{}", &name[..start], &name[end..]).into()
}

fn quality_button(
    theme: &iced::Theme,
    status: button::Status,
    active: bool,
    focused: bool,
) -> button::Style {
    let mut style = tokens::control(theme, status, active, focused);
    if active {
        let accent = tokens::accent(tokens::light(theme));
        style.border.color = accent;
        style.background = Some(
            tokens::selected_fill(theme, matches!(status, button::Status::Hovered), 0.13).into(),
        );
        style.text_color = accent;
    }
    style
}

fn quality_found(count: usize) -> String {
    let form = match (count % 10, count % 100) {
        (_, 11..=14) => labels::QUALITY_IMAGES_MANY,
        (1, _) => labels::QUALITY_IMAGES_ONE,
        (2..=4, _) => labels::QUALITY_IMAGES_FEW,
        _ => labels::QUALITY_IMAGES_MANY,
    };
    format!("{count} {form}")
}

#[test]
fn long_quality_filenames_keep_the_extension_and_graphemes() {
    assert_eq!(quality_filename("Фото.png", 16), "Фото.png");
    assert_eq!(
        quality_filename("👩‍💻-длинное-название-001.jpeg", 16),
        "👩‍💻-длинн…001.jpeg"
    );
}
