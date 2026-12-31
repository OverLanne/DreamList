//! Stable inspector geometry while browsing seasons and episodes.
use super::*;
use iced::widget::column;
use progress::Progress;

pub(super) struct Dimensions {
    pub size: Size,
    hero: f32,
    gap: f32,
}

impl Dimensions {
    pub fn new(
        width: f32,
        available: f32,
        progress: Option<&Progress<'_>>,
        seasons: bool,
        manual: bool,
    ) -> Self {
        let gap = if available < 430. { 9. } else { 14. };
        let mut body = 2. + gap * 3. + 38. + if manual { 32. } else { 18. };
        if seasons {
            body += 32. + gap;
        }
        if let Some(p) = progress {
            body += p.height(width) + gap;
        }
        let hero = (available - body).min(150.);
        Self {
            size: Size::new(width, body + hero),
            hero,
            gap,
        }
    }
}

fn season_title(name: &str) -> &str {
    [" — сезон ", " · сезон ", " - сезон ", ": сезон ", " сезон "]
        .into_iter()
        .find_map(|sep| {
            name.rsplit_once(sep)
                .or_else(|| name.rsplit_once(&sep.replace("сезон", "Сезон")))
        })
        .filter(|(_, rest)| rest.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .map_or(name, |(base, _)| base)
}

impl Shell {
    pub(super) fn inspector(
        &self,
        u: &Universe,
        l: &graph::Layout,
        pick: Uuid,
        dimensions: Dimensions,
        progress: Option<Progress<'_>>,
    ) -> Element<'static, Message> {
        let Dimensions { size, hero, gap } = dimensions;
        let c = &self.cinema;
        let a = &c.atlas;
        let t = &c.data.titles[&pick];
        let light = self.light_theme;
        let muted = tokens::muted(light);
        let width = size.width - 30.;
        let parts = l.seasons(pick);
        let season = parts.and_then(|_| c.atlas_season(pick));
        let name = if season.is_some() {
            season_title(&t.name)
        } else {
            &t.name
        };
        let font = iced::Font {
            weight: iced::font::Weight::Bold,
            ..crate::ui::fonts::FAMILY
        };
        let label = directory::two_lines(name, width, 19., font);
        let branch = match u.memberships.get(&pick).map(Vec::as_slice) {
            Some([k]) => u.branches[*k].name.clone(),
            Some(ids) if !ids.is_empty() => format!("Веток {}", ids.len()),
            _ => "Без ветки".into(),
        };
        let meta = progress
            .as_ref()
            .and_then(|p| {
                (t.status == WATCHING || p.is_replay())
                    .then(|| p.next())
                    .flatten()
            })
            .map_or_else(
                || {
                    if t.premiere.is_empty() {
                        t.category.clone()
                    } else {
                        t.premiere.clone()
                    }
                },
                |n| format!("Далее серия {n}"),
            );

        let meta = match season {
            Some(s) if !name.to_lowercase().starts_with("сезон ") => {
                if meta.is_empty() {
                    s.long()
                } else {
                    format!("{} · {meta}", s.long())
                }
            }
            _ => meta,
        };
        let tint = if progress.as_ref().is_some_and(Progress::is_replay) {
            Color::from_rgb8(223, 182, 255)
        } else {
            Color::from_rgb8(97, 245, 198)
        };
        let heading = column![
            row![
                status_icon(t.status, tint),
                text(STATUSES[t.status]).size(12).color(tint)
            ]
            .spacing(5)
            .align_y(Center),
            link_hint(
                text(label)
                    .size(19)
                    .line_height(iced::Pixels(22.))
                    .font(font)
                    .color(Color::WHITE)
                    .wrapping(text::Wrapping::None),
                t.name.clone()
            ),
            text(shorten_at(&meta, width, 13.).unwrap_or(meta))
                .size(13)
                .color(Color::WHITE.scale_alpha(0.87))
                .wrapping(text::Wrapping::None)
        ]
        .spacing(3)
        .width(Fill);
        let close = button(
            container(icon(Icon::Close).style(|_, _| iced::widget::svg::Style {
                color: Some(Color::WHITE),
            }))
            .center(30),
        )
        .padding(0)
        .style(|_, s| button::Style {
            background: Some(
                Color::BLACK
                    .scale_alpha(if s == button::Status::Hovered {
                        0.8
                    } else {
                        0.52
                    })
                    .into(),
            ),
            border: iced::border::rounded(15),
            ..Default::default()
        })
        .on_press(send(Cmd::Overview(pick)));
        let w = size.width - 2.;
        let panorama = stack![
            self.poster(t, w, hero, 11.),
            container(heading)
                .width(Fill)
                .height(Fill)
                .align_y(iced::Alignment::End)
                .padding([11, 14])
                .style(|_| container::Style {
                    background: Some(
                        iced::gradient::Linear::new(std::f32::consts::PI)
                            .add_stop(0., Color::from_rgba8(4, 9, 18, 0.08))
                            .add_stop(0.5, Color::from_rgba8(4, 9, 18, 0.63))
                            .add_stop(1., Color::from_rgba8(4, 9, 18, 0.96))
                            .into()
                    ),
                    border: iced::border::rounded(11),
                    ..Default::default()
                }),
            pin(close).x(w - 40.).y(9.)
        ]
        .width(w)
        .height(hero);
        let mut body = column![].spacing(gap).padding([gap, 14.]).width(Fill);
        let mut next = None;
        if let Some(parts) = parts {
            let selected = parts.iter().position(|i| *i == pick).unwrap_or(0);
            next = parts.get(selected + 1).copied();
            body = body.push(season_tabs(c, parts, pick, selected, width));
        }
        if let Some(p) = progress {
            let scroll = if a.overview {
                a.expansion.as_ref().and_then(|t| t.leaving_scroll)
            } else {
                a.episode_scroll
            };
            body = body.push(p.grid(size.width, light, scroll, a.overview));
        }
        if a.order == Order::Manual {
            let position = u
                .ordered(&c.data, a.order)
                .iter()
                .position(|i| *i == pick)
                .unwrap_or(0)
                + 1;
            body = body.push(
                row![
                    text("Мой порядок").size(12).color(muted),
                    Space::new().width(Fill),
                    tool(Icon::Earlier, "Раньше", Cmd::Move(false)),
                    text(position.to_string()).size(14),
                    tool(Icon::Next, "Позже", Cmd::Move(true))
                ]
                .align_y(Center)
                .spacing(6),
            );
        } else {
            let route = if a.overview {
                a.expansion.as_ref().and_then(|t| t.leaving_route.clone())
            } else {
                l.route(c, pick).filter(|_| !a.all_links)
            };
            let caption = if route.is_some() {
                "По сюжету"
            } else {
                "Ветка"
            };
            let info = route.unwrap_or(branch);

            let brief = shorten_at(&info, width - 26., 12.).unwrap_or_else(|| info.clone());
            body = body.push(link_hint(
                row![
                    icon(Icon::Links)
                        .style(move |_, _| iced::widget::svg::Style { color: Some(muted) }),
                    text(brief)
                        .size(12)
                        .color(muted)
                        .wrapping(text::Wrapping::None),
                ]
                .align_y(Center)
                .spacing(7)
                .height(18),
                format!("{caption} · {info}"),
            ));
        }
        let content = column![panorama, body.push(actions(c, pick, next))];
        iced::widget::opaque(
            container(content)
                .id("atlas-inspector")
                .padding(1)
                .width(size.width)
                .height(size.height)
                .style(|t| crate::app::shell::catalog_header::glass_panel(t, 1.)),
        )
    }
}

