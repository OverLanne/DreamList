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
const THUMB: f32 = 108.;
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
            vec![Action::ConfigureRun, Action::Start]
        } else {
            let mut targets: Vec<_> = (0..self.quality.files.len()).map(Action::Select).collect();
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
                return self.quality_scroll();
            }
            Action::ConfigureRun if dialog == Some(Dialog::QualityForecast) => {
                self.quality.index = 0;
                self.nav.dialog = Some(Dialog::QualityReview);
                return self.quality_scroll();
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
                return self.quality_scroll();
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

    fn quality_scroll(&self) -> Task<Message> {
        let width = self.quality_width() - 40.;
        let center = self.quality.index as f32 * (THUMB + GAP) + THUMB / 2.;
        iced::widget::operation::scroll_to(
            RAIL,
            scrollable::AbsoluteOffset {
                x: (center - width / 2.).max(0.),
                y: 0.,
            },
        )
    }

    fn quality_width(&self) -> f32 {
        (self.size.width - 48.).min(604.)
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
            .map(|file| file.media.original_name.as_str())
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
        let body: Element<'_, Message> = if self.nav.dialog == Some(Dialog::QualityForecast) {
            let before: u64 = self.quality.files.iter().map(|file| file.before).sum();
            let after: u64 = self.quality.files.iter().map(|file| file.after).sum();
            let size_column = |label: &'static str, amount: String, color: Option<iced::Color>| {
                let mut volume = text(amount).size(22);
                if let Some(color) = color {
                    volume = volume.color(color);
                }
                column![text(label).size(12), volume]
                    .align_x(iced::Alignment::Center)
                    .width(Fill)
            };
            let sizes = row![
                size_column(
                    labels::QUALITY_BEFORE,
                    storage_manager::size_text(before),
                    None
                ),
                Icon::Next.view().width(17).height(17),
                size_column(
                    labels::QUALITY_AFTER,
                    format!("≈ {}", storage_manager::size_text(after)),
                    Some(tokens::accent(self.light_theme))
                ),
            ]
            .spacing(9)
            .align_y(iced::Alignment::Center);
            let warning = confirm::accent(self.light_theme, Tone::Warning);
            let forecast_action = |label: &'static str, action, primary| {
                let enabled = !self.nav.saving && !self.cinema.saving;
                let focused = self.keyboard_focus && self.focus == Some(Focus::Quality(action));
                let message = Message::Quality(action);
                let control = button(text(label).size(14))
                    .padding([7, 10])
                    .on_press_maybe(enabled.then_some(message.clone()))
                    .style(move |theme, status| {
                        if primary {
                            quality_button(theme, status, true, focused)
                        } else {
                            let mut style = tokens::neutral_control(theme, status, focused);
                            if matches!(status, button::Status::Active | button::Status::Disabled)
                                && !focused
                            {
                                style.border.color = tokens::panel(theme).border.color;
                            }
                            style
                        }
                    });
                self.accessible_control(
                    format!("quality-forecast:{action:?}"),
                    label,
                    enabled,
                    message,
                    control,
                )
            };
            column![
                self.confirm_heading(
                    Icon::Warning,
                    labels::QUALITY_FORECAST_TITLE,
                    "",
                    Tone::Warning
                ),
                text(quality_found(self.quality.files.len())).size(14),
                container(sizes)
                    .padding([10, 12])
                    .width(Fill)
                    .style(tokens::card_frame),
                container(text(labels::QUALITY_LOSS_WARNING).size(13).color(warning))
                    .width(Fill)
                    .padding([8, 10])
                    .style(move |_| container::Style {
                        background: Some(warning.scale_alpha(0.12).into()),
                        border: iced::Border {
                            color: warning.scale_alpha(0.32),
                            width: 1.,
                            radius: 8.into()
                        },
                        ..Default::default()
                    }),
                rule::horizontal(1),
                row![
                    iced::widget::Space::new().width(Fill),
                    forecast_action(labels::QUALITY_CONFIGURE, Action::ConfigureRun, false),
                    forecast_action(labels::QUALITY_COMPRESS, Action::Start, true),
                ]
                .spacing(8)
            ]
            .spacing(11)
            .into()
        } else if let Some(file) = self.quality.files.get(self.quality.index) {
            let index = self.quality.index;
            let selection = self.quality.mode_for(file.media.id);
            let count = self.quality.files.len();
            let mut thumbs = row![].spacing(GAP);
            for (i, candidate) in self.quality.files.iter().enumerate() {
                let action = Action::Select(i);
                let active = index == i;
                let focused = self.keyboard_focus && self.focus == Some(Focus::Quality(action));
                let status = if self.quality.mode_for(candidate.media.id) == Mode::Original {
                    labels::QUALITY_MODE_ORIGINAL
                } else {
                    labels::QUALITY_MODE_COMPACT
                };
                let caption = container(
                    text(&candidate.media.original_name)
                        .size(11)
                        .wrapping(iced::widget::text::Wrapping::None),
                )
                .height(16)
                .clip(true);
                let tile = button(
                    column![
                        self.quality_image(candidate, THUMB - 10., 44.),
                        caption,
                        text(status).color(tokens::muted(self.light_theme)).size(11),
                    ]
                    .spacing(3),
                )
                .padding(5)
                .width(THUMB)
                .on_press(Message::Quality(action))
                .style(move |theme, status| quality_button(theme, status, active, focused));
                thumbs = thumbs.push(self.accessible_control(
                    format!("quality-item:{i}"),
                    &candidate.media.original_name,
                    true,
                    Message::Quality(action),
                    tile,
                ));
            }
            let rail = super::scrollable(thumbs)
                .id(RAIL)
                .width(Fill)
                .direction(scrollable::Direction::Horizontal(scrollbar().spacing(6)));
            let selected = row![
                self.quality_image(file, 65., 47.),
                column![
                    text(labels::QUALITY_CURRENT)
                        .size(11)
                        .color(tokens::muted(self.light_theme)),
                    text(&file.media.original_name).size(15),
                    text(format!(
                        "{} × {} · {}",
                        file.media.width,
                        file.media.height,
                        storage_manager::size_text(file.before)
                    ))
                    .size(12)
                ]
                .spacing(3)
            ]
            .spacing(9)
            .align_y(iced::Alignment::Center);
            let choice = |mode, title: &'static str, detail: String| {
                let action = Action::Choose(mode);
                let active = selection == mode;
                let focused = self.keyboard_focus && self.focus == Some(Focus::Quality(action));
                let mark = if active { "◉" } else { "○" };
                let button = button(
                    row![
                        text(mark).size(17),
                        column![text(title).size(14), text(detail).size(12)].spacing(3)
                    ]
                    .spacing(9)
                    .align_y(iced::Alignment::Center),
                )
                .width(Fill)
                .height(62)
                .padding([8, 10])
                .on_press(Message::Quality(action))
                .style(move |theme, status| quality_button(theme, status, active, focused));
                self.accessible_control(
                    format!("quality-mode:{mode:?}"),
                    title,
                    true,
                    Message::Quality(action),
                    button,
                )
            };
            let navigate = |label: &'static str, index: Option<usize>| {
                let action = index.map(Action::Select);
                button(text(label).size(13))
                    .padding([7, 9])
                    .on_press_maybe(action.map(Message::Quality))
                    .style(move |theme, status| {
                        let mut style = tokens::control(theme, status, false, false);
                        if action.is_none() {
                            style.text_color = style.text_color.scale_alpha(0.55);
                        }
                        style
                    })
            };
            column![
                row![
                    text(labels::QUALITY_REVIEW_TITLE).size(19).width(Fill),
                    framed_icon(
                        labels::ZAKRYT,
                        Icon::Close,
                        Some(Message::Quality(Action::Back)),
                        false
                    )
                ]
                .align_y(iced::Alignment::Center)
                .spacing(10),
                rule::horizontal(1),
                rail,
                container(selected)
                    .padding([7, 9])
                    .width(Fill)
                    .style(move |theme| {
                        let mut style = tokens::card_frame(theme);
                        style.border.color = theme.palette().primary;
                        style.background = Some(theme.palette().primary.scale_alpha(0.10).into());
                        style
                    }),
                row![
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
                        labels::QUALITY_ORIGINAL,
                        labels::QUALITY_LOSSLESS.to_owned()
                    ),
                ]
                .spacing(8),
                rule::horizontal(1),
                row![
                    text(self.quality.summary())
                        .size(12)
                        .color(tokens::muted(self.light_theme))
                        .width(Fill),
                    navigate(labels::NAZAD, index.checked_sub(1)),
                    navigate(
                        labels::QUALITY_NEXT,
                        (index + 1 < count).then_some(index + 1)
                    ),
                    self.action(
                        if self.quality.in_run {
                            labels::QUALITY_APPLY_AND_START
                        } else {
                            labels::PRIMENIT
                        },
                        Focus::Quality(Action::Apply),
                        Message::Quality(Action::Apply),
                        true
                    )
                ]
                .spacing(7)
                .align_y(iced::Alignment::Center)
            ]
            .spacing(9)
            .into()
        } else {
            iced::widget::Space::new().into()
        };
        let width = if self.nav.dialog == Some(Dialog::QualityForecast) {
            self.quality_width().min(540.)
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

    fn quality_image(&self, file: &Candidate, w: f32, h: f32) -> Element<'static, Message> {
        if let Some(preview) = &file.preview {
            crate::ui::poster::Poster {
                handle: preview.clone(),
                size: Size::new(w, h),
                fit: iced::ContentFit::Cover,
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

fn quality_button(
    theme: &iced::Theme,
    status: button::Status,
    active: bool,
    focused: bool,
) -> button::Style {
    let mut style = tokens::control(theme, status, active, focused);
    if active {
        let accent = theme.palette().primary;
        style.border.color = accent;
        style.background = Some(accent.scale_alpha(0.13).into());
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
    format!(
        "{} {count} {form}. {}",
        labels::QUALITY_FOUND,
        labels::QUALITY_CHOOSE_MODE
    )
}
