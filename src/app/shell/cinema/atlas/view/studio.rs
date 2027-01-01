//! Both presentations work on the same unsaved branches. Folding or searching
//! changes which targets are visible, never which titles a group represents.
use super::*;
use crate::ui::tooltip::hint;
use iced::widget::{column, rule, tooltip::Position};

const SIDEBAR: f32 = 206.;
const CELL: f32 = 142.;
const PAGE: usize = 4;

struct Entry<'a> {
    target: Assignment,
    label: String,
    ids: &'a [Uuid],
    depth: u8,
    fold: Option<(bool, Uuid)>,
}

fn entries<'a>(c: &State, u: &'a Universe, studio: &Studio, q: &str) -> Vec<Entry<'a>> {
    let mut rows = Vec::new();
    let matches = |s: &str| q.is_empty() || s.to_lowercase().contains(q);
    let part_name = |id: Uuid| settings_title(c, &c.data.titles[&id]);
    for ch in &u.chapters {
        let all = matches(&ch.name);
        let matches_title = |id: &Uuid| matches(&part_name(*id));
        if !all
            && !ch.works.iter().any(|(_, name, _)| matches(name))
            && !ch.ids.iter().any(&matches_title)
        {
            continue;
        }
        rows.push(Entry {
            target: Assignment::Chapter(ch.id),
            label: ch.name.clone(),
            ids: &ch.ids,
            depth: 0,
            fold: Some((true, ch.id)),
        });
        if q.is_empty() && !studio.open.contains(&(true, ch.id)) {
            continue;
        }
        let mut listed = HashSet::new();
        for (id, name, parts) in &ch.works {
            listed.extend(parts.iter().copied());
            if !all && !matches(name) && !parts.iter().any(&matches_title) {
                continue;
            }
            let group = parts.len() > 1;
            rows.push(Entry {
                target: Assignment::Work(*id),
                label: if !group && !matches(name) {
                    part_name(parts[0])
                } else {
                    name.clone()
                },
                ids: parts,
                depth: 1,
                fold: group.then_some((false, *id)),
            });
            if group && (!q.is_empty() || studio.open.contains(&(false, *id))) {
                for part in parts {
                    let title = &c.data.titles[part];
                    let label = if !title.film
                        && title.name == *name
                        && let Some(season) = c.atlas_season(*part)
                    {
                        season.long()
                    } else {
                        part_name(*part)
                    };
                    rows.push(Entry {
                        target: Assignment::Title(*part),
                        label,
                        ids: std::slice::from_ref(part),
                        depth: 2,
                        fold: None,
                    });
                }
            }
        }
        for id in &ch.ids {
            if !listed.contains(id) && (all || matches_title(id)) {
                rows.push(Entry {
                    target: Assignment::Title(*id),
                    label: part_name(*id),
                    ids: std::slice::from_ref(id),
                    depth: 1,
                    fold: None,
                });
            }
        }
    }
    rows
}

fn dot(color: Color) -> Element<'static, Message> {
    container(Space::new())
        .width(9)
        .height(9)
        .style(move |_| container::Style {
            background: Some(color.into()),
            border: iced::border::rounded(5),
            ..Default::default()
        })
        .into()
}

fn checkbox(n: usize, total: usize, color: Color) -> Element<'static, Message> {
    let tick = if n == total { Icon::Check } else { Icon::Minus };
    let glyph: Element<_> = if n == 0 {
        Space::new().into()
    } else {
        tick.inline(13.)
    };
    container(glyph)
        .center(16)
        .style(move |t| container::Style {
            background: (n > 0).then_some(color.into()),
            text_color: Some(tokens::surface(t)),
            border: iced::Border::default()
                .rounded(5)
                .width(1.)
                .color(if n > 0 {
                    color
                } else {
                    tokens::muted(tokens::light(t))
                }),
            ..Default::default()
        })
        .into()
}

