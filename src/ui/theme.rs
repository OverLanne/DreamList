//! Shared visual tokens from SPEC §3 (logical pixels).
use iced::{
    Background, Border, Color, Theme,
    widget::{button, container},
};
pub const BACKGROUND: Color = Color::from_rgb(6. / 255., 6. / 255., 7. / 255.);
pub const PANEL: Color = Color::from_rgb(10. / 255., 10. / 255., 10. / 255.);
pub const TEXT: Color = Color::from_rgb(242. / 255., 242. / 255., 242. / 255.);
pub const MUTED: Color = Color::from_rgb(135. / 255., 135. / 255., 146. / 255.);
pub const PRIMARY: Color = Color::from_rgb(128. / 255., 51. / 255., 204. / 255.);
pub const BORDER: Color = Color::from_rgb(43. / 255., 43. / 255., 49. / 255.);
pub const HEADER_HEIGHT: f32 = 64.;
pub const PAGE_PADDING: f32 = 24.;
pub const COMPACT_PADDING: f32 = 16.;
pub const GAP: f32 = 16.;
pub const SECTION_GAP: f32 = 24.;
pub const RADIUS: f32 = 12.;
pub const TITLE_SIZE: f32 = 30.;
pub const SECTION_SIZE: f32 = 20.;
pub const BODY_SIZE: f32 = 16.;
pub const SMALL_SIZE: f32 = 13.;
pub const CARD_SECONDS: f32 = 0.3;
pub const COVER_SECONDS: f32 = 0.5;
pub fn theme() -> Theme {
    Theme::custom(
        "DreamList",
        iced::theme::Palette {
            background: BACKGROUND,
            text: TEXT,
            primary: PRIMARY,
            success: Color::from_rgb8(90, 150, 110),
            warning: Color::from_rgb8(180, 145, 70),
            danger: Color::from_rgb8(230, 65, 65),
        },
    )
}
pub fn panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(PANEL.into()),
        border: Border {
            color: Color::from_rgba(1., 1., 1., 0.07),
            width: 1.,
            radius: RADIUS.into(),
        },
        text_color: Some(TEXT),
        ..Default::default()
    }
}
pub fn control(status: button::Status, active: bool, focus: bool) -> button::Style {
    let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if active || hover {
            Color::from_rgb8(28, 28, 32)
        } else {
            PANEL
        })),
        text_color: if active || hover || focus {
            TEXT
        } else {
            MUTED
        },
        border: Border {
            color: if focus {
                PRIMARY
            } else if hover {
                Color::from_rgba(1., 1., 1., 0.2)
            } else {
                Color::TRANSPARENT
            },
            width: if focus { 2. } else { 1. },
            radius: 8.into(),
        },
        ..Default::default()
    }
}

pub fn input(
    _: &Theme,
    status: iced::widget::text_input::Status,
) -> iced::widget::text_input::Style {
    use iced::widget::text_input::Status;
    let focused = matches!(status, Status::Focused { .. });
    let disabled = matches!(status, Status::Disabled);
    iced::widget::text_input::Style {
        background: Color::from_rgb8(17, 16, 21).into(),
        border: Border {
            color: if focused {
                PRIMARY
            } else if matches!(status, Status::Hovered) {
                Color::from_rgb8(79, 65, 96)
            } else {
                BORDER
            },
            width: if focused { 2. } else { 1. },
            radius: 12.into(),
        },
        icon: MUTED,
        placeholder: MUTED,
        value: if disabled { MUTED } else { TEXT },
        selection: Color::from_rgba(0.50, 0.20, 0.80, 0.40),
    }
}
pub fn note_input(
    theme: &Theme,
    status: iced::widget::text_editor::Status,
) -> iced::widget::text_editor::Style {
    use iced::widget::{text_editor::Status as Editor, text_input::Status};
    let status = match status {
        Editor::Active => Status::Active,
        Editor::Hovered => Status::Hovered,
        Editor::Focused { is_hovered } => Status::Focused { is_hovered },
        Editor::Disabled => Status::Disabled,
    };
    let input = input(theme, status);
    iced::widget::text_editor::Style {
        background: input.background,
        border: input.border,
        placeholder: input.placeholder,
        value: input.value,
        selection: input.selection,
    }
}
pub fn chip(status: button::Status, selected: bool, focus: bool) -> button::Style {
    let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(
            if selected {
                Color::from_rgba(0.50, 0.20, 0.80, 0.20)
            } else if hover {
                Color::from_rgb8(39, 34, 47)
            } else {
                Color::from_rgb8(26, 24, 31)
            }
            .into(),
        ),
        text_color: if matches!(status, button::Status::Disabled) {
            MUTED
        } else {
            TEXT
        },
        border: Border {
            color: if focus || selected {
                PRIMARY
            } else if hover {
                Color::from_rgb8(91, 71, 111)
            } else {
                Color::from_rgb8(51, 45, 60)
            },
            width: if focus { 2. } else { 1. },
            radius: 100.into(),
        },
        ..Default::default()
    }
}
pub fn chip_surface(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgb8(26, 24, 31).into()),
        text_color: Some(TEXT),
        border: Border {
            color: Color::from_rgb8(51, 45, 60),
            width: 1.,
            radius: 100.into(),
        },
        ..Default::default()
    }
}