fn season_tabs(
    c: &State,
    parts: &[Uuid],
    pick: Uuid,
    selected: usize,
    width: f32,
) -> Element<'static, Message> {
    let chips = season_chips(c, parts, pick, parts.len());
    let widest = chips.iter().map(|(_, s)| s.width()).fold(32., f32::max);
    let count = ((width + 4.) / (widest + 4.)).floor().clamp(1., 5.) as usize;
    let visible = count.min(parts.len()).max(1);
    let pitch = (width + 4.) / visible as f32;
    let start = season_window(parts.len(), selected, visible).start;
    let named = parts.len() <= 3
        && chips.iter().all(|(_, s)| {
            font_width(
                &format!("Сезон {}", s.chip()),
                13.,
                crate::ui::fonts::FAMILY,
            ) + 14.
                <= width / parts.len() as f32
        });
    let mut tabs = row![].spacing(4).width(pitch * parts.len() as f32 - 4.);
    for (id, label) in chips {
        let title = if named {
            format!("Сезон {}", label.chip())
        } else {
            label.chip()
        };
        let chip = button(
            container(text(title).size(13).wrapping(text::Wrapping::None))
                .center_x(Fill)
                .center_y(32),
        )
        .padding(0)
        .width(Fill)
        .style(move |t, s| style(t, s, false))
        .on_press_maybe((id != pick).then_some(send(Cmd::Select(id))));
        tabs = tabs.push(link_hint(
            chip,
            format!("{} · {}", label.long(), STATUSES[c.data.titles[&id].status]),
        ));
    }
    let rail = motion(MotionFx::SeasonRail(selected), tabs);
    let scroller = scrollable(rail)
        .id(crate::ui::effects::atlas::strip::SEASONS)
        .direction(Scroll::Horizontal(scrollbar().width(0).scroller_width(0)))
        .width(Fill)
        .height(32);
    let strip = motion(
        MotionFx::SeasonScroll {
            work: parts[0].to_string(),
            selected,
            pitch,
            start,
        },
        scroller,
    );
    container(strip)
        .width(Fill)
        .style(|t| container::Style {
            background: (!tokens::light(t)).then_some(Color::BLACK.scale_alpha(0.32).into()),
            border: iced::border::rounded(12),
            ..Default::default()
        })
        .into()
}