fn tint_button(index: usize, active: bool, light: bool) -> Element<'static, Message> {
    let color = graph::color(index, light);
    let check: Element<_> = if active {
        Icon::Check.inline(13.)
    } else {
        Space::new().into()
    };
    let circle = container(check)
        .center(18)
        .style(move |t| container::Style {
            background: Some(color.into()),
            text_color: Some(tokens::surface(t)),
            border: iced::border::rounded(9),
            ..Default::default()
        });
    let outer = container(circle)
        .center(24)
        .style(move |_| container::Style {
            border: iced::Border::default()
                .rounded(12)
                .width(if active { 1.5 } else { 0. })
                .color(color),
            ..Default::default()
        });
    let name = [
        "Коралловый",
        "Голубой",
        "Сиреневый",
        "Мятный",
        "Янтарный",
        "Розовый",
    ][index];
    hint(
        button(outer)
            .padding(1)
            .style(|t, s| style(t, s, false))
            .on_press(send(Cmd::Paint(index))),
        name,
        Position::Bottom,
    )
    .into()
}

fn editor(b: &Branch, light: bool, can_remove: bool) -> Element<'static, Message> {
    let mut r = row![
        text_input("Название ветки", &b.name)
            .id("atlas-branch-name")
            .style(tokens::input)
            .on_input(|s| send(Cmd::Name(s)))
            .padding(8)
            .size(14)
    ]
    .align_y(Center)
    .spacing(6);
    for i in 0..6 {
        r = r.push(tint_button(i, b.color % 6 == i, light));
    }
    if can_remove {
        r = r.push(tool(Icon::Discard, "Убрать ветку", Cmd::AskRemove));
    }
    r.into()
}

fn label(b: &Branch) -> &str {
    if b.name.trim().is_empty() {
        "Без названия"
    } else {
        &b.name
    }
}
fn visible(m: &HashSet<Uuid>, ids: &[Uuid]) -> usize {
    ids.iter().filter(|id| m.contains(id)).count()
}

fn sidebar(
    counts: &[usize],
    items: &[Branch],
    tab: usize,
    light: bool,
) -> Element<'static, Message> {
    let mut list = column![].spacing(4);
    for (i, b) in items.iter().enumerate() {
        let count = counts[i];
        let selected = i == tab;
        let content = row![
            dot(graph::color(b.color, light)),
            text(short(label(b), 25)).size(13).width(Fill),
            text(count.to_string()).size(12).color(tokens::muted(light))
        ]
        .align_y(Center)
        .spacing(7);
        let btn = button(content)
            .padding([10, 8])
            .width(Fill)
            .style(move |t, s| style(t, s, selected))
            .on_press(send(Cmd::Tab(i)));
        list = list.push(hint(btn, label(b), Position::Right));
    }
    column![
        text(format!("Ветки · {}", items.len()))
            .size(13)
            .color(tokens::muted(light)),
        scrollable(list.padding(iced::Padding::ZERO.right(7)))
            .id("atlas-tabs")
            .direction(Scroll::Vertical(scrollbar()))
            .width(Fill)
            .height(Fill),
        pill(Icon::New, "Добавить ветку", Cmd::Add, false)
    ]
    .padding(12)
    .spacing(9)
    .width(SIDEBAR)
    .height(Fill)
    .into()
}

