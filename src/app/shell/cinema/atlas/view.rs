use super::*;
use Command as Cmd;
use iced::widget::column;
use iced::widget::scrollable::Direction as Scroll;

pub(super) fn short(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    } else {
        s.to_owned()
    }
}
fn season_heading(name: &str, label: seasons::Label, limit: usize) -> String {
    let season = label.long();
    let lower = name.to_lowercase();
    let stem = [" — сезон ", " · сезон ", " - сезон ", ": сезон ", " сезон "]
        .into_iter()
        .find_map(|sep| {
            name.rsplit_once(sep)
                .or_else(|| name.rsplit_once(&sep.replace("сезон", "Сезон")))
        })
        .filter(|(_, rest)| rest.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .map_or(name, |(base, _)| base);
    if stem == name && lower.starts_with("сезон ") {
        return short(name, limit);
    }
    let available = limit.saturating_sub(season.chars().count() + 3).max(6);
    format!("{} · {season}", short(stem, available))
}

fn icon(i: Icon) -> iced::widget::Svg<'static> {
    i.view().width(16).height(16)
}
pub(super) fn tool(i: Icon, name: &str, cmd: Command) -> Element<'static, Message> {
    toolbar_icon(name, i, Action::Atlas(cmd), false, 32)
}
fn style(t: &iced::Theme, s: button::Status, on: bool) -> button::Style {
    let mut st = tokens::control(t, s, on, false);
    if on {
        st.background = Some(tokens::selected_fill(t, s == button::Status::Hovered, 0.16).into());
        st.text_color = tokens::accent(tokens::light(t));
    } else if matches!(s, button::Status::Active | button::Status::Disabled) {
        st.background = None;
        st.text_color = t.palette().text;
    }
    st
}
fn pill(i: Icon, label: &str, cmd: Command, on: bool) -> Element<'static, Message> {
    button(
        row![icon(i), text(label.to_owned()).size(13)]
            .align_y(Center)
            .spacing(7),
    )
    .padding([8, 10])
    .style(move |t, s| style(t, s, on))
    .on_press(send(cmd))
    .into()
}
fn choice(label: &str, i: Icon, cmd: Command, on: bool) -> Element<'static, Message> {
    let check: Element<'static, Message> = if on {
        icon(Icon::Check).into()
    } else {
        Space::new().width(16).into()
    };
    button(
        row![icon(i), text(label.to_owned()).size(14).width(Fill), check]
            .align_y(Center)
            .spacing(10),
    )
    .padding([9, 12])
    .width(Fill)
    .on_press(send(cmd))
    .style(move |t, s| style(t, s, on))
    .into()
}
fn strip<'a>(r: iced::widget::Row<'a, Message>, id: &'static str) -> Element<'a, Message> {
    scrollable(r)
        .id(id)
        .direction(Scroll::Horizontal(scrollbar()))
        .width(Fill)
        .into()
}
impl Shell {
    // The catalog drawer gives the heading exactly 40 px. Keep the same
    // baseline and hit area on the directory and on individual maps.
    pub(in crate::app::shell::cinema) fn atlas_heading(
        &self,
        context: &'static str,
        label: &str,
    ) -> Element<'static, Message> {
        let open = self.cinema.atlas.menu == Some(Menu::Mode);
        let title = column![
            text(context)
                .size(12)
                .line_height(iced::Pixels(13.))
                .color(tokens::accent(self.light_theme)),
            text(label.to_owned())
                .size(24)
                .line_height(iced::Pixels(26.))
                .wrapping(text::Wrapping::None),
        ]
        .spacing(1);
        let arrow = if open {
            Icon::ChevronUp
        } else {
            Icon::ChevronDown
        };
        let chevron = container(icon(arrow).style(move |theme, _| {
            let light = tokens::light(theme);
            iced::widget::svg::Style {
                color: Some(if open {
                    tokens::accent(light)
                } else {
                    tokens::muted(light)
                }),
            }
        }))
        .center(24)
        .style(move |theme| container::Style {
            background: Some(
                if open {
                    tokens::selected_fill(theme, false, 0.18)
                } else {
                    tokens::muted(tokens::light(theme)).scale_alpha(0.15)
                }
                .into(),
            ),
            border: iced::border::rounded(12),
            ..Default::default()
        });
        let extra = tokens::MODE_HEADING_OUTSET;
        let trigger = button(row![title, chevron].align_y(Center).spacing(9))
            .padding([extra, 6. + extra])
            .style(move |theme, status| button::Style {
                background: (open
                    || matches!(status, button::Status::Hovered | button::Status::Pressed))
                .then(|| tokens::muted(tokens::light(theme)).scale_alpha(0.12).into()),
                text_color: theme.palette().text,
                border: iced::border::rounded(11),
                ..Default::default()
            })
            .on_press(send(Cmd::Menu((!open).then_some(Menu::Mode))));
        // Let the hit area and menu anchor grow into the surrounding gap
        // without moving the text, category tabs or adjacent actions.
        container(self.atlas_popover(Menu::Mode, trigger.into()))
            .padding(-extra)
            .into()
    }
    pub(super) fn atlas_menu(&self, m: Menu, label: &str, size: f32) -> Element<'static, Message> {
        let open = self.cinema.atlas.menu == Some(m);
        let content = row![]
            .align_y(Center)
            .spacing(7)
            .extend((m == Menu::Order).then(|| icon(Icon::Sort).into()))
            .push(
                text(label.to_owned())
                    .size(size)
                    .wrapping(text::Wrapping::None),
            )
            .push(icon(Icon::ChevronDown));
        let trigger = button(content)
            .on_press(send(Cmd::Menu((!open).then_some(m))))
            .padding(if m == Menu::Scope { [5, 8] } else { [2, 4] })
            .style(move |t, s| style(t, s, open || m == Menu::Scope));
        self.atlas_popover(m, trigger.into())
    }
    fn atlas_popover(
        &self,
        m: Menu,
        trigger: Element<'static, Message>,
    ) -> Element<'static, Message> {
        let a = &self.cinema.atlas;
        let open = a.menu == Some(m);
        let active = a.active;
        let order = a.order;
        let scope = a.scope;
        let panel: crate::ui::sort_popup::Content<'static, Message> = Box::new(move || {
            let options = match m {
                Menu::Mode => column![
                    choice("Кинотека", Icon::Film, Cmd::Catalog, !active),
                    choice("Вселенные", Icon::Spark, Cmd::Directory, active)
                ],
                Menu::Order => iced::widget::Column::with_children(
                    [Order::Story, Order::Release, Order::Manual]
                        .into_iter()
                        .map(|o| choice(o.label(), Icon::Sort, Cmd::Order(o), order == o)),
                ),
                Menu::Scope => iced::widget::Column::with_children(
                    [
                        (SearchScope::All, Icon::Search),
                        (SearchScope::Universes, Icon::Orbit),
                        (SearchScope::Titles, Icon::Film),
                    ]
                    .into_iter()
                    .map(|(item, icon)| {
                        choice(item.label(), icon, Cmd::Scope(item), scope == item)
                    }),
                ),
            };
            container(options.spacing(3))
                .width(224)
                .padding(7)
                .style(tokens::panel)
                .into()
        });
        let enabled = !self.cinema_present()
            && self.nav.overlay.is_none()
            && self.nav.dialog.is_none()
            && a.sheet.is_none();
        crate::ui::sort_popup::anchored(
            trigger,
            enabled.then_some(panel),
            open,
            send(Cmd::Menu(None)),
            !self.motion_enabled(),
        )
    }
    pub(in crate::app::shell) fn cinema_page(&self) -> Element<'_, Message> {
        use crate::ui::effects::atlas::Plane;
        let c = &self.cinema;
        let active = c.atlas.active;
        let slide = c
            .atlas
            .slide
            .filter(|s| self.motion_enabled() && s.to_atlas == active && s.start.elapsed() < SLIDE);
        let animated = self.motion_enabled()
            && self.window_focused
            && !self.cinema_present()
            && self.nav.dialog.is_none()
            && self.nav.overlay.is_none()
            && c.atlas.sheet.is_none();
        // Keep each scrollable in its own slot through both directions of the slide.
        let blank = || -> Element<'_, Message> { Space::new().width(Fill).height(Fill).into() };
        let sky = if active || slide.is_some() {
            recovery::cosmos(self.light_theme, animated)
        } else {
            blank()
        };
        let catalog = if !active || slide.is_some() {
            self.cinema_catalog()
        } else {
            blank()
        };
        let worlds = if active || slide.is_some() {
            self.atlas_page(animated)
        } else {
            blank()
        };
        stack![
            motion(MotionFx::AtlasPlane(Plane::Sky, slide), sky),
            motion(MotionFx::AtlasPlane(Plane::Catalog, slide), catalog),
            motion(MotionFx::AtlasPlane(Plane::Atlas, slide), worlds)
        ]
        .width(Fill)
        .height(Fill)
        .clip(true)
        .into()
    }
    fn atlas_page(&self, animated: bool) -> Element<'_, Message> {
        let c = &self.cinema;
        let content = match c.universe() {
            Some(u) => self.constellation(u, animated),
            None => self.directory(),
        };
        // Offscreen snapshots are one-shot draws without an event loop.
        #[cfg(test)]
        if self.demo {
            return content;
        }
        motion(
            MotionFx::AtlasPosters(c.atlas.selection.is_none() && c.atlas.directory_offset <= 0.),
            content,
        )
    }
    fn directory(&self) -> Element<'_, Message> {
        let c = &self.cinema;
        let a = &c.atlas;
        let mut list = column![];
        let needle = a.query.trim().to_lowercase();
        let filtered: Vec<_> = c
            .universes()
            .iter()
            .filter(|u| a.scope.matches(u, &c.data, &needle))
            .collect();
        let title = row![
            self.atlas_heading("Режим просмотра", "Вселенные"),
            Space::new().width(Fill),
            directory::search(self, filtered.len())
        ]
        .align_y(Center);
        let cols = if self.size.width < 1020. { 2 } else { 3 };
        let width = (self.size.width - 44. - (cols - 1) as f32 * 14.) / cols as f32;
        let count = filtered.len().div_ceil(cols);
        let stride = directory::STRIDE;
        let offset = a
            .directory_offset
            .min((count as f32 * stride - (self.size.height - 160.)).max(0.));
        let rows = crate::ui::virtual_rows::visible(count, 0., offset, self.size.height, stride);
        for j in rows.start..rows.end {
            let group = &filtered[j * cols..((j + 1) * cols).min(filtered.len())];
            let mut r = row![].spacing(14);
            for u in group {
                r = r.push(directory::card(self, u, width));
            }
            for _ in group.len()..cols {
                r = r.push(Space::new().width(Fill))
            }
            list = list.push(container(r).height(stride));
        }
        if filtered.is_empty() {
            list = list.push(text(if a.query.is_empty() {
                "Для карты свяжите тайтлы в хронологию."
            } else {
                "Совпадений нет"
            }))
        }
        let list = if filtered.is_empty() {
            list.into()
        } else {
            rows.column(list, 0.)
        };
        let results = scrollable(list)
            .height(Fill)
            .id("universes")
            .on_scroll(|v| send(Cmd::DirectoryScroll(v.absolute_offset().y)));
        container(column![title, results].spacing(18))
            .padding(22)
            .height(Fill)
            .width(Fill)
            .into()
    }
    fn constellation<'a>(&'a self, u: &'a Universe, animated: bool) -> Element<'a, Message> {
        let c = &self.cinema;
        let a = &c.atlas;
        let light = self.light_theme;
        let accent = tokens::accent(light);
        let muted = tokens::muted(light);
        let l = graph::Layout::new(c, u, self.size.width);
        let progress = stack![
            motion(
                MotionFx::Ring(
                    u.watched as f32 / u.ids.len() as f32,
                    accent,
                    muted.scale_alpha(0.24)
                ),
                Space::new().width(32).height(32)
            ),
            container(icon(Icon::Check)).center(32)
        ];
        let pick = a.selection.unwrap_or(u.ids[0]);
        let seasons = a.detail().and_then(|id| l.seasons(id));
        // Reserve space for navigation, count, actions, spacing and the chevron.
        let available = (self.size.width - if seasons.is_some() { 592. } else { 472. }).max(80.);
        let heading = shorten_at(&u.name, available, 24.);
        let head = row![
            tool(
                Icon::Earlier,
                if a.origin.is_some() {
                    "К карточке"
                } else {
                    "Все вселенные"
                },
                Cmd::Back
            ),
            self.atlas_heading("Вселенные", heading.as_deref().unwrap_or(&u.name)),
            iced::widget::rule::vertical(1),
            progress,
            column![
                text(format!("{} / {}", u.watched, u.ids.len())).size(14),
                text("Просмотрено").size(11).color(muted)
            ],
            Space::new().width(Fill),
        ]
        .extend(seasons.map(|_| pill(Icon::Links, "Все связи", Cmd::AllLinks(pick), a.all_links)))
        .push(pill(
            Icon::Settings,
            "Настроить",
            Cmd::Configure(u.key),
            false,
        ))
        .spacing(13)
        .align_y(Center)
        .height(45);
        let mut tags = row![].spacing(6).align_y(Center);
        let mut natural = 10.;
        let widths = u.legend_widths.get_or_init(|| {
            u.branches
                .iter()
                .map(|b| measured_width(&short(&b.name, 20), 12.).ceil() + 35.)
                .collect()
        });
        for (k, b) in u.branches.iter().enumerate() {
            let tint = graph::color(b.color, light);
            let active = Some(k) == a.highlight;
            let label = short(&b.name, 20);
            let width = widths[k];
            natural += width + 6.;
            let dot = container(Space::new())
                .width(8)
                .height(8)
                .style(move |_| container::Style {
                    background: Some(tint.into()),
                    border: iced::Border::default().rounded(8),
                    ..Default::default()
                });
            let entry = button(
                row![
                    dot,
                    text(label).size(12).color(if a.hidden.contains(&k) {
                        muted
                    } else if active {
                        tint
                    } else {
                        self.theme().palette().text
                    })
                ]
                .spacing(7)
                .align_y(Center),
            )
            .width(width)
            .on_press(send(Cmd::Highlight(k)))
            .padding([7, 9])
            .style(move |t, s| style(t, s, active));
            tags = tags.push(link_hint(entry, b.name.clone()));
        }
        let legend = if natural <= self.size.width - 60. {
            container(tags)
        } else {
            let arrow = |right: bool, enabled: bool| -> Element<'static, Message> {
                if !enabled {
                    return Space::new().width(28).into();
                }
                let button = button(icon(if right { Icon::Next } else { Icon::Earlier }))
                    .padding(6)
                    .on_press(send(Cmd::PageLegend(right)))
                    .style(|t, s| style(t, s, true));
                link_hint(
                    button,
                    if right {
                        "Ещё ветки справа"
                    } else {
                        "Предыдущие ветки"
                    }
                    .to_owned(),
                )
            };
            let rail = scrollable(tags)
                .direction(Scroll::Horizontal(scrollbar().width(0).scroller_width(0)))
                .width(Fill)
                .id("atlas-legend")
                .on_scroll(|v| {
                    send(Cmd::Legend(
                        v.absolute_offset().x > 0.5,
                        v.absolute_offset_reversed().x > 0.5,
                    ))
                });
            container(
                row![
                    arrow(false, a.legend.0),
                    rail,
                    arrow(true, a.legend.1 || !a.legend.0)
                ]
                .spacing(5)
                .align_y(Center),
            )
            .width(self.size.width - 60.)
        }
        .padding([4, 8])
        .style(|t| container::Style {
            border: tokens::panel(t).border.rounded(22),
            ..tokens::panel(t)
        });
        let navigation: Element<'_, Message> = if l.max > 0. {
            row![
                tool(Icon::Earlier, "Влево", Cmd::Slide(false)),
                slider(0.0..=l.max, l.offset, |x| send(Cmd::Scroll(x)))
                    .step(1.)
                    .width(Fill),
                tool(Icon::Next, "Вправо", Cmd::Slide(true)),
            ]
            .spacing(9)
            .align_y(Center)
            .width(Fill)
            .into()
        } else {
            Space::new().width(Fill).into()
        };
        let bar = row![
            self.atlas_menu(Menu::Order, a.order.label(), 13.),
            pill(
                Icon::StackLayers,
                "Свернуть",
                Cmd::Fold,
                !a.folded.is_empty() || !a.hidden.is_empty()
            ),
            pill(Icon::Picture, "Обложки", Cmd::Covers, !a.hide_covers),
            navigation,
            tool(Icon::Minus, "Уменьшить", Cmd::Zoom(-1)),
            button(text(format!("{:.0}%", graph::scale(a.zoom) * 100.)).size(12))
                .on_press(send(Cmd::Zoom(0)))
                .style(button::text),
            tool(Icon::New, "Увеличить", Cmd::Zoom(1)),
            tool(
                Icon::Reset,
                if a.overview {
                    "Вернуться к последнему тайтлу"
                } else {
                    "Показать выбранный тайтл"
                },
                Cmd::Center
            )
        ]
        .spacing(9)
        .height(38)
        .align_y(Center);
        let inset = |e: Element<'a, Message>| container(e).padding([0, 22]).width(Fill);
        let h = graph::map_height(self.size.height, a.overview);
        let slide = |el: Element<'a, Message>| {
            if let Some(t) = a.expansion.as_ref().filter(|t| animated && t.active()) {
                motion(
                    MotionFx::AtlasExpand(
                        t.timeline(),
                        crate::ui::effects::atlas::Part::Controls(t.controls),
                    ),
                    el,
                )
            } else {
                el
            }
        };
        if a.overview {
            return container(
                column![
                    inset(head.into()),
                    graph::map(self, u, &l, h, animated),
                    slide(container(legend).center_x(Fill).height(48).into()),
                    slide(inset(bar.into()).into())
                ]
                .spacing(9),
            )
            .padding([10, 0])
            .width(Fill)
            .height(Fill)
            .into();
        }
        let t = &c.data.titles[&pick];
        let branch = match u.memberships.get(&pick).map(Vec::as_slice) {
            Some([k]) => short(&u.branches[*k].name, 26),
            Some(ids) if !ids.is_empty() => format!("Веток {}", ids.len()),
            _ => "Без ветки".into(),
        };
        let progress = progress::Progress::new(c, t);
        let episodic = progress.is_some();
        let compact = self.size.width < 1100. || a.order == Order::Manual;
        let limit = if compact { 28 } else { 48 };
        let mut heading = short(&t.name, limit);
        let mut meta = STATUSES[t.status].to_owned();
        if let Some(p) = &progress {
            if let Some(label) = c.atlas_season(pick) {
                heading = season_heading(&t.name, label, limit);
            }
            if (t.status == WATCHING || p.is_replay())
                && let Some(n) = p.next()
            {
                meta.push_str(&format!("   ·   Далее серия {n}"));
            }
        } else {
            let date = if t.premiere.is_empty() {
                &t.category
            } else {
                &t.premiere
            };
            meta = format!("{date}   ·   {meta}   ·   {branch}");
        }
        if !compact
            && !a.all_links
            && let Some(route) = l.route(c, pick)
        {
            meta.push_str(&format!("   ·   {route}"));
        }
        let mut info = row![
            self.poster(t, 39., 53., 7.),
            container(
                column![
                    text(heading)
                        .size(16)
                        .height(24)
                        .wrapping(text::Wrapping::None),
                    text(meta)
                        .size(12)
                        .color(muted)
                        .wrapping(text::Wrapping::None)
                ]
                .width(Fill)
                .spacing(3)
            )
            .clip(true)
            .width(Fill)
        ]
        .align_y(Center)
        .spacing(12);
        if let Some(parts) = l.seasons(pick) {
            let selected = parts.iter().position(|i| *i == pick).unwrap_or(0);
            let count = if compact { 3 } else { 5 };
            let std::ops::Range { start, end } = season_window(parts.len(), selected, count);
            let mut chips = row![text("Сезоны").size(12).color(muted)]
                .spacing(4)
                .align_y(Center);
            if start > 0 {
                chips = chips.push(tool(
                    Icon::Earlier,
                    "Предыдущий сезон",
                    Cmd::Select(parts[start - 1]),
                ));
            }
            for (id, label) in season_chips(c, parts, pick, count) {
                let on = id == pick;
                let chip = button(
                    container(text(label.chip()).size(13))
                        .center_x(label.width().max(28.))
                        .center_y(29),
                )
                .padding(0)
                .style(move |t, s| style(t, s, on))
                .on_press(send(Cmd::Select(id)));
                chips = chips.push(link_hint(
                    chip,
                    format!("{} · {}", label.long(), STATUSES[c.data.titles[&id].status]),
                ));
            }
            if end < parts.len() {
                chips = chips.push(tool(Icon::Next, "Следующий сезон", Cmd::Select(parts[end])));
            }
            info = info.push(chips);
        }
        if a.order == Order::Manual {
            let position = u
                .ordered(&c.data, a.order)
                .iter()
                .position(|i| *i == pick)
                .unwrap_or(0)
                + 1;
            info = info
                .push(tool(Icon::Earlier, "Раньше", Cmd::Move(false)))
                .push(text(position.to_string()).size(14))
                .push(tool(Icon::Next, "Позже", Cmd::Move(true)));
        }
        if let Some(p) = &progress {
            info = info.push(p.counter(self.light_theme, compact));
        }
        info = info.push(
            button(
                row![text("Карточка").size(14), icon(Icon::ChevronRight)]
                    .spacing(6)
                    .align_y(Center),
            )
            .padding([9, 13])
            .style(|t, s| style(t, s, true))
            .on_press(msg(Action::Open(pick))),
        );
        let mut body = column![info];
        if let Some(p) = progress {
            body = body.push(p.strip(self));
        }
        let foot = container(body)
            .padding([if episodic { 6 } else { 10 }, 14])
            .style(tokens::panel)
            .width(Fill);
        // Reserve the same map bounds when selecting a film or a season.

        container(
            column![
                inset(head.into()),
                graph::map(self, u, &l, h, animated),
                slide(container(legend).center_x(Fill).height(48).into()),
                slide(inset(bar.into()).into()),
                slide(inset(foot.into()).into())
            ]
            .spacing(if episodic { 3 } else { 9 }),
        )
        .padding([if episodic { 6 } else { 10 }, 0])
        .width(Fill)
        .height(Fill)
        .into()
    }
    pub(in crate::app::shell) fn atlas_overlay(&self) -> Option<Element<'_, Message>> {
        let c = &self.cinema;
        let a = &c.atlas;
        let sheet = a.sheet.as_ref()?;
        let mut main = column![].spacing(9);
        let mut heading = "Видимость на карте";
        let mut rows = column![].spacing(3);
        let search = a.search.trim().to_lowercase();
        let mut actions = row![].spacing(8).align_y(Center);
        let mut editable = true;
        match sheet {
            Sheet::Fold => {
                let u = c.universe()?;
                editable = false;
                rows = rows.push(text("Ветки").size(14));
                for (k, b) in u.branches.iter().enumerate() {
                    rows = rows.push(choice(
                        &b.name,
                        Icon::Bookmark,
                        Cmd::Branch(k),
                        !a.hidden.contains(&k),
                    ));
                }
                rows = rows.push(text("Главы · хронологии").size(14));
                for ch in &u.chapters {
                    rows = rows.push(choice(
                        &ch.name,
                        Icon::StackLayers,
                        Cmd::Chapter(ch.id),
                        !a.folded.contains(&ch.id),
                    ))
                }
                actions = actions.push(pill(Icon::Reset, "Развернуть всё", Cmd::Expand, false));
            }
            Sheet::Membership { id, extra } => {
                heading = "Хронологии тайтла";
                main = main.push(text(short(&c.data.titles.get(id)?.name, 60)).size(15));
                main=main.push(text("Основная хронология сохраняет порядок сезонов и серий. Остальные показывают тот же тайтл на карте.").size(13));
                let mut list: Vec<_> = c
                    .data
                    .links()
                    .chronologies
                    .iter()
                    .filter(|ch| {
                        c.data
                            .universes
                            .extra
                            .get(&ch.id)
                            .is_some_and(|v| v.contains(id))
                            || ch.order.iter().any(|id| !c.data.catalog.trash.contains(id))
                    })
                    .collect();
                list.sort_by_key(|ch| {
                    (
                        !ch.order.contains(id),
                        !extra.contains(&ch.id),
                        ch.name.to_lowercase(),
                    )
                });
                for ch in list {
                    let name = if ch.name.is_empty() {
                        ch.order
                            .iter()
                            .find_map(|i| c.data.titles.get(i))
                            .map_or("Без названия", |t| t.name_in_links())
                    } else {
                        &ch.name
                    };
                    if !name.to_lowercase().contains(&search) {
                        continue;
                    }
                    if ch.order.contains(id) {
                        rows = rows.push(
                            row![
                                icon(Icon::Lock),
                                text(format!("{name} · основная")).size(13)
                            ]
                            .spacing(10)
                            .padding(10),
                        );
                    } else {
                        rows = rows.push(choice(
                            name,
                            Icon::Links,
                            Cmd::Join(ch.id),
                            extra.contains(&ch.id),
                        ))
                    }
                }
            }
            Sheet::Branches {
                key,
                name,
                items,
                tab,
                ..
            } => {
                let u = c.universes().iter().find(|u| u.key == *key)?;
                heading = "Настройка вселенной";
                main = main.push(
                    text_input("Название вселенной", name)
                        .style(tokens::input)
                        .on_input(|v| send(Cmd::Rename(v)))
                        .size(15)
                        .padding(8),
                );
                let mut tabs = row![].align_y(Center).spacing(4);
                for (i, b) in items.iter().enumerate() {
                    tabs = tabs.push(pill(
                        Icon::Bookmark,
                        &short(&b.name, 18),
                        Cmd::Tab(i),
                        i == *tab,
                    ))
                }
                main = main.push(
                    row![
                        strip(tabs, "atlas-tabs"),
                        tool(Icon::New, "Добавить ветку", Cmd::Add)
                    ]
                    .spacing(6),
                );
                let b = &items[*tab];
                let mut edit = row![
                    text_input("Название ветки", &b.name)
                        .style(tokens::input)
                        .on_input(|v| send(Cmd::Name(v)))
                        .size(14)
                        .padding(8)
                ]
                .spacing(9)
                .align_y(Center);
                for i in 0..6 {
                    let tint = graph::color(i, self.light_theme);
                    let content: Element<'_, Message> = if i == b.color % 6 {
                        icon(Icon::Check).into()
                    } else {
                        Space::new().width(16).height(16).into()
                    };
                    edit = edit.push(
                        button(content)
                            .padding(4)
                            .style(move |t, _| button::Style {
                                background: Some(tint.into()),
                                text_color: t.palette().background,
                                border: iced::Border::default().rounded(16),
                                ..Default::default()
                            })
                            .on_press(send(Cmd::Paint(i))),
                    )
                }
                main = main.push(edit).push(
                    text("Выберите хронологии, произведения или отдельные тайтлы для этой ветки.")
                        .size(12),
                );
                let members = u.members(b);
                let mut listed = HashSet::new();
                for ch in &u.chapters {
                    let mut group = column![].spacing(3);
                    let mut found = false;
                    for (work, title, parts) in &ch.works {
                        if title.to_lowercase().contains(&search)
                            || parts
                                .iter()
                                .any(|i| c.data.titles[i].name.to_lowercase().contains(&search))
                        {
                            found = true;
                            group = group.push(choice(
                                title,
                                Icon::StackLayers,
                                Cmd::Work(*work),
                                parts.iter().all(|i| members.contains(i)),
                            ));
                            if parts.len() > 1 || parts.iter().any(|i| b.titles.contains(i)) {
                                for id in parts {
                                    listed.insert(*id);
                                    group = group.push(
                                        container(choice(
                                            &c.data.titles[id].name,
                                            Icon::Film,
                                            Cmd::Title(*id),
                                            members.contains(id),
                                        ))
                                        .padding(
                                            iced::Padding {
                                                left: 26.,
                                                ..Default::default()
                                            },
                                        ),
                                    );
                                }
                            } else {
                                listed.extend(parts.iter().copied());
                            }
                        }
                    }
                    if found || ch.name.to_lowercase().contains(&search) {
                        rows = rows
                            .push(choice(
                                &format!("{} · {}", ch.name, ch.ids.len()),
                                Icon::Links,
                                Cmd::Chain(ch.id),
                                ch.ids.iter().all(|id| members.contains(id)),
                            ))
                            .push(container(group).padding(iced::Padding {
                                left: 16.,
                                ..Default::default()
                            }));
                    }
                }
                for i in &u.ids {
                    if !listed.contains(i) && c.data.titles[i].name.to_lowercase().contains(&search)
                    {
                        rows = rows.push(choice(
                            &c.data.titles[i].name,
                            Icon::Film,
                            Cmd::Title(*i),
                            b.titles.contains(i),
                        ))
                    }
                }
                if items.len() > 1 {
                    actions = actions.push(pill(Icon::Minus, "Убрать ветку", Cmd::Remove, false))
                }
            }
        }
        if editable {
            main = main.push(
                text_input("Поиск", &a.search)
                    .style(tokens::input)
                    .on_input(|q| send(Cmd::Find(q)))
                    .size(13)
                    .padding(8),
            )
        }
        main = main.push(scrollable(rows).height(Fill).width(Fill));
        if !a.error.is_empty() {
            main = main.push(text(&a.error).size(13))
        }
        actions = actions.push(Space::new().width(Fill));
        if editable {
            actions = actions.push(pill(Icon::Cancel, "Отмена", Cmd::Cancel, false));
        }
        actions = actions.push(pill(
            Icon::Check,
            if !editable {
                "Готово"
            } else if c.saving {
                "Сохранение…"
            } else {
                "Сохранить"
            },
            if editable { Cmd::Save } else { Cmd::Cancel },
            true,
        ));
        let title = row![
            text(heading).size(21).width(Fill),
            tool(Icon::Close, "Закрыть", Cmd::Cancel)
        ]
        .align_y(Center);
        let panel = container(column![title, main.height(Fill), actions].spacing(12))
            .padding(20)
            .style(tokens::panel)
            .width(620)
            .height((self.size.height - 70.).min(680.));
        Some(self.backdrop_with(panel.into(), send(Cmd::Cancel)))
    }
}
pub(in crate::app::shell::cinema) fn rail(id: Uuid) -> Element<'static, Message> {
    let go = button(
        row![icon(Icon::Spark), text("Вселенная").size(12)]
            .spacing(6)
            .align_y(Center),
    )
    .on_press(send(Cmd::Enter(id)))
    .padding([8, 6])
    .width(Fill)
    .style(|t, s| style(t, s, true));
    row![
        go,
        tool(Icon::Edit, "Хронологии тайтла", Cmd::Membership(id))
    ]
    .spacing(3)
    .align_y(Center)
    .into()
}
