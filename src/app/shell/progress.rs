use super::*;
use iced::widget::{Space, column, tooltip};

pub(super) struct Card<'a> {
    pub header: std::borrow::Cow<'a, str>,
    pub title: &'a str,
    pub detail: String,
    pub percent: Option<f32>,
    pub attention: bool,
}

impl Shell {
    pub(super) fn media_import_indicator(&self) -> Element<'_, Message> {
        let status = text(&self.import_status).size(12).width(Fill);
        if self.import_cancel.is_none() {
            return status.into();
        }
        let color = tokens::accent(self.light_theme);
        let indicator = if let Some(progress) = self.import_fraction {
            motion(
                MotionFx::Fill(progress, color),
                Space::new().width(60).height(4),
            )
        } else {
            motion(MotionFx::Waiting(color), Space::new().width(60).height(24))
        };
        row![container(indicator).center_y(24), status]
            .spacing(8)
            .align_y(iced::Alignment::Center)
            .into()
    }

    pub(super) fn progress_icon(
        &self,
        id: &str,
        icon: Icon,
        label: &str,
        message: Message,
        enabled: bool,
    ) -> Element<'static, Message> {
        let button = button(container(icon.view().width(16).height(16)).center(32))
            .padding(0)
            .style(|t, s| tokens::control(t, s, false, false))
            .on_press_maybe(enabled.then_some(message.clone()));
        tooltip(
            self.accessible_control(id.into(), label, enabled, message, button),
            text(label.to_owned()).size(12),
            tooltip::Position::Top,
        )
        .into()
    }
    pub(super) fn progress_card<'a>(
        &self,
        card: Card<'a>,
        controls: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let color = if card.attention {
            if self.light_theme {
                iced::Color::from_rgb8(144, 94, 36)
            } else {
                iced::Color::from_rgb8(232, 184, 125)
            }
        } else {
            tokens::accent(self.light_theme)
        };
        let bold = iced::Font {
            weight: iced::font::Weight::Bold,
            ..crate::ui::fonts::FAMILY
        };
        let percent = card
            .percent
            .map(|p| format!("{}%", p as u32))
            .unwrap_or_else(|| "…".into());
        let bar = motion(
            MotionFx::Fill(card.percent.unwrap_or_default() / 100., color),
            Space::new().width(Fill).height(4),
        );
        let indicator: Element<Message> = if card.percent.is_some() {
            text(percent).size(30).font(bold).color(color).into()
        } else if card.attention {
            Icon::Pause.view().width(20).height(20).into()
        } else {
            motion(MotionFx::Waiting(color), Space::new().width(54).height(38))
        };
        container(
            column![
                row![
                    text(card.header)
                        .size(12)
                        .color(color)
                        .width(Fill)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    controls
                ]
                .align_y(iced::Alignment::Center),
                row![
                    container(indicator).center_x(84).center_y(38),
                    column![
                        text(card.title)
                            .size(15)
                            .font(bold)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                        text(card.detail)
                            .width(Fill)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                            .size(12)
                            .color(tokens::muted(self.light_theme))
                    ]
                    .spacing(2)
                    .width(Fill)
                ]
                .align_y(iced::Alignment::Center)
                .spacing(12),
                bar
            ]
            .spacing(5),
        )
        .width(322)
        .padding([9, 12])
        .style(tokens::panel)
        .into()
    }
}