// A matrix toggle carries its own column. Switching selection and applying the
// change in one update avoids ever writing to the previously active branch.
fn assignments(
    c: &State,
    u: &Universe,
    items: &[Branch],
    tab: usize,
    studio: &Studio,
    light: bool,
) -> Element<'static, Message> {
    let query = c.atlas.search.trim().to_lowercase();
    let list = entries(c, u, studio, &query);
    let muted = tokens::muted(light);
    let mut rows = column![].width(Fill);
    let first = if studio.matrix {
        tab / PAGE * PAGE
    } else {
        tab
    };
    let last = if studio.matrix {
        (first + PAGE).min(items.len())
    } else {
        tab + 1
    };
    let members: Vec<_> = items[first..last].iter().map(|b| u.members(b)).collect();
    let mut main = column![].spacing(6);
    if studio.matrix {
        let mut header = row![
            container(text("Хронологии").size(13).color(muted))
                .padding([0, 12])
                .width(Fill)
        ]
        .align_y(Center);
        for (j, b) in items.iter().enumerate().take(last).skip(first) {
            let active = j == tab;
            let cell = row![
                dot(graph::color(b.color, light)),
                text(short(label(b), 13)).size(12)
            ]
            .spacing(6)
            .align_y(Center);
            let btn = button(container(cell).center_x(Fill))
                .padding([7, 3])
                .width(CELL)
                .style(move |t, s| style(t, s, active))
                .on_press(send(Cmd::Tab(j)));
            header = header.push(hint(btn, label(b), Position::Top));
        }
        main = main.push(header.padding(iced::Padding::ZERO.right(8)));
    }
    if list.is_empty() {
        rows = rows.push(container(text("Ничего не найдено").size(14).color(muted)).padding(16))
    }
    for (index, entry) in list.into_iter().enumerate() {
        let mut r = row![Space::new().width(8. + 14. * f32::from(entry.depth))].align_y(Center);
        if let Some((ch, id)) = entry.fold.filter(|_| query.is_empty()) {
            let open = studio.open.contains(&(ch, id));
            r = r.push(
                button(
                    container(
                        if open {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronRight
                        }
                        .inline(14.),
                    )
                    .center(24),
                )
                .padding(0)
                .style(|t, s| style(t, s, false))
                .on_press(send(Cmd::FoldGroup(ch, id))),
            );
        } else {
            r = r.push(Space::new().width(24));
        }
        let caption = if studio.matrix && entry.ids.len() > 1 {
            format!("{} · {}", entry.label, entry.ids.len())
        } else {
            entry.label
        };
        let caption = text(caption)
            .size(13)
            .width(Fill)
            .wrapping(text::Wrapping::WordOrGlyph);
        if studio.matrix {
            r = r.push(caption);
        } else {
            let count = visible(&members[0], entry.ids);
            let mut line = row![
                checkbox(count, entry.ids.len(), tokens::accent(light)),
                caption
            ]
            .spacing(9)
            .align_y(Center);
            if entry.ids.len() > 1 {
                line = line.push(
                    text(format!("{} / {}", count, entry.ids.len()))
                        .size(12)
                        .color(muted),
                )
            }
            r = r.push(
                button(line)
                    .padding([7, 8])
                    .width(Fill)
                    .style(|t, s| style(t, s, false))
                    .on_press(send(Cmd::Cell(tab, entry.target))),
            );
        }
        if studio.matrix {
            for (offset, m) in members.iter().enumerate() {
                let j = first + offset;
                let color = graph::color(items[j].color, light);
                let count = visible(m, entry.ids);
                r = r.push(
                    button(container(checkbox(count, entry.ids.len(), color)).center_x(Fill))
                        .padding([9, 0])
                        .width(CELL)
                        .style(move |t, s| {
                            let mut st = style(t, s, false);
                            if j == tab && s == button::Status::Active {
                                st.background = Some(color.scale_alpha(0.075).into())
                            }
                            st.border.radius = 0.into();
                            st
                        })
                        .on_press(send(Cmd::Cell(j, entry.target))),
                );
            }
        }
        if index != 0 {
            rows = rows.push(rule::horizontal(1))
        }
        let group = entry.depth == 0;
        rows = rows.push(container(r).width(Fill).style(move |t| container::Style {
            background: group.then(|| t.palette().text.scale_alpha(0.035).into()),
            ..Default::default()
        }));
    }
    let list = scrollable(rows.padding(iced::Padding::ZERO.right(8)))
        .id("atlas-settings-list")
        .direction(Scroll::Vertical(scrollbar()))
        .width(Fill)
        .height(Fill);
    main.push(container(list).padding(3).style(tokens::panel))
        .height(Fill)
        .into()
}

