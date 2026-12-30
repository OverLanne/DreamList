//! The heading and its controls share the card's reversible mode clock.
use super::*;
use iced::widget::pin;

const SIDE: f32 = 32.;
const GAP: f32 = 10.;
const STRIDE: f32 = SIDE + GAP;

impl Shell {
    pub(super) fn title_head(
        &self,
        t: &Title,
        p: f32,
        header_save: bool,
    ) -> Element<'static, Message> {
        let c = &self.cinema;
        let editing = c.draft.is_some();
        let moving = p != f32::from(editing);
        let read_only = c.data.needs_link_upgrade();
        let undo = c.undo.as_ref().is_some_and(|u| u.owner == t.id);
        let has_note = c
            .data
            .journal
            .get(&t.id)
            .is_some_and(|profile| !profile.note.trim().is_empty());
        let mut head = row![].spacing(GAP).align_y(iced::Alignment::Center);

        let exit = part(p, 0.03, 0.54);
        let enter = part(p, 0.36, 0.94);
        let label = |name, alpha: f32| {
            text(name)
                .font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..crate::ui::fonts::FAMILY
                })
                .style(move |theme: &iced::Theme| text::Style {
                    color: Some(theme.palette().text.scale_alpha(alpha)),
                })
        };

        if exit < 1. {
            let mut heading = row![].spacing(GAP).align_y(iced::Alignment::Center);
            if !c.trail.is_empty() {
                heading = heading.push(icon(labels::NAZAD, Icon::Earlier, Action::Back));
            }
            heading = heading.push(label(labels::KARTOCHKA_TAYTLA, 1.));
            if c.data.links().find(t.id).is_some() {
                heading = heading.push(self.rail_toggle());
            }
            if !read_only
                && (c.rail_hidden
                    || c.data.links().find(t.id).is_none()
                    || c.universe_of(t.id).is_none())
            {
                if c.universe_of(t.id).is_some() {
                    heading = heading.push(icon(
                        "Вся вселенная",
                        Icon::Spark,
                        Action::Atlas(atlas::Command::Enter(t.id)),
                    ));
                }
                heading = heading.push(icon(
                    "Хронологии тайтла",
                    Icon::StackLayers,
                    Action::Atlas(atlas::Command::Membership(t.id)),
                ));
            }
            head = head.push(if moving {
                shift(heading, -55. * exit, 0., 1. - exit)
            } else {
                heading.into()
            });
        }
        head = head.push(Space::new().width(Fill));
        if moving {
            // No ghost tooltips or click targets while the buttons are changing identity.
            head = head.push(buds(p, undo, has_note));
        } else {
            if !editing && !read_only {
                if undo {
                    head = head.push(journal::undo_button(c, 32));
                }
                head = head.push(link_hint(
                    button(container(Icon::Clock.view().width(17).height(17)).center(32))
                        .padding(0)
                        .style(|t, s| tokens::control(t, s, false, false))
                        .on_press(msg(journal::Command::History.into())),
                    "История и повторный просмотр".into(),
                ));
                head = head.push(framed_icon(
                    "Личная заметка",
                    Icon::FileText,
                    Some(msg(journal::Command::Details.into())),
                    has_note,
                ));
            }
            if editing && header_save {
                head = head.push(btn(labels::SOKHRANIT, Action::Save, true));
            }
            if !read_only && c.data.titles.contains_key(&t.id) {
                head = head.push(icon(
                    labels::V_KORZINU,
                    Icon::Discard,
                    Action::RequestTrash(t.id),
                ));
            }
            if editing {
                head = head.push(icon(labels::NASTROIT_SVYAZI, Icon::Links, Action::Links));
            } else if !read_only {
                head = head.push(icon(labels::REDAKTIROVAT, Icon::Edit, Action::Edit));
            }
            head = head.push(icon(labels::ZAKRYT, Icon::Close, Action::Close));
        }

        let mut layers = stack![container(head).center_y(40).width(Fill)];
        if enter > 0. {
            layers = layers.push(
                container(label(labels::REDAKTIROVANIE_TAYTLA, enter))
                    .padding(iced::Padding::ZERO.left(55. * (1. - enter)))
                    .center_y(40),
            );
        }
        let typed = part(p, 0.02, 0.56);
        if typed > 0. {
            let tabs = container(motion(
                MotionFx::Rail(usize::from(!t.film)),
                row![
                    tab_button(labels::FIL_M, Action::Film(true), t.film),
                    tab_button(labels::SERIAL, Action::Film(false), !t.film)
                ]
                .spacing(4),
            ))
            .padding([0, 4])
            .center_y(40);
            let tabs = if moving {
                shift(tabs, 0., 16. * (1. - typed), typed)
            } else {
                tabs.into()
            };
            layers = layers.push(container(tabs).center_x(Fill));
        }
        layers.into()
    }
}

