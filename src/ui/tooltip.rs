use iced::{
    Element, Theme,
    widget::{container, text, tooltip},
};

pub fn hint<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    label: impl Into<String>,
    position: tooltip::Position,
) -> tooltip::Tooltip<'a, Message, Theme> {
    tooltip(
        content,
        container(
            text(label.into())
                .size(13)
                .wrapping(text::Wrapping::WordOrGlyph),
        )
        .max_width(360),
        position,
    )
    .style(super::theme::panel)
    .gap(6)
    .snap_within_viewport(true)
    .delay(std::time::Duration::from_millis(300))
}