impl Shell {
    pub(super) fn branch_studio(
        &self,
        u: &Universe,
        name: &str,
        items: &[Branch],
        tab: usize,
        studio: &Studio,
    ) -> Element<'static, Message> {
        let light = self.light_theme;
        let b = &items[tab];
        let state = &self.cinema.atlas;
        let width = (self.size.width - 48.).min(864.);
        let height = (self.size.height - 48.).min(766.);
        let compact = height < 690.;
        let current = studio.matrix;
        let mode = |matrix: bool, title: &'static str, glyph: Icon| {
            button(
                row![glyph.inline(15.), text(title).size(13)]
                    .spacing(6)
                    .align_y(Center),
            )
            .on_press(send(Cmd::Matrix(matrix)))
            .padding([7, 10])
            .style(move |t, s| rail_style(t, s, matrix == current, false))
        };
        let modes = motion(
            MotionFx::Rail(usize::from(studio.matrix)),
            row![
                mode(false, "Карта", Icon::Orbit),
                mode(true, "Матрица", Icon::Group)
            ]
            .spacing(4),
        );
        let title: Element<'static, Message> = if studio.renaming {
            row![
                text_input("Название вселенной", name)
                    .id("atlas-world-name")
                    .size(15)
                    .padding(6)
                    .style(tokens::input)
                    .on_input(|s| send(Cmd::Rename(s)))
                    .on_submit(send(Cmd::EditName(false))),
                tool(Icon::Check, "Готово", Cmd::EditName(false))
            ]
            .spacing(5)
            .align_y(Center)
            .into()
        } else {
            let caption = if name.trim().is_empty() {
                "Без названия"
            } else {
                name
            };
            hint(
                button(
                    row![
                        text(short(caption, 27))
                            .size(17)
                            .wrapping(text::Wrapping::WordOrGlyph),
                        Icon::Edit.inline(14.)
                    ]
                    .align_y(Center)
                    .spacing(6),
                )
                .style(|t, s| style(t, s, false))
                .on_press(send(Cmd::EditName(true)))
                .padding([1, 0]),
                caption,
                Position::Bottom,
            )
            .into()
        };
        let header = row![
            container(Icon::Orbit.inline(20.))
                .center(36)
                .style(|t| container::Style {
                    background: Some(tokens::selected_fill(t, false, 0.14).into()),
                    text_color: Some(tokens::accent(tokens::light(t))),
                    border: iced::border::rounded(10),
                    ..Default::default()
                }),
            column![
                text("Настройка вселенной")
                    .size(12)
                    .color(tokens::muted(light)),
                title
            ]
            .width(Fill),
            modes,
            pill(Icon::StackLayers, "Хронологии", Cmd::Chronologies, false),
            tool(Icon::Close, "Закрыть", Cmd::RequestClose)
        ]
        .spacing(9)
        .align_y(Center)
        .padding([10, 14]);
        let search = text_input("Поиск по хронологиям и тайтлам", &state.search)
            .id("atlas-branch-query")
            .size(13)
            .on_input(|s| send(Cmd::Find(s)))
            .style(tokens::input)
            .padding(8);
        let tree = assignments(&self.cinema, u, items, tab, studio, light);
        let edit = editor(b, light, items.len() > 1);
        let body: Element<'static, Message> = if studio.matrix {
            let mut selector = row![].align_y(Center).spacing(6);
            let first = tab / PAGE * PAGE;
            if first > 0 {
                selector = selector.push(tool(
                    Icon::ChevronLeft,
                    "Предыдущие ветки",
                    Cmd::Tab(first - 1),
                ));
            }
            selector = selector
                .push(dot(graph::color(b.color, light)))
                .push(text(short(label(b), 38)).size(14).width(Fill))
                .push(
                    text(format!("{} из {}", studio.counts[tab], u.ids.len()))
                        .size(13)
                        .color(tokens::muted(light)),
                );
            if first + PAGE < items.len() {
                selector = selector.push(tool(
                    Icon::ChevronRight,
                    "Следующие ветки",
                    Cmd::Tab(first + PAGE),
                ))
            }
            column![
                row![search, pill(Icon::New, "Добавить ветку", Cmd::Add, false)]
                    .spacing(12)
                    .align_y(Center),
                tree,
                selector,
                edit
            ]
            .height(Fill)
            .padding(14)
            .spacing(10)
            .into()
        } else {
            let map = preview::map(
                self,
                u,
                b,
                width - SIDEBAR - 3.,
                (height - 496.).clamp(136., 198.),
            );
            row![
                sidebar(&studio.counts, items, tab, light),
                rule::vertical(1),
                column![
                    container(edit).padding([if compact { 8 } else { 12 }, 14]),
                    map,
                    column![search, tree]
                        .height(Fill)
                        .spacing(9)
                        .padding([if compact { 8 } else { 12 }, 14])
                ]
                .width(Fill)
                .height(Fill)
            ]
            .height(Fill)
            .into()
        };
        let footer = if let Some(prompt) = studio.prompt {
            prompt_actions(prompt, b)
        } else {
            let notice = if state.error.is_empty() && studio.matrix {
                let first = tab / PAGE * PAGE;
                text(if items.len() > PAGE {
                    format!(
                        "Ветки {}–{} из {}",
                        first + 1,
                        (first + PAGE).min(items.len()),
                        items.len()
                    )
                } else {
                    format!("Всего веток · {}", items.len())
                })
                .color(tokens::muted(light))
            } else if state.error.is_empty() {
                text(format!(
                    "В ветке · {} из {}",
                    studio.counts[tab],
                    u.ids.len()
                ))
                .color(tokens::muted(light))
            } else {
                text(state.error.clone()).color(confirm::accent(light, Tone::Danger))
            };
            row![
                notice.size(13).width(Fill),
                pill(Icon::Cancel, "Отмена", Cmd::RequestClose, false),
                pill(
                    Icon::Save,
                    if self.cinema.saving {
                        "Сохранение…"
                    } else {
                        "Сохранить"
                    },
                    Cmd::Save,
                    true
                )
            ]
        }
        .spacing(9)
        .padding([10, 16])
        .align_y(Center);
        let panel = container(column![
            header,
            rule::horizontal(1),
            body,
            rule::horizontal(1),
            footer
        ])
        .padding(1)
        .style(tokens::panel)
        .width(width)
        .height(height);
        self.backdrop_with(panel.into(), send(Cmd::RequestClose))
    }
}

pub(super) fn prompt_actions(prompt: Prompt, b: &Branch) -> iced::widget::Row<'static, Message> {
    let (question, confirm, action) = match prompt {
        Prompt::Discard => (
            "Отменить несохранённые изменения?".to_owned(),
            "Отменить правки",
            Cmd::DiscardDraft,
        ),
        Prompt::Remove => (
            format!("Убрать ветку «{}»? Тайтлы сохранятся.", short(label(b), 27)),
            "Убрать ветку",
            Cmd::Remove,
        ),
    };
    row![
        text(question).size(13).width(Fill),
        pill(Icon::Earlier, "Назад", Cmd::Resume, false),
        button(text(confirm).size(14))
            .padding([8, 12])
            .on_press(send(action))
            .style(|t, s| {
                let mut st = style(t, s, false);
                confirm::tint_action(
                    t,
                    &mut st,
                    s,
                    confirm::accent(tokens::light(t), Tone::Danger),
                    false,
                );
                st
            })
    ]
}