// Measure from the right. With five controls Close stays alone, while a sixth
// control (Undo) lets all three destinations take a pair.
fn destination(i: usize, undo: bool) -> (usize, bool) {
    let slot = i + usize::from(!undo);
    (slot / 2, i > 0 && slot % 2 == 1)
}

fn buds(p: f32, undo: bool, has_note: bool) -> Element<'static, Message> {
    let count = if undo { 6 } else { 5 };
    let width = SIDE + STRIDE * (count - 1) as f32;
    let shrink = part(p, 0.01, 0.24) - part(p, 0.69, 0.91);
    let merge = part(p, 0.25, 0.68);
    let ink = 1. - part(p, 0., 0.15) + part(p, 0.77, 0.92);
    let pulse = (part(p, 0.48, 0.75) * std::f32::consts::PI).sin();
    let mut layers = stack![Space::new().width(width).height(SIDE)];
    let mut prev = 0.;
    for i in 0..count {
        let (target, absorbed) = destination(i, undo);
        let alpha = if absorbed {
            1. - part(p, 0.57, 0.68)
        } else {
            1.
        };
        let center =
            width - SIDE * 0.5 - STRIDE * ((1. - merge) * i as f32 + merge * target as f32);
        if absorbed && merge > 0. && merge < 1. {
            let h = 10. * merge;
            let bridge = container(Space::new().width((prev - center).max(0.)).height(h)).style(
                move |theme: &iced::Theme| container::Style {
                    background: Some(
                        tokens::muted(tokens::light(theme))
                            .scale_alpha(part(merge, 0.22, 0.65))
                            .into(),
                    ),
                    border: iced::border::rounded(h * 0.5),
                    ..Default::default()
                },
            );
            layers = layers.push(pin(bridge).x(center).y((SIDE - h) * 0.5));
        }
        prev = center;
        if alpha == 0. {
            continue;
        }
        let paired = !absorbed && (undo || i != 0);
        let scale = 1. - 0.62 * shrink + if paired { 0.10 * pulse } else { 0. };
        let side = SIDE * scale;
        let glyph = if p < 0.5 {
            [
                Icon::Close,
                Icon::Edit,
                Icon::Discard,
                Icon::FileText,
                Icon::Clock,
                Icon::Undo,
            ][i]
        } else {
            [Icon::Close, Icon::Links, Icon::Discard][target]
        };
        let bare = p < 0.5 && i >= 4;
        let focused = p < 0.5 && i == 3 && has_note;
        let glyph: Element<'static, Message> = if ink > 0. {
            glyph
                .view()
                .opacity(ink)
                .width(17. * scale)
                .height(17. * scale)
                .into()
        } else {
            Space::new().into()
        };
        let dot = container(glyph)
            .center(side)
            .style(move |theme: &iced::Theme| {
                let style = tokens::neutral_control(theme, button::Status::Active, focused);
                let base = match style.background {
                    Some(iced::Background::Color(color)) if !bare => color,
                    _ => tokens::surface(theme),
                };
                let mute = tokens::muted(tokens::light(theme));
                let mix = |a: f32, b: f32| a + (b - a) * shrink;
                let fill = iced::Color::from_rgba(
                    mix(base.r, mute.r),
                    mix(base.g, mute.g),
                    mix(base.b, mute.b),
                    alpha,
                );
                let edge = if focused {
                    style.border.color
                } else {
                    tokens::panel(theme).border.color
                };
                container::Style {
                    background: Some(fill.into()),
                    border: iced::border::rounded(8. + 12. * shrink)
                        .width(if bare {
                            0.
                        } else if focused {
                            2.
                        } else {
                            1.
                        })
                        .color(edge.scale_alpha(1. - shrink)),
                    ..Default::default()
                }
            });
        layers = layers.push(pin(dot).x(center - side * 0.5).y((SIDE - side) * 0.5));
    }
    layers.into()
}

#[test]
fn header_buttons_merge_to_three_positions_with_or_without_undo() {
    for (undo, targets) in [
        (false, &[0, 1, 1, 2, 2][..]),
        (true, &[0, 0, 1, 1, 2, 2][..]),
    ] {
        for (i, &expected) in targets.iter().enumerate() {
            let (slot, absorbed) = destination(i, undo);
            assert_eq!(slot, expected);
            assert_eq!(absorbed, i > 0 && targets[i - 1] == expected);
        }
    }
}
