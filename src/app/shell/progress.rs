use super::*;
use iced::widget::{column, progress_bar, tooltip};

pub(super) struct Card<'a> {
    pub header: std::borrow::Cow<'a, str>,
    pub title: &'a str,
    pub detail: String,
    pub percent: Option<f32>,
    pub attention: bool,
}

impl Shell {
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
        let bar = progress_bar(0.0..=100., card.percent.unwrap_or_default())
            .girth(4)
            .style(move |t| {
                let mut style = progress_bar::primary(t);
                style.bar = color.into();
                style
            });
        container(
            column![
                row![
                    text(card.header).size(12).color(color).width(Fill),
                    controls
                ]
                .align_y(iced::Alignment::Center),
                row![
                    text(percent).size(30).font(bold).color(color),
                    column![
                        text(card.title)
                            .size(15)
                            .font(bold)
                            .wrapping(iced::widget::text::Wrapping::None),
                        text(card.detail)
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
        .width(280)
        .padding([9, 12])
        .style(tokens::panel)
        .into()
    }
}
