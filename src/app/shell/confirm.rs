use super::*;
use crate::ui::labels;
use iced::widget::column;

#[derive(Clone, Copy)]
pub(super) enum Tone {
    Neutral,
    Primary,
    Warning,
    Danger,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeChoice {
    #[default]
    Here,
    Copy,
    Other,
}

impl UpgradeChoice {
    pub(super) const ALL: [Self; 3] = [Self::Here, Self::Copy, Self::Other];
}

pub(super) fn accent(light: bool, tone: Tone) -> iced::Color {
    match (light, tone) {
        (true, Tone::Danger) => iced::Color::from_rgb8(151, 38, 55),
        (false, Tone::Danger) => iced::Color::from_rgb8(248, 161, 175),
        (true, Tone::Warning) => iced::Color::from_rgb8(115, 70, 29),
        (false, Tone::Warning) => iced::Color::from_rgb8(237, 194, 138),
        (_, Tone::Primary) => tokens::accent(light),
        (_, Tone::Neutral) => tokens::muted(light),
    }
}

pub(super) fn tint_action(
    theme: &iced::Theme,
    style: &mut button::Style,
    status: button::Status,
    color: iced::Color,
    focused: bool,
) {
    let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let fill = if tokens::light(theme) {
        if color == theme.palette().primary {
            tokens::selected_fill(theme, hover, 0.)
        } else {
            color.scale_alpha(if hover { 0.14 } else { 0.09 })
        }
    } else {
        color.scale_alpha(if hover { 0.26 } else { 0.16 })
    };
    style.background = Some(fill.into());
    style.text_color = color;
    if !focused {
        style.border.color = color.scale_alpha(0.38);
    }
}

impl Shell {
    pub(super) fn confirm_heading<'a>(
        &self,
        icon: Icon,
        title: impl Into<String>,
        subject: impl Into<String>,
        tone: Tone,
    ) -> Element<'a, Message> {
        let color = accent(self.light_theme, tone);
        let mut heading = column![text(title.into()).size(22)].spacing(4).width(Fill);
        let subject = subject.into();
        if !subject.is_empty() {
            heading = heading.push(
                text(subject)
                    .size(14)
                    .color(tokens::muted(self.light_theme)),
            );
        }
        row![
            container(
                icon.view()
                    .width(22)
                    .height(22)
                    .style(move |_, _| iced::widget::svg::Style { color: Some(color) })
            )
            .center(42)
            .style(move |_| container::Style {
                background: Some(color.scale_alpha(0.12).into()),
                border: iced::Border::default().rounded(9),
                ..Default::default()
            }),
            heading,
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center)
        .into()
    }

    pub(super) fn confirm_detail<'a>(&self, value: impl Into<String>) -> Element<'a, Message> {
        text(value.into())
            .size(14)
            .color(tokens::muted(self.light_theme))
            .into()
    }

    // Keep form controls fixed while validation changes. Long messages
    // can still wrap and grow in narrow windows.
    pub(super) fn validation_slot(&self, message: &str) -> Element<'static, Message> {
        if message.is_empty() {
            return iced::widget::Space::new().width(Fill).height(32).into();
        }
        let color = accent(self.light_theme, Tone::Danger);
        motion(
            MotionFx::Warning,
            container(
                row![
                    Icon::Warning
                        .view()
                        .width(16)
                        .height(16)
                        .style(move |_, _| iced::widget::svg::Style { color: Some(color) }),
                    text(message.to_owned()).color(color).size(13).width(Fill),
                    iced::widget::Space::new().height(18)
                ]
                .spacing(7)
                .align_y(iced::Alignment::Center),
            )
            .padding([7, 10])
            .width(Fill)
            .style(move |_| container::Style {
                background: Some(color.scale_alpha(0.10).into()),
                border: iced::border::rounded(10),
                ..Default::default()
            }),
        )
    }
    pub(super) fn confirm_warning<'a>(
        &self,
        value: impl Into<String>,
        tone: Tone,
    ) -> Element<'a, Message> {
        let color = accent(self.light_theme, tone);
        motion(
            MotionFx::Warning,
            container(
                row![
                    Icon::Warning
                        .view()
                        .width(16)
                        .height(16)
                        .style(move |_, _| iced::widget::svg::Style { color: Some(color) }),
                    text(value.into()).size(14).color(color).width(Fill)
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            )
            .padding([10, 12])
            .width(Fill)
            .style(move |_| container::Style {
                background: Some(color.scale_alpha(0.10).into()),
                border: iced::Border {
                    color: color.scale_alpha(0.28),
                    width: 1.,
                    radius: 8.into(),
                },
                ..Default::default()
            }),
        )
    }

    pub(super) fn confirm_action<'a>(
        &self,
        label: &str,
        focus: Focus,
        message: Message,
        tone: Tone,
    ) -> Element<'a, Message> {
        let color = accent(self.light_theme, tone);
        let enabled =
            matches!(&message, Message::Exchange(_)) || (!self.nav.saving && !self.cinema.saving);
        let focused = self.keyboard_focus && self.focus.as_ref() == Some(&focus);
        let control = button(container(text(label.to_owned()).size(14)).center_x(Fill))
            .width(Fill)
            .padding([9, 10])
            .on_press_maybe(enabled.then_some(message.clone()))
            .style(move |theme, status| {
                let mut style = tokens::neutral_control(theme, status, focused);
                if !matches!(tone, Tone::Neutral) {
                    tint_action(theme, &mut style, status, color, focused);
                }
                if !enabled {
                    style.text_color = style.text_color.scale_alpha(0.45);
                }
                style
            });
        self.accessible_control(
            format!("{focus:?}:{label}"),
            label,
            enabled,
            message,
            control,
        )
    }

    pub(super) fn confirm_panel<'a>(
        &self,
        mut body: iced::widget::Column<'a, Message>,
        actions: iced::widget::Row<'a, Message>,
        width: f32,
    ) -> Element<'a, Message> {
        body = body
            .push(iced::widget::rule::horizontal(1))
            .push(actions.spacing(10));
        container(scrollable(body.spacing(14)).height(iced::Length::Shrink))
            .width((self.size.width - 48.).min(width))
            .max_height(self.size.height - 48.)
            .padding(24)
            .style(tokens::panel)
            .into()
    }

    pub(super) fn confirm_upgrade<'a>(
        &self,
        mut body: iced::widget::Column<'a, Message>,
        labels: [&'static str; 3],
        proceed: &str,
    ) -> Element<'a, Message> {
        let enabled = !self.nav.saving && !self.cinema.saving;
        let mut options = column![].spacing(6);
        for (choice, label) in UpgradeChoice::ALL.into_iter().zip(labels) {
            let selected = self.upgrade_choice == choice;
            let focus = Focus::UpgradeOption(choice);
            let focused = self.keyboard_focus && self.focus.as_ref() == Some(&focus);
            let message = Message::SelectUpgrade(choice);
            let ring = container(
                container(iced::widget::Space::new())
                    .width(8)
                    .height(8)
                    .style(move |theme: &iced::Theme| container::Style {
                        background: selected.then_some(theme.palette().primary.into()),
                        border: iced::Border::default().rounded(8),
                        ..Default::default()
                    }),
            )
            .center(16)
            .style(move |theme: &iced::Theme| container::Style {
                border: iced::Border {
                    color: if selected {
                        theme.palette().primary
                    } else {
                        tokens::panel(theme).border.color
                    },
                    width: 1.5,
                    radius: 16.into(),
                },
                ..Default::default()
            });
            let control = button(
                row![
                    ring,
                    text(label)
                        .size(14)
                        .line_height(iced::widget::text::LineHeight::Absolute(iced::Pixels(18.)))
                ]
                .spacing(10)
                .align_y(iced::Alignment::Center),
            )
            .width(Fill)
            .padding([8, 10])
            .on_press_maybe(enabled.then_some(message.clone()))
            .style(move |theme, status| {
                let mut style = tokens::control(theme, status, selected, focused);
                if !focused {
                    style.border.color = tokens::panel(theme).border.color;
                }
                style
            });
            let accessible_label = if selected {
                labels::format_label!(FORMAT_VYBRANO[label])
            } else {
                label.into()
            };
            options = options.push(self.accessible_control(
                format!("{focus:?}"),
                &accessible_label,
                enabled,
                message,
                control,
            ));
        }
        body = body.push(options);
        self.confirm_panel(
            body,
            row![self.confirm_action(
                proceed,
                Focus::ConfirmSave,
                Message::ContinueUpgrade,
                Tone::Primary,
            )],
            448.,
        )
    }

    pub(super) fn confirm_cancel_icon(
        &self,
        label: &'static str,
        message: Message,
    ) -> Element<'static, Message> {
        let enabled = !self.nav.saving && !self.cinema.saving;
        let focused = self.keyboard_focus && self.focus == Some(Focus::Cancel);
        self.accessible_control(
            "confirmation-cancel-icon".into(),
            label,
            enabled,
            message.clone(),
            framed_icon(label, Icon::Close, enabled.then_some(message), focused),
        )
    }

    pub(super) fn confirm_leave<'a>(
        &self,
        subject: String,
        error: &str,
        actions: [Message; 3],
    ) -> Element<'a, Message> {
        let [cancel, discard, save] = actions;
        let close = self.confirm_cancel_icon(labels::OTMENA, cancel);
        let mut body = column![
            row![
                self.confirm_heading(
                    Icon::Save,
                    labels::SOKHRANIT_IZMENENIYA,
                    subject,
                    Tone::Primary
                ),
                close
            ]
            .spacing(10)
            .align_y(iced::Alignment::Start),
            self.confirm_detail(labels::SOKHRANITE_PRAVKI_PERED_VYKHODOM_IZ),
        ];
        if !error.is_empty() {
            body = body.push(self.confirm_warning(error, Tone::Danger));
        }
        self.confirm_panel(
            body,
            row![
                self.confirm_action(labels::NE_SOKHRANYAT, Focus::Discard, discard, Tone::Danger),
                self.confirm_action(labels::SOKHRANIT, Focus::ConfirmSave, save, Tone::Primary),
            ],
            500.,
        )
    }
}
