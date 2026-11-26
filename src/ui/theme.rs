//! Shared visual tokens from SPEC §3 (logical pixels).
use iced::{
    Background, Border, Color, Theme,
    widget::{button, container, overlay::menu, pick_list, toggler},
};
pub const BACKGROUND: Color = Color::from_rgb(6. / 255., 6. / 255., 7. / 255.);
pub const PANEL: Color = Color::from_rgb(10. / 255., 10. / 255., 10. / 255.);
pub const TEXT: Color = Color::from_rgb(242. / 255., 242. / 255., 242. / 255.);
pub const MUTED: Color = Color::from_rgb(135. / 255., 135. / 255., 146. / 255.);
pub const PRIMARY: Color = Color::from_rgb8(52, 211, 153);
pub const BORDER: Color = Color::from_rgb(43. / 255., 43. / 255., 49. / 255.);
pub const HEADER_HEIGHT: f32 = 64.;
pub const PAGE_PADDING: f32 = 24.;
pub const COMPACT_PADDING: f32 = 16.;
pub const ACTION_GAP: f32 = 8.;
pub const COMPACT_ACTION_GAP: f32 = 4.;
pub const GAP: f32 = 16.;
pub const SECTION_GAP: f32 = 24.;
pub const RADIUS: f32 = 12.;
pub const TITLE_SIZE: f32 = 30.;
pub const SECTION_SIZE: f32 = 20.;
pub const BODY_SIZE: f32 = 16.;
pub const SMALL_SIZE: f32 = 13.;
pub const CARD_SECONDS: f32 = 0.3;
pub const CARD_PREVIEW_HEIGHT: f32 = 68.;
pub const CARD_COVER_INSET: f32 = 5.;
pub fn theme() -> Theme {
    palette(false)
}
pub fn palette(light: bool) -> Theme {
    Theme::custom(
        if light {
            "DreamList Light"
        } else {
            "DreamList"
        },
        iced::theme::Palette {
            background: if light {
                Color::from_rgb8(244, 244, 245)
            } else {
                BACKGROUND
            },
            text: if light {
                Color::from_rgb8(24, 24, 27)
            } else {
                TEXT
            },
            primary: accent(light),
            success: Color::from_rgb8(90, 150, 110),
            warning: Color::from_rgb8(180, 145, 70),
            danger: Color::from_rgb8(230, 65, 65),
        },
    )
}
pub fn accent(light: bool) -> Color {
    if light {
        Color::from_rgb8(4, 120, 87)
    } else {
        PRIMARY
    }
}
pub fn muted(light: bool) -> Color {
    if light {
        Color::from_rgb8(98, 98, 109)
    } else {
        MUTED
    }
}
fn light(theme: &Theme) -> bool {
    theme.palette().background.r > 0.5
}
pub fn surface(theme: &Theme) -> Color {
    if light(theme) { Color::WHITE } else { PANEL }
}
fn soft(theme: &Theme) -> Color {
    if light(theme) {
        Color::from_rgb8(237, 237, 240)
    } else {
        Color::from_rgb8(28, 28, 32)
    }
}
fn border(theme: &Theme) -> Color {
    if light(theme) {
        Color::from_rgb8(213, 213, 220)
    } else {
        BORDER
    }
}
pub fn panel(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(surface(theme).into()),
        border: Border {
            color: border(theme),
            width: 1.,
            radius: RADIUS.into(),
        },
        text_color: Some(theme.palette().text),
        ..Default::default()
    }
}
pub fn card_cover_shade(theme: &Theme, light_opacity: f32) -> container::Style {
    let opacity = if light(theme) { light_opacity } else { 0.62 };
    container::Style {
        background: Some(Color::from_rgba(0.02, 0.02, 0.03, opacity).into()),
        border: Border::default().rounded(RADIUS - CARD_COVER_INSET),
        ..Default::default()
    }
}

pub fn empty_card_gradient(theme: &Theme, hover: f32) -> container::Style {
    let surface = surface(theme);
    let tint = |color: Color, amount: f32| {
        let blend = |from, to| from + (to - from) * amount;
        Color::from_rgb(
            blend(surface.r, color.r),
            blend(surface.g, color.g),
            blend(surface.b, color.b),
        )
    };
    let bottom = if light(theme) {
        tint(theme.palette().text, 0.07)
    } else {
        surface
    };
    container::Style {
        background: Some(Background::Gradient(
            iced::gradient::Linear::new(2.55)
                .add_stop(0., tint(theme.palette().primary, 0.14 + 0.09 * hover))
                .add_stop(1., bottom)
                .into(),
        )),
        border: Border::default().rounded(RADIUS - CARD_COVER_INSET),
        ..Default::default()
    }
}

