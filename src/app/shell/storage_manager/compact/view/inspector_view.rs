use super::*;
use iced::widget::column;
use inspector::{Inspector, ROW, Update, event};

fn short(name: &str, max: usize) -> String {
    if name.chars().count() > max {
        format!("{}…", name.chars().take(max - 1).collect::<String>())
    } else {
        name.to_owned()
    }
}
fn group(i: usize) -> &'static str {
    if i == 0 {
        "Заметки"
    } else {
        "Обложки"
    }
}
fn preview(sample: Arc<Sample>, cut: u8) -> El<'static> {
    let split = sample.after.is_some();
    let mut stage = stack![motion(
        MotionFx::Photo(format!("{:?}", sample.before.handle.id())),
        Element::new(Compare {
            sample,
            zoom: false,
            split: split.then_some(cut),
            height: 235.
        })
    )];
    let stamp = |label: &'static str| {
        container(text(label).color(WHITE).size(11))
            .padding([4, 7])
            .style(|_| badge(Color::BLACK.scale_alpha(0.76), 6.))
    };
    let mut labels = row![stamp("Оригинал"), space()];
    if split {
        labels = labels.push(stamp("Сжатие"));
        let left = f32::from(cut) / 100.;
        stage = stage
            .push(
                slider(0..=100, cut, |v| event(Update::Split(v)))
                    .height(235)
                    .style(|theme, status| {
                        let mut style = slider::default(theme, status).with_circular_handle(14);
                        style.rail.backgrounds =
                            (Color::TRANSPARENT.into(), Color::TRANSPARENT.into());
                        style.handle.background = WHITE.into();
                        style.handle.border_width = 0.;
                        style
                    }),
            )
            .push(
                container(row![
                    Space::new().width(Length::FillPortion((left * 1000.) as u16 + 1)),
                    container(icon(Icon::Compare, Color::BLACK)).center(28),
                    Space::new().width(Length::FillPortion(((1. - left) * 1000.) as u16 + 1))
                ])
                .center_y(Fill),
            );
    }
    container(stage.push(container(labels).padding(9)))
        .style(|_| badge(Color::from_rgb8(21, 21, 26), 10.))
        .into()
}
impl Shell {
    pub(super) fn inspector_view(
        &self,
        p: &Inspector,
        keep: &HashSet<usize>,
        limit: u64,
    ) -> El<'static> {
        let light = self.light_theme;
        let accent = green(light);
        let muted = tokens::muted(light);
        let soft = if light {
            Color::from_rgb8(244, 245, 247)
        } else {
            Color::from_rgb8(27, 27, 32)
        };
        let fine = |s: String| text(s).size(12).color(muted);
        let count = p.plan.exception_count(&p.inv, keep);
        let header = row![
            container(icon(Icon::Shield, accent))
                .center(40)
                .style(move |_| badge(accent.scale_alpha(0.11), 12.)),
            column![
                fine("Компактная копия / Проверка".into()),
                strong(format!("Исключения · {count}")).size(19)
            ]
            .width(Fill)
            .spacing(2),
            self.compact_btn(Details, "", Some(Icon::Close), false, true)
        ]
        .spacing(10)
        .align_y(Center);
        let height = 384.;
        let mut list = column![].width(Fill);
        let visible = p.range();
        if visible.start > 0 {
            list = list.push(Space::new().height(visible.start as f32 * ROW))
        }
        for index in visible.clone() {
            let id = p.ids[index];
            let a = p.inv.asset(id).unwrap();
            let active = Some(id) == p.current;
            let locked = p.inv.originals.contains(&id) && keep.contains(&id);
            let focus_ring = self.keyboard_focus && self.focus == Some(focus(Inspect(id)));
            let thumb: El = match p.thumbs.get(&id) {
                Some(Some(handle)) => crate::ui::poster::Poster {
                    handle: handle.clone(),
                    size: Size::new(37., 42.),
                    fit: iced::ContentFit::Cover,
                    radius: 7.,
                }
                .into(),
                _ => container(icon(
                    if a.group == 0 {
                        Icon::Cover
                    } else {
                        Icon::Play
                    },
                    muted,
                ))
                .center_x(37)
                .center_y(42)
                .style(move |_| badge(soft, 7.))
                .into(),
            };
            let mark: El = if locked {
                icon(Icon::Lock, if active { accent } else { muted })
            } else if p.reason(id).is_some() {
                icon(Icon::Info, muted)
            } else if keep.contains(&id) {
                icon(Icon::Check, accent)
            } else {
                Space::new().width(17).into()
            };
            let info = column![
                strong(short(&a.label, 14))
                    .size(13)
                    .height(19)
                    .wrapping(iced::widget::text::Wrapping::None),
                text(format!("{} · {}", group(a.group), kb(a.bytes)))
                    .color(muted)
                    .size(11)
                    .height(16)
                    .wrapping(iced::widget::text::Wrapping::None)
            ]
            .spacing(3)
            .width(Fill);
            let line = button(row![thumb, info, mark].spacing(7).align_y(Center))
                .width(Fill)
                .height(60)
                .padding([9, 7])
                .on_press(msg(Event::Click(Inspect(id))))
                .style(move |theme, status| {
                    let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(
                            if active {
                                accent.scale_alpha(0.11)
                            } else if hover {
                                soft
                            } else {
                                Color::TRANSPARENT
                            }
                            .into(),
                        ),
                        border: iced::border::rounded(9)
                            .width(if focus_ring { 1.5 } else { 0. })
                            .color(accent),
                        text_color: if active { accent } else { theme.palette().text },
                        ..Default::default()
                    }
                });
            list = list.push(container(motion(MotionFx::Item(index), line)).height(ROW));
        }
        if visible.end < p.ids.len() {
            list = list.push(Space::new().height((p.ids.len() - visible.end) as f32 * ROW))
        }
        let rail = scrollable(container(list).padding(iced::Padding {
            right: 10.,
            ..Default::default()
        }))
        .width(235)
        .height(height)
        .on_scroll(|vp| event(Update::Scroll((vp.absolute_offset().y / ROW) as usize)));
        let mut detail = column![].width(Fill).spacing(11);
        if let Some(id) = p.current {
            let a = p.inv.asset(id).unwrap();
            let heading = row![
                strong(short(&a.label, 31))
                    .width(Fill)
                    .height(21)
                    .wrapping(iced::widget::text::Wrapping::None),
                fine(group(a.group).to_owned())
            ]
            .spacing(8)
            .align_y(Center);
            detail = detail.push(crate::ui::tooltip::hint(
                heading,
                a.label.clone(),
                iced::widget::tooltip::Position::Top,
            ));
            match &p.sample {
                Some(Ok(sample)) => {
                    let sizes = sample
                        .rejected_bytes
                        .map(|n| comparison_sizes(sample.before.bytes, n));
                    let stats = |pic: &Picture, right: bool| {
                        column![
                            strong(
                                sizes
                                    .as_ref()
                                    .map_or_else(|| kb(pic.bytes), |v| v.0.clone())
                            )
                            .color(if right {
                                accent
                            } else {
                                self.theme().palette().text
                            }),
                            fine(format!("{} × {}", pic.size.0, pic.size.1))
                        ]
                        .spacing(2)
                        .align_x(Center)
                    };
                    detail = detail.push(preview(sample.clone(), p.cut));
                    let right: El = match (&sample.after, &sizes) {
                        (Some(after), _) => stats(after, true).into(),
                        (_, Some((_, size))) => {
                            column![strong(size.clone()), fine("После сжатия".into())]
                                .spacing(2)
                                .align_x(Center)
                                .into()
                        }
                        _ if p.plan.profiles[a.group] == 0 => fine("Как сейчас".into()).into(),
                        _ => fine("Без изменений".into()).into(),
                    };
                    detail = detail.push(
                        row![
                            container(stats(&sample.before, false)).center_x(Fill),
                            icon(Icon::Next, muted),
                            container(right).center_x(Fill)
                        ]
                        .align_y(Center),
                    );
                }
                Some(Err(error)) => {
                    detail = detail.push(
                        container(text(error.clone()).size(13).color(muted))
                            .padding(14)
                            .center_x(Fill)
                            .center_y(286)
                            .style(move |_| badge(soft, 10.)),
                    )
                }
                None => {
                    detail = detail.push(
                        container(
                            Activity {
                                kind: Kind::Ring,
                                started: p.started,
                                animate: self.motion_enabled(),
                                color: accent,
                            }
                            .element(),
                        )
                        .center_x(Fill)
                        .center_y(286)
                        .style(move |_| badge(soft, 10.)),
                    )
                }
            }
            if let Some(reason) = p.reason(id) {
                detail = detail.push(
                    container(
                        row![icon(Icon::Info, muted), text(reason).size(13).color(muted)]
                            .spacing(9)
                            .align_y(Center),
                    )
                    .width(Fill)
                    .padding(11)
                    .style(storage_panel),
                );
            } else {
                let kept = keep.contains(&id);
                let diff = p.plan.extra(&p.inv, id);
                let focused = self.keyboard_focus && self.focus == Some(focus(Keep(id)));
                let content = row![
                    motion(
                        MotionFx::Check(kept),
                        checkbox(kept)
                            .size(17)
                            .style(
                                move |theme: &iced::Theme, _| iced::widget::checkbox::Style {
                                    background: if kept {
                                        accent
                                    } else {
                                        theme.palette().background
                                    }
                                    .into(),
                                    icon_color: if light { WHITE } else { Color::BLACK },
                                    border: iced::border::rounded(4).width(1.).color(if kept {
                                        accent
                                    } else {
                                        muted
                                    }),
                                    text_color: None
                                }
                            )
                    ),
                    text(if p.plan.rejected_size(id).is_some() {
                        "Защитить оригинал"
                    } else if p.inv.originals.contains(&id) {
                        "Сохранить оригинал в копии"
                    } else {
                        "Сохранить оригинал"
                    })
                    .size(13)
                    .width(Fill),
                    crate::ui::tooltip::hint(
                        fine(if let Some(bytes) = p.plan.rejected_size(id) {
                            inspector::size_reason(a.bytes, bytes).into()
                        } else if p.plan.has(id) {
                            format!("+ {}", kb(diff))
                        } else {
                            "Без сжатия".into()
                        }),
                        if p.plan.has(id) {
                            "Дополнительное место на диске с учётом блоков по 4 КБ"
                        } else {
                            "Можно снять защиту для копии. Для сжатия измените профиль."
                        },
                        iced::widget::tooltip::Position::Top
                    )
                ]
                .spacing(9)
                .align_y(Center);
                detail = detail.push(
                    button(content)
                        .width(Fill)
                        .padding(11)
                        .on_press(msg(Event::Click(Keep(id))))
                        .style(move |theme, status| {
                            let hover =
                                matches!(status, button::Status::Hovered | button::Status::Pressed);
                            button::Style {
                                background: Some(
                                    if kept {
                                        accent.scale_alpha(if hover { 0.16 } else { 0.10 })
                                    } else if hover {
                                        soft
                                    } else {
                                        Color::TRANSPARENT
                                    }
                                    .into(),
                                ),
                                text_color: if kept { accent } else { theme.palette().text },
                                border: iced::border::rounded(9)
                                    .width(if focused { 2. } else { 1. })
                                    .color(if kept || focused {
                                        accent.scale_alpha(0.7)
                                    } else {
                                        storage_panel(theme).border.color
                                    }),
                                ..Default::default()
                            }
                        }),
                );
            }
        }
        let middle: El = if p.ids.is_empty() {
            container(fine("В библиотеке нет фотографий или обложек.".into()))
                .center_x(Fill)
                .center_y(160)
                .into()
        } else {
            row![
                rail,
                rule::vertical(1),
                container(detail)
                    .padding(iced::Padding {
                        left: 16.,
                        ..Default::default()
                    })
                    .width(Fill)
            ]
            .height(height)
            .into()
        };
        let sizes = p.plan.sizes(&p.inv, keep);
        let total = sizes.iter().sum::<u64>();
        let extra = keep.iter().map(|&id| p.plan.extra(&p.inv, id)).sum::<u64>();
        let over = limit > 0 && total > limit;
        let color = if over {
            if light {
                Color::from_rgb8(148, 72, 0)
            } else {
                Color::from_rgb8(255, 184, 101)
            }
        } else {
            accent
        };
        let mut estimate = column![
            fine(if over {
                "Лимит превышен".into()
            } else {
                "Оценка копии".into()
            }),
            row![
                strong(mb(total)),
                fine(if limit == 0 {
                    "без лимита".into()
                } else {
                    format!("из {}", limit::label(limit))
                })
            ]
            .align_y(Center)
            .spacing(5)
        ]
        .spacing(3);
        if limit > 0 {
            let width = (total as f32 / limit as f32).min(1.) * 148.;
            estimate = estimate.push(
                container(
                    container(Space::new())
                        .width(width)
                        .height(5)
                        .style(move |_| badge(color, 3.)),
                )
                .width(148)
                .height(5)
                .style(move |_| badge(muted.scale_alpha(0.24), 3.)),
            )
        }
        let footer = row![
            column![
                fine(format!("Выбрано вручную · {}", keep.len())),
                strong(format!("+ {}", kb(extra))).color(accent)
            ]
            .spacing(3),
            space(),
            estimate
        ]
        .align_y(Center);
        let window = column![
            container(header).padding([16, 19]),
            rule::horizontal(1),
            container(middle).padding(16),
            rule::horizontal(1),
            container(footer).padding([16, 19])
        ];
        self.backdrop_with(
            container(window)
                .width(688)
                .style(|theme| {
                    let mut s = storage_panel(theme);
                    s.border.radius = 16.into();
                    s
                })
                .into(),
            msg(Event::Click(Details)),
        )
    }
}