fn actions(c: &State, pick: Uuid, next: Option<Uuid>) -> Element<'static, Message> {
    let card = button(
        container(
            row![
                icon(Icon::Details),
                text(if next.is_some() {
                    "Карточка"
                } else {
                    "Открыть карточку"
                })
                .size(14)
            ]
            .spacing(7)
            .align_y(Center),
        )
        .center_x(Fill)
        .center_y(38)
        .id("atlas-open-card"),
    )
    .width(Fill)
    .padding(0)
    .style(move |t, s| style(t, s, next.is_none()))
    .on_press(msg(Action::Open(pick)));
    let Some(id) = next else { return card.into() };
    let destination = c.atlas_season(id);
    let caption = match destination {
        Some(seasons::Label {
            number,
            part: Some(part),
        }) if c.atlas_season(pick).is_some_and(|s| s.number == number) => format!("К части {part}"),
        Some(seasons::Label {
            number,
            part: Some(part),
        }) if number < 100 && part.get() < 100 => format!("Сезон {number} · ч. {part}"),
        Some(s) if s.number < 10000 => format!("К сезону {}", s.number),
        _ => "Далее".to_owned(),
    };
    let arrow = icon(Icon::Next).style(|t, _| iced::widget::svg::Style {
        color: Some(tokens::accent(tokens::light(t))),
    });
    let advance = button(
        container(
            row![text(caption).size(14).wrapping(text::Wrapping::None), arrow]
                .align_y(Center)
                .spacing(8),
        )
        .center_x(Fill)
        .center_y(38)
        .id("atlas-next-season"),
    )
    .width(Fill)
    .padding(0)
    .style(|t, s| style(t, s, true))
    .on_press(send(Cmd::Select(id)));
    let advance = link_hint(
        advance,
        destination.map_or_else(|| c.data.titles[&id].name.clone(), |s| s.long()),
    );
    row![container(card).width(108), advance]
        .spacing(8)
        .align_y(Center)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::{Layout, Shell as Events, clipboard::Null, layout::Limits, widget::Tree};
    use iced::{Event, Point, Rectangle, mouse, window::Event::RedrawRequested};
    use std::time::{Duration, Instant};

    #[test]
    fn seasons_follow_selection_and_dragging_does_not_activate_a_tab() {
        let mut c = State::demo();
        let ids: Vec<_> = (100..=106).map(Uuid::from_u128).collect();
        let labels: HashMap<_, _> = ids
            .iter()
            .enumerate()
            .map(|(i, &id)| {
                (
                    id,
                    seasons::Label {
                        number: i + 1,
                        part: None,
                    },
                )
            })
            .collect();
        c.atlas.season_labels = std::cell::OnceCell::from(labels);
        let r = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let mut tree = Tree::empty();
        let size = Size::new(296., 32.);
        let bounds = Rectangle::with_size(size);
        let mut messages = Vec::new();
        for (i, slot) in [(0, 0), (2, 0), (3, 1), (4, 2), (6, 2), (1, 0)] {
            let mut el = season_tabs(&c, &ids, ids[i], i, size.width);
            tree.diff(el.as_widget());
            let node = el
                .as_widget_mut()
                .layout(&mut tree, &r, &Limits::new(Size::ZERO, size));
            let mut input = |e: Event, x: f32| {
                el.as_widget_mut().update(
                    &mut tree,
                    &e,
                    Layout::new(&node),
                    mouse::Cursor::Available(Point::new(x, 16.)),
                    &r,
                    &mut Null,
                    &mut Events::new(&mut messages),
                    &bounds,
                );
            };
            let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
            let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
            input(
                Event::Window(RedrawRequested(Instant::now() + Duration::from_millis(350))),
                30.,
            );
            let tap = if i == slot { 1 } else { 0 };
            let x = 30. + tap as f32 * 60.;
            input(press.clone(), x);
            input(release.clone(), x);
            if i == 1 {
                input(press, 210.);
                input(
                    Event::Mouse(mouse::Event::CursorMoved {
                        position: Point::new(146., 16.),
                    }),
                    146.,
                );
                input(release, 146.);
            }
            assert!(
                matches!(messages.as_slice(),[Message::Cinema(Action::Atlas(Cmd::Select(id)))] if *id==ids[slot+tap]),
                "season {}: {messages:?}",
                i + 1
            );
            messages.clear();
        }
    }
}
