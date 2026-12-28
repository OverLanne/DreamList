use super::activity::{Activity, Kind};
use super::*;
mod finish;
mod inspector_view;
use Click::*;
use iced::{
    Alignment::Center,
    Color, Length, Rectangle,
    advanced::{Layout, Widget, layout, mouse, renderer, widget::Tree},
    widget::{Space, checkbox, column, rule, slider, svg},
};
type El<'a> = Element<'a, Message>;
fn reveal(w: &Wizard, row: usize, child: impl Into<El<'static>>) -> El<'static> {
    motion(MotionFx::WizardRow(w.reveal, Some(row)), child)
}
const WHITE: Color = Color::WHITE;
fn mb(bytes: u64) -> String {
    format!("{:.2} МБ", bytes as f64 / 1e6).replace('.', ",")
}
fn kb(bytes: u64) -> String {
    format!("{:.1} КБ", bytes as f64 / 1e3).replace('.', ",")
}
// Avoid displaying identical rounded sizes for distinct byte counts.
fn comparison_sizes(original: u64, candidate: u64) -> (String, String) {
    if kb(original) == kb(candidate) {
        (format!("{original} Б"), format!("{candidate} Б"))
    } else {
        (kb(original), kb(candidate))
    }
}
fn profile(group: usize, i: usize) -> String {
    let (edge, q) = store::OPTIONS[group][i];
    if i == 0 {
        "Как сейчас".into()
    } else {
        format!("{edge} px · Q{q}")
    }
}
fn badge(color: Color, r: f32) -> container::Style {
    container::Style {
        background: Some(color.into()),
        border: iced::border::rounded(r),
        ..Default::default()
    }
}
fn icon(i: Icon, c: Color) -> El<'static> {
    i.view()
        .width(17)
        .height(17)
        .style(move |_, _| svg::Style { color: Some(c) })
        .into()
}
fn strong(s: impl Into<String>) -> iced::widget::Text<'static> {
    text(s.into()).size(14).font(iced::Font {
        weight: iced::font::Weight::Bold,
        ..crate::ui::fonts::FAMILY
    })
}
fn space() -> Space {
    Space::new().width(Fill)
}
fn field(
    loading: bool,
    title: String,
    field: usize,
    value: usize,
    values: Vec<String>,
    custom: Option<&str>,
) -> El<'static> {
    let selected = values[value].clone();
    let options = values.clone();
    let mut controls = row![].spacing(6).align_y(Center);
    if let Some(input) = custom {
        controls = controls.push(motion(
            MotionFx::Invalid(limit::parse(input).is_none()),
            text_input("МБ", input)
                .id("compact-limit")
                .size(13)
                .padding(9)
                .style(tokens::input)
                .on_input_maybe((!loading).then_some(|s| msg(Event::CustomLimit(s)))),
        ));
    }
    column![
        text(title)
            .size(12)
            .style(move |theme: &iced::Theme| iced::widget::text::Style {
                color: loading.then(|| theme.palette().text.scale_alpha(0.56))
            }),
        controls.push(motion(
            MotionFx::Menu,
            pick_list(values, Some(selected), move |s| msg(Event::Choice(
                field,
                options.iter().position(|x| x == &s).unwrap()
            )))
            .width(Fill)
            .text_size(13)
            .padding(9)
            .style(move |theme, status| {
                let mut st = tokens::dropdown(theme, status);
                if loading {
                    st.text_color = st.text_color.scale_alpha(0.56);
                    st.handle_color = st.handle_color.scale_alpha(0.56);
                    st.border.color = st.border.color.scale_alpha(0.56);
                }
                st
            })
            .menu_style(tokens::dropdown_menu)
        ))
    ]
    .spacing(5)
    .width(Fill)
    .into()
}
struct Compare {
    sample: Arc<Sample>,
    split: Option<u8>,
    zoom: bool,
    height: f32,
}
impl Widget<Message, iced::Theme, iced::Renderer> for Compare {
    fn size(&self) -> Size<Length> {
        Size::new(Fill, self.height.into())
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Fill, self.height)
    }
    fn draw(
        &self,
        _: &Tree,
        r: &mut iced::Renderer,
        _: &iced::Theme,
        _: &renderer::Style,
        l: Layout<'_>,
        _: mouse::Cursor,
        v: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        let b = l.bounds();
        let Some(clip) = b.intersection(v) else {
            return;
        };
        let x = b.x
            + self
                .split
                .map_or(b.width, |cut| 14. + (b.width - 28.) * f32::from(cut) / 100.);
        let mut draw = |p: &Picture, rect: Rectangle| {
            if let Some(region) = rect.intersection(&clip) {
                r.with_layer(region, |r| {
                    iced::widget::image::draw(
                        r,
                        l,
                        &p.handle,
                        None,
                        10.into(),
                        if self.zoom {
                            iced::ContentFit::Cover
                        } else {
                            iced::ContentFit::Contain
                        },
                        Default::default(),
                        Default::default(),
                        1.,
                        if self.zoom { 1.65 } else { 1. },
                    )
                });
            }
        };
        draw(
            &self.sample.before,
            Rectangle {
                width: x - b.x,
                ..b
            },
        );
        if let (Some(_), Some(after)) = (self.split, &self.sample.after) {
            draw(
                after,
                Rectangle {
                    x,
                    width: b.width - (x - b.x),
                    ..b
                },
            );
            r.with_layer(clip, |r| {
                r.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: x - 1.,
                            width: 2.,
                            ..b
                        },
                        ..Default::default()
                    },
                    WHITE,
                )
            });
        }
    }
}
impl Shell {
    fn compact_btn(
        &self,
        c: Click,
        label: &str,
        glyph: Option<Icon>,
        primary: bool,
        enabled: bool,
    ) -> El<'static> {
        let focused = enabled && self.keyboard_focus && self.focus == Some(focus(c));
        let light = self.light_theme;
        let glass = c == Zoom;
        let color = if glass {
            WHITE
        } else if primary {
            if light {
                tokens::ON_GREEN
            } else {
                Color::from_rgb8(7, 28, 23)
            }
        } else {
            tokens::muted(light)
        };
        let ink = if enabled {
            color
        } else if primary {
            tokens::muted(light)
        } else {
            color.scale_alpha(0.55)
        };
        let mut content = row![].spacing(6).align_y(Center);
        if let Some(i) = glyph {
            content = content.push(icon(i, ink))
        }
        if !label.is_empty() {
            content = content.push(text(label.to_owned()).size(13))
        }
        button(content)
            .padding(
                if matches!(c, Prev | Next | Edit(_)) || c == Close && !primary {
                    [6, 7]
                } else {
                    [9, 12]
                },
            )
            .on_press_maybe(enabled.then(|| msg(Event::Click(c))))
            .style(move |theme, status| {
                let mut st = tokens::control(theme, status, false, focused);
                let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
                st.text_color = ink;
                if primary || glass {
                    let bg = if glass {
                        Color::from_rgb8(18, 18, 24)
                    } else if light {
                        tokens::action_fill(theme, status)
                    } else {
                        green(light)
                    };
                    st.background = Some(
                        bg.scale_alpha(if !enabled {
                            if primary { 0.12 } else { 0.35 }
                        } else if hover {
                            0.9
                        } else if glass {
                            0.82
                        } else {
                            1.
                        })
                        .into(),
                    );
                    st.border.radius = if glass { 22.into() } else { 9.into() };
                } else if !hover {
                    st.background = None
                }
                st
            })
            .into()
    }
    pub(in crate::app::shell::storage_manager) fn wizard_view(&self, w: &Wizard) -> El<'static> {
        let light = self.light_theme;
        let accent = green(light);
        let loading = w.busy == Some(PREVIEW);
        let opening = w.busy == Some(OPENING);
        let checking = w.busy == Some(CHECK);
        let animate = self.motion_enabled();
        let started = w.started.unwrap_or_else(Instant::now);
        let activity = |kind| {
            Activity {
                kind,
                started,
                animate,
                color: accent,
            }
            .element()
        };
        let indicator = || {
            container(activity(Kind::Ring))
                .center(40)
                .style(move |_| badge(accent.scale_alpha(0.11), 12.))
        };
        let muted = tokens::muted(light);
        let soft = if light {
            tokens::FIELD
        } else {
            Color::from_rgb8(27, 27, 32)
        };
        let warn = if light {
            Color::from_rgb8(137, 80, 12)
        } else {
            Color::from_rgb8(247, 187, 113)
        };
        let fine = |s: String| text(s).color(muted).size(12);
        let logo = |i| {
            container(icon(i, accent))
                .center(38)
                .style(move |_| badge(accent.scale_alpha(0.11), 11.))
        };
        let note = |s: String, bad: bool| {
            let c = if bad { warn } else { muted };
            container(
                row![
                    icon(if bad { Icon::Warning } else { Icon::Shield }, c),
                    text(s).size(13).color(c)
                ]
                .spacing(9),
            )
            .width(Fill)
            .padding(12)
            .style(move |_| badge(soft, 10.))
        };
        let lossy = w.profiles != [0, 0];
        let quality = if lossy {
            "WebP · с потерями"
        } else {
            "Исходное качество"
        };
        let btn = |c, s: &str, i, p, en| {
            self.compact_btn(c, s, i, p, en && (w.busy.is_none() || c == Close))
        };
        let head = row![
            logo(Icon::Archive),
            column![
                fine("Хранилище / DreamList".into()),
                strong("Компактная копия").size(20)
            ]
            .width(Fill)
            .spacing(2),
            container(
                text(quality)
                    .size(12)
                    .color(if lossy { accent } else { muted })
            )
            .padding([5, 10])
            .style(move |_| badge(soft, 16.)),
            btn(Close, "", Some(Icon::Close), false, true)
        ]
        .spacing(10)
        .align_y(Center);
        if let Some(done) = &w.done {
            return self.completion_panel(w, done, head.into());
        }
        let mut steps = row![].spacing(10).align_y(Center);
        for (i, label) in ["Профиль", "Проверка", "Копия"].into_iter().enumerate()
        {
            let past = i < w.step;
            let current = w.step == i;
            let fg = if past || current { accent } else { muted };
            if i == 1 && checking {
                steps = steps.push(activity(Kind::Connector))
            } else if i > 0 {
                steps = steps.push(motion(
                    MotionFx::WizardLine(past || current, accent),
                    container(Space::new())
                        .width(Fill)
                        .height(2)
                        .style(move |_| badge(muted.scale_alpha(0.22), 1.)),
                ));
            }
            let number: El = if past {
                icon(Icon::Check, accent)
            } else {
                text((i + 1).to_string())
                    .size(12)
                    .color(if current {
                        if light { WHITE } else { Color::BLACK }
                    } else {
                        fg
                    })
                    .into()
            };
            let circle = container(number).center(26).style(move |_| {
                badge(
                    if past {
                        accent.scale_alpha(0.13)
                    } else if current {
                        accent
                    } else {
                        soft
                    },
                    12.,
                )
            });
            let focused = self.keyboard_focus && self.focus == Some(focus(Step(i)));
            steps = steps.push(
                button(
                    row![circle, text(label).color(fg).size(13)]
                        .spacing(7)
                        .align_y(Center),
                )
                .padding([4, 0])
                .style(move |theme, s| {
                    let mut st = tokens::control(theme, s, false, focused);
                    st.background = None;
                    if !focused {
                        st.border = Default::default()
                    }
                    st
                })
                .on_press_maybe(
                    (w.allowed(i) && w.busy.is_none()).then(|| msg(Event::Click(Step(i)))),
                ),
            );
        }
        let page_height = (self.size.height - 249.).min(613.);
        let mut body = column![].width(Fill).spacing(14);
        // Reserve the same slot after timeout. The notification can slide
        // out without covering the size meter, inputs or navigation buttons.
        let toast = || -> El<'static> {
            let content: El<'static> = if let Some((message, end)) = &self.settings_notice
                && self.activity_notice.is_none()
                && w.details.is_none()
                && w.hint() == Some(message.as_str())
            {
                motion(
                    MotionFx::Notice(*end, message.clone()),
                    container(
                        container(
                            row![
                                icon(
                                    if w.limit_bytes().is_none() {
                                        Icon::Warning
                                    } else {
                                        Icon::Shield
                                    },
                                    if w.limit_bytes().is_none() {
                                        warn
                                    } else {
                                        accent
                                    }
                                ),
                                text(message.clone()).size(12)
                            ]
                            .spacing(7)
                            .align_y(Center),
                        )
                        .id("compact-toast")
                        .padding([2, 10])
                        .style(move |_| badge(accent.scale_alpha(0.08), 9.)),
                    )
                    .center_x(Fill),
                )
            } else {
                space().into()
            };
            container(content)
                .width(Fill)
                .center_y(36)
                .clip(true)
                .into()
        };
        let mut foot = row![].align_y(Center).spacing(8);
        if let Some(busy) = w.busy.filter(|_| !loading) {
            body = body.push(
                container(
                    column![
                        if checking || opening {
                            motion(MotionFx::Review(w.style), activity(Kind::Review(w.style)))
                        } else {
                            indicator().into()
                        },
                        strong(if checking && w.cancel.load(Ordering::Relaxed) {
                            "Отменяем проверку…"
                        } else {
                            busy
                        })
                    ]
                    .spacing(12)
                    .align_x(Center),
                )
                .center_x(Fill)
                .center_y(page_height - 24.),
            );
            foot = foot.push(space()).push(btn(
                Close,
                "Отмена",
                None,
                false,
                !w.cancel.load(Ordering::Relaxed),
            ));
        } else if let Some(inv) = &w.inv {
            let base = inv.sizes.iter().sum::<u64>();
            let sizes = w.sizes(inv);
            let total = sizes.iter().sum::<u64>();
            let budget = w.limit_bytes();
            let valid = budget.is_some();
            let limit = budget.unwrap_or_default();
            let over = w.plan.is_some() && limit != 0 && total > limit;
            let impact = if lossy {
                format!(
                    "−{} · {:.0}%",
                    mb(base - total),
                    (base - total) as f64 * 100. / base.max(1) as f64
                )
            } else {
                "Без изменений".into()
            };
            let meter = || {
                let mut bar = row![].height(10).spacing(2);
                for (n, color) in sizes.into_iter().chain([base - total]).zip([
                    accent,
                    Color::from_rgb8(88, 138, 227),
                    muted,
                    muted.scale_alpha(0.23),
                ]) {
                    if n > 0 {
                        bar = bar.push(
                            container(Space::new())
                                .height(10)
                                .width(Length::FillPortion(
                                    (n.saturating_mul(10000) / base.max(1)).max(1) as u16,
                                ))
                                .style(move |_| badge(color, 2.)),
                        )
                    }
                }
                bar
            };
            let back = btn(
                Step(w.step.saturating_sub(1)),
                "Назад",
                Some(Icon::Earlier),
                false,
                true,
            );
            if w.step == 0 {
                // Keep the meter and its legend together at the default window height.
                let compact = page_height < 540.;
                body = body.spacing(if compact { 4 } else { 7 });
                let preview_height =
                    (page_height - if compact { 286. } else { 304. }).clamp(88., 270.);
                let mut tabs = row![].spacing(4).align_y(Center);
                for (g, label) in ["Заметки", "Обложки"].into_iter().enumerate() {
                    let selected = g == w.group;
                    let color = if selected { accent } else { muted };
                    let focused =
                        self.keyboard_focus && !loading && self.focus == Some(focus(Group(g)));
                    let color = if loading {
                        color.scale_alpha(0.56)
                    } else {
                        color
                    };
                    tabs = tabs.push(
                        button(
                            row![
                                icon(if g == 0 { Icon::Cover } else { Icon::Play }, color),
                                text(label).size(14).style(move |t: &iced::Theme| {
                                    iced::widget::text::Style {
                                        color: Some(if selected && !loading {
                                            t.palette().text
                                        } else {
                                            color
                                        }),
                                    }
                                })
                            ]
                            .spacing(6)
                            .align_y(Center),
                        )
                        .on_press_maybe((!loading).then(|| msg(Event::Click(Group(g)))))
                        .padding([8, 10])
                        .style(move |t, s| {
                            let mut st = tokens::control(t, s, false, focused);
                            st.background = None;
                            if !focused {
                                st.border = Default::default();
                            }
                            st
                        }),
                    );
                }
                body = body.push(reveal(
                    w,
                    0,
                    row![motion(MotionFx::Rail(w.group), tabs), space()]
                        .spacing(7)
                        .align_y(Center)
                        .push(
                            strong(format!("{}{}", if lossy { "≈ " } else { "" }, mb(total)))
                                .color(if over { warn } else { accent }),
                        )
                        .push(fine(if limit == 0 {
                            "на диске".into()
                        } else {
                            format!("из {}", limit::label(limit))
                        })),
                ));
                let mut hint: El = Space::new().height(36).into();
                let current = w.id();
                let shown = if loading {
                    w.displayed.map(|(id, _, _)| id)
                } else {
                    current
                };
                if let (Some(sample), Some(id)) = (&w.sample, shown) {
                    let a = &inv.assets[id];
                    let kept = w.keep.contains(&id);
                    let after = sample.after.as_ref().filter(|_| !kept);
                    let mut stage = stack![motion(
                        MotionFx::Photo(format!("sample-{id}")),
                        Element::new(Compare {
                            sample: sample.clone(),
                            split: after.map(|_| w.cut),
                            height: preview_height,
                            zoom: w.zoom
                        })
                    )];
                    let stamp = |s: String| {
                        container(text(s).size(11).color(WHITE))
                            .padding([5, 9])
                            .style(|_| badge(Color::BLACK.scale_alpha(0.68), 6.))
                    };
                    let (x, y) = sample.before.size;
                    let mut stamps = row![
                        stamp(if after.is_some() {
                            "До".into()
                        } else {
                            format!("Оригинал · {x} × {y}")
                        }),
                        space()
                    ];
                    if after.is_some() {
                        stamps = stamps.push(stamp("После".into()));
                        stage = stage.push(
                            slider(0..=100, w.cut, |x| msg(Event::Cut(x)))
                                .height(preview_height)
                                .style(|theme, s| {
                                    let mut style =
                                        slider::default(theme, s).with_circular_handle(14);
                                    style.rail.backgrounds =
                                        (Color::TRANSPARENT.into(), Color::TRANSPARENT.into());
                                    style.handle.background = WHITE.into();
                                    style.handle.border_width = 1.;
                                    style.handle.border_color = Color::BLACK.scale_alpha(0.2);
                                    style
                                }),
                        );
                    }
                    stage = stage.push(container(stamps).padding(10)).push(
                        container(btn(
                            Zoom,
                            if w.zoom {
                                "Целиком"
                            } else {
                                "Детали"
                            },
                            Some(if w.zoom { Icon::ZoomOut } else { Icon::ZoomIn }),
                            false,
                            true,
                        ))
                        .padding(10)
                        .align_right(Fill)
                        .align_bottom(Fill),
                    );
                    if loading {
                        stage = stage.push(opaque(
                            container(indicator())
                                .center(Fill)
                                .style(|_| badge(Color::BLACK.scale_alpha(0.57), 10.)),
                        ));
                    }
                    body = body.push(reveal(
                        w,
                        1,
                        container(stage).style(|_| badge(Color::from_rgb8(20, 20, 26), 10.)),
                    ));
                    let caption = if let Some(p) = after {
                        format!(
                            "{} × {} · {} · −{}%",
                            p.size.0,
                            p.size.1,
                            kb(p.bytes),
                            100 - p.bytes * 100 / sample.before.bytes.max(1)
                        )
                    } else if let Some(bytes) = sample.rejected_bytes {
                        let (before, after) = comparison_sizes(a.bytes, bytes);
                        format!("{before} → {after}")
                    } else if kept {
                        "Оригинал защищён".into()
                    } else if w.profiles[w.group] == 0 {
                        "Профиль «Как сейчас»".into()
                    } else {
                        "Оригинал без изменений".into()
                    };
                    let count = inv.assets.iter().filter(|a| a.group == w.group).count();
                    body = body.push(reveal(
                        w,
                        2,
                        row![
                            btn(Prev, "", Some(Icon::Earlier), false, count > 1),
                            text(format!(
                                "{} / {}",
                                if loading {
                                    w.displayed.unwrap().1
                                } else {
                                    w.indices[w.group]
                                } + 1,
                                count
                            ))
                            .size(12)
                            .color(muted),
                            btn(Next, "", Some(Icon::Next), false, count > 1),
                            text({
                                let name = if a.label.chars().count() > 26 {
                                    format!("{}…", a.label.chars().take(25).collect::<String>())
                                } else {
                                    a.label.clone()
                                };
                                if sample.rejected_bytes.is_some() {
                                    name
                                } else {
                                    format!("{name} · {}", kb(a.bytes))
                                }
                            })
                            .color(if loading {
                                muted.scale_alpha(0.55)
                            } else {
                                muted
                            })
                            .height(17)
                            .wrapping(iced::widget::text::Wrapping::None)
                            .size(12)
                            .width(Fill),
                            text(caption).size(12).color(if loading {
                                muted.scale_alpha(0.55)
                            } else if after.is_some() {
                                accent
                            } else {
                                muted
                            })
                        ]
                        .spacing(6)
                        .align_y(Center),
                    ));
                    let enabled = !loading && w.can_toggle_original(id);
                    let checked = kept;
                    let focused =
                        enabled && self.keyboard_focus && self.focus == Some(focus(Keep(id)));
                    let tone = if !enabled {
                        muted.scale_alpha(0.78)
                    } else if kept {
                        accent
                    } else {
                        muted
                    };
                    let delta = match (&sample.after, sample.rejected_bytes) {
                        (Some(p), _) => format!(
                            "{} {}",
                            if kept {
                                "К размеру копии +"
                            } else {
                                "Экономия"
                            },
                            kb(store::disk(a.bytes).saturating_sub(store::disk(p.bytes)))
                        ),
                        (_, Some(bytes)) => inspector::size_reason(a.bytes, bytes).to_owned(),
                        _ if w.profiles[w.group] == 0 => "Выберите профиль сжатия".to_owned(),
                        _ => "Нет подходящей замены".to_owned(),
                    };
                    let mark = container(if checked {
                        icon(
                            Icon::Check,
                            if enabled {
                                if light { WHITE } else { Color::BLACK }
                            } else {
                                tone
                            },
                        )
                    } else {
                        Space::new().into()
                    })
                    .center(18)
                    .style(move |_| container::Style {
                        background: Some(
                            if enabled && checked {
                                accent
                            } else {
                                Color::TRANSPARENT
                            }
                            .into(),
                        ),
                        border: iced::border::rounded(5).width(1.3).color(tone),
                        ..Default::default()
                    });
                    hint = button(
                        row![
                            motion(MotionFx::Check(checked), mark),
                            text("Сохранить оригинал этого файла").size(13),
                            space(),
                            text(delta).size(12).color(tone)
                        ]
                        .align_y(Center)
                        .spacing(9),
                    )
                    .padding([8, 11])
                    .height(36)
                    .width(Fill)
                    .on_press_maybe(enabled.then(|| msg(Event::Click(Keep(id)))))
                    .style(move |theme, status| {
                        let hover =
                            matches!(status, button::Status::Hovered | button::Status::Pressed);
                        let active = enabled && (kept || hover);
                        button::Style {
                            background: Some(
                                if active {
                                    accent.scale_alpha(if hover { 0.14 } else { 0.09 })
                                } else {
                                    soft
                                }
                                .into(),
                            ),
                            border: iced::border::rounded(9)
                                .width(if focused { 2. } else { 1. })
                                .color(if focused {
                                    accent
                                } else if active {
                                    accent.scale_alpha(0.4)
                                } else {
                                    Color::TRANSPARENT
                                }),
                            text_color: if active {
                                accent
                            } else if enabled {
                                theme.palette().text
                            } else {
                                tone
                            },
                            ..Default::default()
                        }
                    })
                    .into();
                } else if loading {
                    body = body
                        .push(reveal(
                            w,
                            1,
                            container(indicator())
                                .center_x(Fill)
                                .center_y(preview_height)
                                .style(move |_| badge(soft, 10.)),
                        ))
                        .push(Space::new().height(29));
                } else {
                    body = body.push(reveal(
                        w,
                        1,
                        container(
                            row![
                                btn(Prev, "", Some(Icon::Earlier), false, current.is_some()),
                                fine("Нет доступных изображений для сравнения".into()),
                                btn(Next, "", Some(Icon::Next), false, current.is_some())
                            ]
                            .spacing(12)
                            .align_y(Center),
                        )
                        .center_x(Fill)
                        .center_y(preview_height)
                        .style(move |_| badge(soft, 10.)),
                    ))
                }
                let custom = (w.limit == limit::CUSTOM).then_some(w.custom_limit.as_str());
                let mut choices = LIMITS
                    .map(|n| {
                        if n == 0 {
                            "Без лимита".into()
                        } else {
                            limit::label(n)
                        }
                    })
                    .to_vec();
                choices.push("Свой…".into());
                let limit_title = if custom.is_none() {
                    "Лимит на диске"
                } else {
                    "Лимит на диске · МБ"
                };
                let mut fields = row![field(
                    loading,
                    limit_title.into(),
                    0,
                    w.limit,
                    choices,
                    custom
                )]
                .spacing(10);
                for (g, title) in ["Фото", "Обложки"].into_iter().enumerate() {
                    fields = fields.push(field(
                        loading,
                        format!("{title} · {}", inv.counts[g]),
                        g + 1,
                        w.profiles[g],
                        (0..4).map(|i| profile(g, i)).collect(),
                        None,
                    ))
                }
                let fields: El = if loading {
                    stack![fields, opaque(Space::new().width(Fill).height(Fill))].into()
                } else {
                    fields.into()
                };
                let mut legend = row![].spacing(14).align_y(Center);
                for (i, (label, color)) in [
                    ("Фото", accent),
                    ("Обложки", Color::from_rgb8(88, 138, 227)),
                    ("Прочее", muted),
                ]
                .into_iter()
                .enumerate()
                {
                    legend = legend.push(
                        row![
                            container(Space::new())
                                .width(8)
                                .height(8)
                                .style(move |_| badge(color, 4.)),
                            fine(format!("{label} · {}", mb(sizes[i])))
                        ]
                        .align_y(Center)
                        .spacing(5),
                    );
                }
                body = body
                    .push(reveal(w, 2, hint))
                    .push(reveal(w, 3, fields))
                    .push(reveal(
                        w,
                        4,
                        row![
                            fine(format!("Сейчас · {}", mb(base))),
                            space(),
                            btn(
                                Example,
                                if w.limit == 0 {
                                    "Пример до 95 МБ"
                                } else {
                                    "Подобрать под лимит"
                                },
                                Some(Icon::Settings),
                                false,
                                valid
                            )
                        ]
                        .align_y(Center),
                    ))
                    .push(reveal(w, 4, column![meter(), legend].spacing(7)));
                foot = foot
                    .push(btn(
                        Reset,
                        "Как сейчас",
                        Some(Icon::Reset),
                        false,
                        lossy || w.limit != 0,
                    ))
                    .push(toast())
                    .push(btn(
                        Step(1),
                        "Проверить",
                        Some(Icon::Next),
                        true,
                        w.allowed(1),
                    ));
            } else if w.step == 1 {
                let margin = if limit == 0 {
                    "Без лимита".into()
                } else if total <= limit {
                    format!("Запас {}", mb(limit - total))
                } else {
                    format!("Сверх лимита {}", mb(total - limit))
                };
                let stat = |s: &str, n, c| {
                    column![fine(s.to_string()), strong(mb(n)).size(23).color(c)].spacing(4)
                };
                let summary = column![
                    row![
                        stat("Сейчас на диске", base, muted),
                        space(),
                        icon(Icon::Next, muted),
                        space(),
                        stat("Оценка копии", total, accent)
                    ]
                    .align_y(Center),
                    meter(),
                    row![
                        strong(impact).color(accent),
                        space(),
                        text(margin).size(12).color(if over { warn } else { muted })
                    ]
                ]
                .spacing(12);
                body = body.push(reveal(
                    w,
                    0,
                    container(summary)
                        .padding(14)
                        .style(move |_| badge(soft, 12.)),
                ));
                let mut items = column![].spacing(10);
                for (i, label) in ["Фото заметок", "Обложки", "Прочие данные"]
                    .into_iter()
                    .enumerate()
                {
                    if i > 0 {
                        items = items.push(rule::horizontal(1))
                    }
                    let mut line = row![].spacing(10).align_y(Center);
                    let (title, detail) = if i < 2 {
                        if let Some(handle) = w.thumbs[i].as_ref().or_else(|| {
                            w.sample
                                .as_ref()
                                .filter(|_| w.group == i)
                                .map(|s| &s.before.handle)
                        }) {
                            line = line.push(crate::ui::poster::Poster {
                                handle: handle.clone(),
                                size: Size::new(48., 54.),
                                fit: iced::ContentFit::Cover,
                                radius: 6.,
                            });
                        } else {
                            line = line.push(logo(if i == 0 { Icon::Cover } else { Icon::Play }));
                        }
                        (
                            format!("{label} · {}", inv.counts[i]),
                            if w.profiles[i] == 0 {
                                "Исходное качество".into()
                            } else {
                                format!("WebP · {}", profile(i, w.profiles[i]))
                            },
                        )
                    } else {
                        (
                            label.into(),
                            "Превью, история, связи, архивы и служебные файлы".into(),
                        )
                    };
                    line = line
                        .push(column![strong(title), fine(detail)].width(Fill).spacing(4))
                        .push(
                            column![
                                strong(mb(sizes[i])),
                                fine(if sizes[i] < inv.sizes[i] {
                                    format!("−{}", mb(inv.sizes[i] - sizes[i]))
                                } else {
                                    "Без изменений".into()
                                })
                            ]
                            .align_x(iced::Alignment::End)
                            .spacing(4),
                        );
                    if i < 2 {
                        line = line.push(btn(Edit(i), "", Some(Icon::Edit), false, true))
                    }
                    items = items.push(reveal(w, i + 1, line));
                }
                let count = w
                    .plan
                    .as_ref()
                    .map_or(0, |p| p.exception_count(inv, &w.keep));
                let extra = row![
                    strong(format!("Исключения · {count}")),
                    space(),
                    btn(Details, "Подробнее", Some(Icon::ChevronRight), false, true)
                ]
                .align_y(Center);
                body = body
                    .push(container(items).padding(14).style(storage_panel))
                    .push(reveal(
                        w,
                        4,
                        container(extra).padding(12).style(storage_panel),
                    ));
                if over {
                    body = body.push(note(
                        "Лимит превышен. Можно продолжить или изменить профиль и исключения."
                            .into(),
                        true,
                    ))
                }
                foot = foot.push(back).push(toast()).push(btn(
                    Step(2),
                    "К размещению",
                    Some(Icon::Next),
                    true,
                    true,
                ));
            } else {
                let replacing = w.replacing();
                // Choosing the library directly has no editable child name.
                // Keep the layout stable while the disk check is pending.
                let direct = w.folder.as_ref() == Some(&inv.root);
                let source = column![
                    fine(format!("Исходная библиотека · {}", mb(base))),
                    strong(inv.root.display().to_string())
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                ]
                .width(Fill)
                .spacing(4);
                let dest = column![
                    fine("Куда сохранить".into()),
                    strong(if direct {
                        "В текущую папку".into()
                    } else {
                        w.folder
                            .as_ref()
                            .map_or_else(|| "Выберите папку".into(), |p| p.display().to_string())
                    })
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                ]
                .spacing(4)
                .width(Fill);
                let route = column![
                    reveal(w, 0, row![logo(Icon::Folder), source].spacing(12)),
                    reveal(w, 0, container(icon(Icon::Down, muted)).center_x(38)),
                    reveal(
                        w,
                        1,
                        row![
                            logo(Icon::FolderPlus),
                            dest,
                            btn(
                                Folder,
                                if w.folder.is_some() {
                                    "Изменить…"
                                } else {
                                    "Выбрать…"
                                },
                                None,
                                false,
                                true
                            )
                        ]
                        .align_y(Center)
                        .spacing(12)
                    ),
                ]
                .spacing(9);
                let pair = |s: &'static str, v: String| {
                    row![text(s).size(13), space(), strong(v)].align_y(Center)
                };
                let mut summary = column![
                    pair("Копия на диске", format!("≈ {}", mb(total))),
                    pair("Качество", quality.into()),
                    pair(
                        "Исходная библиотека",
                        if replacing {
                            "В ZIP-архив".into()
                        } else {
                            "Без изменений".into()
                        }
                    ),
                ]
                .spacing(10);
                if over {
                    summary = summary.push(
                        text(format!(
                            "Превышение лимита на {}. Копия будет создана полностью.",
                            mb(total - limit)
                        ))
                        .size(13)
                        .color(warn),
                    );
                }
                let disk_note = if replacing {
                    fine(format!(
                        "Для замены нужно около {} свободного места. Новый ZIP не входит в размер копии.",
                        mb(store::replacement_space(inv))
                    ))
                } else {
                    fine(format!(
                        "Для записи и временных файлов нужно {}. На одном диске обе папки займут около {}.",
                        mb(store::required(inv)),
                        mb(base + total)
                    ))
                };
                if let Some((_, free)) = &w.dest {
                    summary = summary.push(pair("Свободно на диске", mb(*free)))
                }
                body = body.push(container(route).padding(14).style(storage_panel));
                if !direct {
                    body = body.push(reveal(
                        w,
                        2,
                        column![
                            text("Имя новой папки").size(12),
                            text_input("Имя папки", &w.name)
                                .on_input(|n| msg(Event::Name(n)))
                                .size(14)
                                .padding(10)
                                .style(tokens::input)
                        ]
                        .spacing(6),
                    ));
                }
                // Show validation results next to the selected path, above the
                // size summary which can scroll below the fold in small windows.
                if let Some(err) = &w.error {
                    body = body.push(self.confirm_warning(err.clone(), Tone::Danger));
                } else if replacing {
                    let warning = "DreamList проверит и откроет новую библиотеку по прежнему пути, затем удалит старую рабочую папку.";
                    body = body.push(reveal(w, 2, text(warning).size(13).color(warn)));
                } else if w.folder.is_some() && w.dest.is_none() {
                    body = body.push(fine("Проверяем расположение…".into()));
                }
                body = body
                    .push(reveal(
                        w,
                        3,
                        container(summary)
                            .padding(14)
                            .style(move |_| badge(soft, 12.)),
                    ))
                    .push(reveal(w, 4, disk_note));
                let notice = if replacing {
                    container(
                        row![
                            icon(Icon::Archive, accent),
                            text("Оригинал сохранится в ZIP-архиве")
                                .size(12)
                                .color(muted)
                        ]
                        .align_y(Center)
                        .spacing(7),
                    )
                    .center_x(Fill)
                    .center_y(36)
                    .into()
                } else {
                    toast()
                };
                foot = foot.push(back).push(notice).push(btn(
                    w.create_button(),
                    if replacing {
                        "Заменить библиотеку"
                    } else if over {
                        "Создать сверх лимита"
                    } else {
                        "Создать копию"
                    },
                    Some(Icon::FolderPlus),
                    true,
                    w.can_create(),
                ));
            }
        }
        if let Some(err) = &w.error
            && (w.step != 2 || w.inv.is_none())
        {
            body = body.push(self.confirm_warning(err.clone(), Tone::Danger))
        }
        let content = column![
            container(head).padding([14, 18]),
            rule::horizontal(1),
            container(steps).padding(iced::Padding {
                top: 12.,
                right: 18.,
                bottom: 4.,
                left: 18.
            }),
            scrollable(container(body).width(Fill).padding([10, 18]))
                .id("compact-page")
                .height(page_height),
            rule::horizontal(1),
            container(foot).id("compact-footer").padding([13, 18])
        ];
        let base = self.backdrop_with(
            container(content)
                .width((self.size.width - 48.).min(712.))
                .max_height(self.size.height - 48.)
                .style(|t| {
                    let mut style = storage_panel(t);
                    style.border.radius = 16.into();
                    style
                })
                .into(),
            Message::Dismiss,
        );
        let mut layers = stack![base];
        if let Some(panel) = &w.details {
            layers = layers.push(self.inspector_view(
                panel,
                &w.keep,
                w.limit_bytes().unwrap_or_default(),
            ));
        }
        layers.into()
    }
}
fn green(light: bool) -> Color {
    if light {
        tokens::accent(true)
    } else {
        Color::from_rgb8(58, 215, 166)
    }
}