pub fn card_frame(theme: &Theme) -> container::Style {
    container::Style {
        border: Border::default()
            .color(border(theme))
            .width(1.)
            .rounded(RADIUS),
        ..Default::default()
    }
}
pub fn switch(theme: &Theme, status: toggler::Status) -> toggler::Style {
    let mut style = toggler::default(theme, status);
    let enabled = matches!(
        status,
        toggler::Status::Active { is_toggled: true }
            | toggler::Status::Hovered { is_toggled: true }
    );
    if enabled {
        style.background = theme.palette().primary.into();
        style.foreground = surface(theme).into();
    }
    style
}

pub fn note_card(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = control(theme, status, false, false);
    style.border.radius = RADIUS.into();
    if status == button::Status::Active {
        style.border.color = border(theme);
    }
    style
}

pub fn control(theme: &Theme, status: button::Status, active: bool, focus: bool) -> button::Style {
    let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if active || hover {
            soft(theme)
        } else {
            surface(theme)
        })),
        text_color: if active || hover || focus {
            theme.palette().text
        } else {
            muted(light(theme))
        },
        border: Border {
            color: if focus {
                theme.palette().primary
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

pub fn dropdown(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    pick_list::Style {
        border: panel(theme).border.rounded(10),
        background: soft(theme).into(),
        ..pick_list::default(theme, status)
    }
}

pub fn dropdown_menu(theme: &Theme) -> menu::Style {
    menu::Style {
        border: panel(theme).border.rounded(10),
        background: surface(theme).into(),
        selected_background: theme.palette().primary.scale_alpha(0.18).into(),
        selected_text_color: theme.palette().text,
        ..menu::default(theme)
    }
}

pub fn input(
    theme: &Theme,
    status: iced::widget::text_input::Status,
) -> iced::widget::text_input::Style {
    use iced::widget::text_input::Status;
    let focused = matches!(status, Status::Focused { .. });
    let disabled = matches!(status, Status::Disabled);
    iced::widget::text_input::Style {
        background: soft(theme).into(),
        border: Border {
            color: if focused || matches!(status, Status::Hovered) {
                theme.palette().primary
            } else {
                border(theme)
            },
            width: if focused { 2. } else { 1. },
            radius: 12.into(),
        },
        icon: muted(light(theme)),
        placeholder: muted(light(theme)),
        value: if disabled {
            muted(light(theme))
        } else {
            theme.palette().text
        },
        selection: Color {
            a: 0.4,
            ..theme.palette().primary
        },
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
pub fn chip(theme: &Theme, status: button::Status, selected: bool, focus: bool) -> button::Style {
    let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(
            if selected {
                Color {
                    a: 0.2,
                    ..theme.palette().primary
                }
            } else if hover {
                surface(theme)
            } else {
                soft(theme)
            }
            .into(),
        ),
        text_color: if matches!(status, button::Status::Disabled) {
            muted(light(theme))
        } else {
            theme.palette().text
        },
        border: Border {
            color: if focus || selected || hover {
                theme.palette().primary
            } else {
                border(theme)
            },
            width: if focus { 2. } else { 1. },
            radius: 100.into(),
        },
        ..Default::default()
    }
}
pub fn chip_surface(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(soft(theme).into()),
        text_color: Some(theme.palette().text),
        border: Border {
            color: border(theme),
            width: 1.,
            radius: 100.into(),
        },
        ..Default::default()
    }
}

pub fn cinema_category_chip(theme: &Theme) -> container::Style {
    container::Style {
        text_color: Some(if light(theme) {
            Color::from_rgb8(5, 94, 70)
        } else {
            theme.palette().primary
        }),
        ..chip_surface(theme)
    }
}

/// Tag identity keeps its hue when renamed or shown in another view.
pub fn tag_color(theme: &Theme, id: crate::domain::ids::TagId) -> Color {
    let palette = if light(theme) {
        [
            (4, 120, 87),
            (29, 78, 216),
            (126, 34, 206),
            (157, 23, 77),
            (154, 52, 18),
            (15, 118, 110),
        ]
    } else {
        [
            (110, 231, 183),
            (147, 197, 253),
            (196, 181, 253),
            (249, 168, 212),
            (253, 186, 116),
            (94, 234, 212),
        ]
    };
    let hash = id.color_seed();
    let (r, g, b) = palette[usize::from(hash) % palette.len()];
    Color::from_rgb8(r, g, b)
}
