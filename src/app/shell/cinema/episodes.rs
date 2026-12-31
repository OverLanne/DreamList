use super::*;
use crate::storage::cinema::EpisodeLink;
use iced::widget::column;
use iced::widget::scrollable::{Direction, Scrollbar};

#[derive(Debug, Clone)]
pub enum Edit {
    Open,
    Close,
    Season(Uuid),
    Source(Uuid),
    Anchor(String),
    Numbers(String),
    All,
    Apply,
    Remove(EpisodeLink),
    Page(Uuid, usize),
}

#[derive(Default, Clone)]
pub(super) struct Form {
    season: Uuid,
    source: Uuid,
    anchor: String,
    numbers: String,
}

#[derive(Clone, PartialEq, Eq)]
struct Choice(Uuid, String);
impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

impl State {
    fn episode_total(&self, id: Uuid) -> Option<u32> {
        let t = self.title_for_links(id)?;
        if t.film {
            return Some(1);
        }
        if self.current == Some(id) && self.draft.is_some() {
            self.total.trim().parse().ok()
        } else {
            t.episodes
        }
    }
    fn choices(&self) -> Vec<Choice> {
        let Some((c, _)) = self.current.and_then(|id| self.draft_links.find(id)) else {
            return vec![];
        };
        c.order
            .iter()
            .filter(|id| !self.data.catalog.trash.contains(id))
            .filter_map(|&id| {
                let t = self.title_for_links(id)?;
                let n = self.episode_total(id)?;
                (n > 0).then(|| Choice(id, format!("{}  ·  {}", t.name, n)))
            })
            .collect()
    }
    pub(super) fn edit_episodes(&mut self, edit: Edit) {
        let Some(settings) = &self.link_settings else {
            return;
        };
        if !settings.show_order || !settings.error.is_empty() {
            return;
        }
        let mut form = settings.form.clone();
        match edit {
            Edit::Open => {
                let choices = self.choices();
                let season = self
                    .current
                    .filter(|id| {
                        choices.iter().any(|c| c.0 == *id)
                            && !self.title_for_links(*id).unwrap().film
                    })
                    .or_else(|| {
                        choices
                            .iter()
                            .find(|c| !self.title_for_links(c.0).unwrap().film)
                            .map(|c| c.0)
                    })
                    .unwrap_or_default();
                let source = choices
                    .iter()
                    .find(|c| c.0 != season)
                    .map(|c| c.0)
                    .unwrap_or_default();
                form = Some(Form {
                    season,
                    source,
                    anchor: "1".into(),
                    numbers: "1".into(),
                });
            }
            Edit::Close => form = None,
            Edit::Page(id, page) => {
                self.link_settings.as_mut().unwrap().pages.insert(id, page);
            }
            Edit::Remove(e) => {
                self.draft_links.episodes.retain(|x| *x != e);
                self.link_settings.as_mut().unwrap().changed = true;
            }
            other => {
                let Some(f) = form.as_mut() else { return };
                match other {
                    Edit::Season(id) => {
                        if f.source == id {
                            f.source = f.season;
                            f.numbers = "1".into()
                        }
                        f.season = id;
                        f.anchor = "1".into();
                    }
                    Edit::Source(id) => {
                        f.source = id;
                        f.numbers = "1".into()
                    }
                    Edit::Anchor(s) => f.anchor = s,
                    Edit::Numbers(s) => f.numbers = s,
                    Edit::All => {
                        if let Some(n) = self.episode_total(f.source) {
                            f.numbers = format!("1-{n}")
                        }
                    }
                    Edit::Apply => {
                        let Ok(links) = f.links(self) else { return };
                        self.expanded_episodes.insert(f.source);
                        self.draft_links.episodes.extend(links);
                        self.link_settings.as_mut().unwrap().changed = true;
                        form = None;
                    }
                    _ => unreachable!(),
                }
            }
        }
        self.link_settings.as_mut().unwrap().form = form;
    }
}
fn action(e: Edit) -> Action {
    Action::Episodes(e)
}

impl Form {
    fn links(&self, c: &State) -> Result<Vec<EpisodeLink>, &'static str> {
        let Some(anchor) = self
            .anchor
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|&v| v > 0 && v <= c.episode_total(self.season).unwrap_or(0))
        else {
            return Err("Укажите номер серии в сезоне");
        };
        let total = c.episode_total(self.source).unwrap_or(0);
        let mut result = vec![];
        let mut used: std::collections::HashSet<_> = c
            .draft_links
            .episodes
            .iter()
            .filter(|e| e.season == self.season && e.source == self.source)
            .map(|e| e.episode)
            .collect();
        for part in self.numbers.split(',') {
            let (a, b) = part.split_once(['-', '–']).unwrap_or((part, part));
            let (Ok(a), Ok(b)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) else {
                return Err("Введите номера через запятую или диапазон, например 1–3");
            };
            if a == 0 || b < a || b > total {
                return Err("Проверьте номера серий выбранного тайтла");
            }
            if b - a >= 10_000 - result.len() as u32 {
                return Err("Выберите до 10 000 серий за один раз");
            }
            for episode in a..=b {
                if !used.insert(episode) {
                    return Err("Серия уже привязана к этому сезону или повторяется");
                }
                result.push(EpisodeLink {
                    season: self.season,
                    source: self.source,
                    anchor,
                    episode,
                });
            }
        }
        Ok(result)
    }
    pub(super) fn view(&self, c: &State) -> Element<'_, Message> {
        let choices = c.choices();
        let seasons: Vec<_> = choices
            .iter()
            .filter(|x| !c.title_for_links(x.0).unwrap().film)
            .cloned()
            .collect();
        let sources: Vec<_> = choices
            .iter()
            .filter(|x| x.0 != self.season)
            .cloned()
            .collect();
        if seasons.is_empty() || sources.is_empty() {
            return row![text("Добавьте в хронологию сезон и ещё один тайтл. Укажите количество серий в карточках.").size(13).width(Fill),btn("Закрыть",action(Edit::Close),false)].spacing(8).into();
        }
        let picker = |list: Vec<Choice>, id, change: fn(Uuid) -> Edit| {
            let current = list.iter().find(|x| x.0 == id).cloned();
            motion(
                MotionFx::Menu,
                pick_list(list, current, move |x| msg(action(change(x.0))))
                    .width(Fill)
                    .text_size(13)
                    .padding(7)
                    .style(tokens::dropdown)
                    .menu_style(tokens::dropdown_menu),
            )
        };
        let links = self.links(c);
        let first = c
            .draft_links
            .episodes
            .iter()
            .filter(|e| {
                e.season == self.season && Some(e.anchor) == self.anchor.trim().parse().ok()
            })
            .count()
            + 1;
        let preview = match &links {
            Ok(v) => {
                let a = v[0].anchor;
                if v.len() == 1 {
                    format!("В ленте  {a}.{first}")
                } else {
                    format!("В ленте  {a}.{first} – {a}.{}", first + v.len() - 1)
                }
            }
            Err(e) => e.to_string(),
        };
        let valid = links.is_ok();
        let field = |name: &'static str| text(name).size(12);
        let source = picker(sources, self.source, Edit::Source);
        let season = picker(seasons, self.season, Edit::Season);
        let anchor = text_input("10", &self.anchor)
            .on_input(|s| msg(action(Edit::Anchor(s))))
            .size(13)
            .padding(7)
            .style(tokens::input);
        let numbers = text_input("1–3, 5", &self.numbers)
            .on_input(|s| msg(action(Edit::Numbers(s))))
            .size(13)
            .padding(7)
            .style(tokens::input);
        let all = btn("Весь тайтл", action(Edit::All), false);
        let left = column![
            field("Параллельный тайтл"),
            source,
            field("Серии"),
            row![numbers, all].spacing(6)
        ]
        .spacing(7)
        .width(Fill);
        let right = column![
            field("Основной сезон"),
            season,
            field("Параллельно серии"),
            anchor
        ]
        .spacing(7)
        .width(Fill);
        let mut content = column![
            row![left, Icon::Next.view().width(18).height(18), right]
                .spacing(12)
                .align_y(iced::Alignment::Center)
        ]
        .spacing(14);
        if let Ok(v) = &links {
            let mut badges = row![].spacing(10);
            for (i, e) in v.iter().take(4).enumerate() {
                badges = badges.push(
                    row![
                        text(format!("Серия {}", e.episode)).size(12),
                        Icon::Next.view().width(13).height(13),
                        number_badge(format!("{}.{}", e.anchor, first + i))
                    ]
                    .spacing(6)
                    .align_y(iced::Alignment::Center),
                );
            }
            if v.len() > 4 {
                badges = badges.push(text(format!("+{}", v.len() - 4)).size(12));
            }
            content = content.push(
                container(badges.wrap())
                    .padding(10)
                    .width(Fill)
                    .style(tokens::card_frame),
            );
        }
        column![
            content,
            iced::widget::rule::horizontal(1),
            row![
                text(preview)
                    .size(13)
                    .width(Fill)
                    .style(move |theme: &iced::Theme| iced::widget::text::Style {
                        color: Some(if valid {
                            theme.palette().primary
                        } else {
                            theme.palette().danger
                        })
                    }),
                btn("Отмена", action(Edit::Close), false),
                button(text("Привязать").size(14))
                    .padding([6, 10])
                    .on_press_maybe(valid.then(|| msg(action(Edit::Apply))))
                    .style(|t, s| tokens::control(t, s, true, false))
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center)
        ]
        .spacing(14)
        .width(Fill)
        .into()
    }
}

fn number_badge(label: String) -> Element<'static, Message> {
    container(text(label).size(13))
        .padding([3, 8])
        .style(tokens::cinema_category_chip)
        .into()
}

const PAGE_SIZE: usize = 24;

#[derive(Default)]
pub(super) struct LinkedPage {
    pub count: usize,
    page: usize,
    entries: Vec<(EpisodeLink, usize)>,
}

pub(super) fn by_source(c: &State, order: &[Uuid]) -> std::collections::HashMap<Uuid, LinkedPage> {
    let mut rows = std::collections::HashMap::<Uuid, LinkedPage>::new();
    let links = &c.draft_links.episodes;
    if links.is_empty() {
        return rows;
    }
    let members: std::collections::HashSet<_> = order.iter().copied().collect();
    for e in links {
        if members.contains(&e.source) {
            rows.entry(e.source).or_default().count += 1;
        }
    }
    let mut offsets = std::collections::HashMap::new();
    for (id, group) in &mut rows {
        if c.expanded_episodes.contains(id) {
            group.page = c
                .link_settings
                .as_ref()
                .and_then(|s| s.pages.get(id))
                .copied()
                .unwrap_or_default()
                .min((group.count - 1) / PAGE_SIZE);
            offsets.insert(*id, 0usize);
        }
    }
    if offsets.is_empty() {
        return rows;
    }
    // Hidden sources can share an anchor with visible ones. Count them for
    // stable suffixes, but only copy the entries on the displayed pages.
    let mut indices = std::collections::HashMap::new();
    for &e in links {
        if !members.contains(&e.season) {
            continue;
        }
        let index = indices.entry((e.season, e.anchor)).or_insert(0);
        *index += 1;
        if let Some(offset) = offsets.get_mut(&e.source) {
            let group = rows.get_mut(&e.source).unwrap();
            if *offset / PAGE_SIZE == group.page {
                group.entries.push((e, *index));
            }
            *offset += 1;
        }
    }
    rows
}

pub(super) fn linked(
    c: &State,
    rows: &LinkedPage,
    light: bool,
) -> Option<Element<'static, Message>> {
    let source = rows.entries.first()?.0.source;
    let last = (rows.count - 1) / PAGE_SIZE;
    let page = rows.page;
    let mut body = column![iced::widget::rule::horizontal(1)].spacing(6);
    if last > 0 {
        body = body.push(
            row![
                link_icon(
                    "Предыдущие связи",
                    Icon::Earlier,
                    (page > 0).then(|| action(Edit::Page(source, page - 1))),
                    24.
                ),
                text(format!(
                    "{}–{} из {}",
                    page * PAGE_SIZE + 1,
                    ((page + 1) * PAGE_SIZE).min(rows.count),
                    rows.count
                ))
                .size(12),
                link_icon(
                    "Следующие связи",
                    Icon::Next,
                    (page < last).then(|| action(Edit::Page(source, page + 1))),
                    24.
                )
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        );
    }
    for &(e, index) in &rows.entries {
        let title = c.title_for_links(e.season)?.name_in_links();
        body = body.push(
            row![
                number_badge(format!("{}.{index}", e.anchor)),
                text(format!("Серия {}", e.episode)).size(13),
                Icon::Next.view().width(14).height(14),
                text(format!("{title} · серия {}", e.anchor))
                    .size(13)
                    .color(tokens::muted(light))
                    .width(Fill),
                link_icon(
                    "Убрать привязку",
                    Icon::Close,
                    Some(action(Edit::Remove(e))),
                    24.
                )
            ]
            .spacing(9)
            .align_y(iced::Alignment::Center),
        );
    }
    Some(
        container(body)
            .width(Fill)
            .padding(iced::Padding::ZERO.left(30).right(3))
            .into(),
    )
}

pub(super) fn order_hint(light: bool) -> Element<'static, Message> {
    let muted = tokens::muted(light);
    row![
        Icon::Numbered
            .view()
            .width(16)
            .height(16)
            .style(move |_, _| iced::widget::svg::Style { color: Some(muted) }),
        text("Изменить очерёдность").size(13).color(muted),
        labeled(
            "Порядок показа",
            Icon::Next,
            Action::ShowLinkOrder(true),
            true
        )
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .into()
}

pub(super) fn labeled(
    label: &'static str,
    icon: Icon,
    a: Action,
    active: bool,
) -> Element<'static, Message> {
    button(
        row![
            icon.view()
                .width(15)
                .height(15)
                .style(move |theme, _| iced::widget::svg::Style {
                    color: Some(if active {
                        theme.palette().primary
                    } else {
                        theme.palette().text
                    })
                }),
            text(label).size(13)
        ]
        .align_y(iced::Alignment::Center)
        .spacing(6),
    )
    .padding([6, 10])
    .on_press(msg(a))
    .style(move |theme, status| {
        let mut b = tokens::control(theme, status, false, false);
        if active {
            let accent = theme.palette().primary;
            b.text_color = accent;
            b.background = Some(accent.scale_alpha(0.13).into());
            b.border.color = accent.scale_alpha(0.18);
        }
        b
    })
    .into()
}

pub(super) fn help(light: bool) -> Element<'static, Message> {
    let item = |title, desc| {
        column![
            text(title).size(14),
            text(desc).size(13).color(tokens::muted(light))
        ]
        .spacing(3)
    };
    let info = Icon::Info
        .view()
        .width(17)
        .height(17)
        .style(move |_, _| iced::widget::svg::Style {
            color: Some(tokens::muted(light)),
        });
    let guide = column![
        item("Произведения", "Добавьте тайтлы в хронологию и объедините сезоны одного произведения."),
        iced::widget::rule::horizontal(1),
        item("Порядок показа", "Перемещайте карточки стрелками. Через «Связать серии» добавьте параллельные эпизоды в сезон."),
        iced::widget::rule::horizontal(1),
        item("Кроссоверы", "Свяжите самостоятельные хронологии, сохранив порядок каждой.")
    ].spacing(9);
    tooltip(
        container(info).center(22).id("episode-help"),
        container(guide).width(310).padding(10),
        tooltip::Position::Bottom,
    )
    .style(tokens::panel)
    .gap(6)
    .snap_within_viewport(true)
    .into()
}

pub(super) const STRIP_GAP: f32 = 6.;
pub(super) const STRIP: &str = "cinema-episodes";

impl State {
    pub(super) fn replay(&self, id: Uuid) -> Option<&std::collections::BTreeSet<u32>> {
        let p = self.data.journal.get(&id)?;
        let t = self.data.titles.get(&id)?;
        if !p.replay_active || !t.replay_ready() {
            return None;
        }
        Some(
            self.replay_marks
                .get_or_init(|| p.replay_marks_through(t.seen)),
        )
    }
}
pub(super) fn purple(light: bool) -> iced::Color {
    if light {
        iced::Color::from_rgb8(112, 54, 195)
    } else {
        iced::Color::from_rgb8(190, 151, 255)
    }
}
#[allow(clippy::too_many_arguments)]
fn segment(
    t: &Title,
    n: u32,
    extra_label: Option<String>,
    width: iced::Length,
    replay: Option<(bool, bool)>,
    edit: Option<u32>,
    readonly: bool,
    wave: Option<&bridge::Wave>,
) -> Element<'static, Message> {
    let extra = extra_label.is_some();
    let label = extra_label.unwrap_or_else(|| n.to_string());
    let repeated = replay.filter(|(marked, _)| *marked);
    let watched = edit
        .filter(|&seen| seen != t.seen)
        .map_or_else(|| t.watched_episode(n), |seen| n <= seen);
    let mark = container(Space::new().height(4).width(Fill)).style(move |theme: &iced::Theme| {
        container::Style {
            background: Some(
                if let Some((_, light)) = repeated {
                    purple(light)
                } else if watched {
                    theme.palette().primary
                } else {
                    tokens::panel(theme).border.color
                }
                .into(),
            ),
            border: iced::Border::default().rounded(3),
            ..Default::default()
        }
    });
    let action = if let Some(seen) = edit {
        Action::Field(Field::Seen, if n == seen { n - 1 } else { n }.to_string())
    } else {
        Action::ToggleEpisode(t.id, n)
    };
    let content = column![mark, text(label).size(12)]
        .spacing(5)
        .align_x(iced::Alignment::Center)
        .width(Fill);
    let button = button(match wave {
        Some(wave) => wave.segment(content, watched),
        None => content.into(),
    })
    .width(Fill)
    .padding([4, 0])
    .on_press_maybe((!readonly).then(|| msg(action)))
    .style(move |theme, status| {
        let mut style = button::text(theme, status);
        let accent = repeated.map_or(theme.palette().primary, |(_, light)| purple(light));
        style.text_color = if watched {
            accent
        } else {
            theme.palette().text.scale_alpha(0.68)
        };
        if repeated.is_some()
            || extra
            || matches!(status, button::Status::Hovered | button::Status::Pressed)
        {
            style.background = Some(
                accent
                    .scale_alpha(
                        if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                            0.24
                        } else {
                            0.11
                        },
                    )
                    .into(),
            );
            style.border.radius = 5.into();
        }
        style
    });
    let hint = if let Some((marked, _)) = replay {
        format!(
            "Серия {n} · {}",
            if marked {
                "Снять отметку пересмотра"
            } else {
                "Отметить повторный просмотр"
            }
        )
    } else if extra && readonly {
        format!("{} · серия {n} · дополнительный тайтл", t.name)
    } else if edit.is_some() {
        format!("Просмотрено по серию {n}")
    } else {
        format!(
            "{} · серия {n} · {}",
            t.name,
            if watched {
                "Просмотрено"
            } else {
                "Не просмотрено"
            }
        )
    };
    container(motion(
        MotionFx::Episode(n, watched, repeated.is_some()),
        link_hint(button, hint),
    ))
    .width(width)
    .into()
}

pub(super) fn counter(t: &Title, replay: Option<usize>) -> Element<'static, Message> {
    let mut count = row![].align_y(iced::Alignment::Center).spacing(8);
    if replay.is_none() && t.next_episode().is_none() {
        count = count.push(Icon::Check.view().width(16).height(16).style(|theme, _| {
            iced::widget::svg::Style {
                color: Some(theme.palette().primary),
            }
        }));
    }
    let value = if let Some(n) = replay {
        count = count.push(Icon::Repeat.tinted(14., purple(false)));
        text(format!("{n} / {}", t.seen)).color(purple(false))
    } else {
        text(progress(t))
    };
    let count =
        count
            .push(value.size(14))
            .push(Icon::ChevronUp.view().width(15).height(15).style(|_, _| {
                iced::widget::svg::Style {
                    color: Some(iced::Color::WHITE),
                }
            }));
    link_hint(
        button(count)
            .padding([10, 12])
            .on_press(msg(Action::EpisodePanel(true)))
            .style(|theme, status| {
                let mut style = cover_control(theme, status);
                if status == button::Status::Active {
                    style.background = Some(iced::Color::from_rgba(0.03, 0.05, 0.07, 0.94).into());
                }
                style
            }),
        replay.map_or_else(
            || format!("Показать серии · просмотрено {}", progress(t)),
            |n| format!("Пересмотрено {n} из {}", t.seen),
        ),
    )
}

pub(super) fn panel(
    c: &State,
    t: &Title,
    total: u32,
    width: f32,
    motion: f32,
    light: bool,
) -> Element<'static, Message> {
    let inner = width - 36.;
    let (episodes, next) = strip(c, t, total, None, light, inner);
    let marks = c.replay(t.id);
    let active = marks.is_some();
    let ready = t.replay_ready() && !c.data.needs_link_upgrade();
    let label: Element<'static, Message> = if ready {
        let alpha = if active { 1. } else { c.replay_hint.value() };
        // Fade each caption separately so their letters never overlap.
        let appear = (alpha * 2. - 1.).max(0.);
        let hover = c.replay_hover;
        let highlighted = hover || active;
        let ink = if highlighted {
            purple(light)
        } else {
            tokens::muted(light)
        }
        .scale_alpha(appear);
        let repeat = row![
            highlighted.then(|| Icon::Repeat
                .view()
                .width(15)
                .height(15)
                .opacity(appear)
                .style(move |_, _| iced::widget::svg::Style {
                    color: Some(purple(light))
                })),
            text(labels::STATUS_REWATCHING).size(13).color(ink)
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center);
        let content = iced::widget::stack![
            container(
                text(labels::PROSMOTRENO)
                    .size(13)
                    .color(tokens::muted(light).scale_alpha((1. - 2. * alpha).max(0.)))
            )
            .center_x(132)
            .center_y(28),
            container(repeat).center_x(132).center_y(28)
        ];
        let toggle = button(content)
            .padding(0)
            .on_press(msg(Action::ToggleReplay))
            .style(move |theme, status| {
                let mut v = tokens::control(theme, status, false, false);
                v.background = (hover || active).then(|| {
                    purple(light)
                        .scale_alpha(if hover { 0.22 } else { 0.14 })
                        .into()
                });
                v.border.color = purple(light).scale_alpha(if hover { 0.55 } else { 0. });
                v
            });
        iced::widget::mouse_area(toggle)
            .on_enter(msg(Action::HoverReplay(true)))
            .on_exit(msg(Action::HoverReplay(false)))
            .into()
    } else {
        text(labels::PROSMOTRENO)
            .size(13)
            .color(tokens::muted(light))
            .into()
    };
    let count = marks.map_or_else(|| progress(t), |m| format!("{} / {total}", m.len()));
    let header = row![
        label,
        text(format!("{count} серий")).size(15),
        next_label(next, inner - 317., light),
        link_icon(
            "Скрыть серии",
            Icon::Close,
            Some(Action::EpisodePanel(false)),
            28.
        )
    ]
    .align_y(iced::Alignment::Center)
    .spacing(9);
    let content = column![header, episodes].spacing(6).width(inner);
    // Keep a stable layout while revealing the sheet, including the sensor
    // that scrolls the episode strip to the next unwatched item.
    let hidden = Scrollbar::hidden();
    let viewport = scrollable(content)
        .direction(Direction::Both {
            horizontal: hidden,
            vertical: hidden,
        })
        .width(76. + (inner - 76.) * motion)
        .height(iced::Length::Shrink);
    opaque(
        container(viewport)
            .max_height(38. + 90. * motion)
            .padding([10, 18])
            .style(tokens::panel),
    )
}

fn fits_strip(total: u32, editing: bool, extra_width: f32, available: f32) -> bool {
    if editing {
        total < 15
    } else {
        total as f32 * 20. + extra_width <= available
    }
}

// Built only for the viewed season. Keep IDs instead of borrowing a previous
// library snapshot across a save. Deleted sources still occupy their numbers.
#[derive(Default)]
pub(super) struct Extras {
    groups: std::collections::BTreeMap<u32, Vec<Extra>>,
    count: usize,
    done: usize,
    min_width: f32,
}

struct Extra {
    source: Uuid,
    episode: u32,
    index: usize,
    watched: bool,
    width: f32,
}

impl Extras {
    fn for_season(data: &Cinema, id: Uuid) -> Self {
        let mut result = Self::default();
        let mut indices = HashMap::new();
        let trash: std::collections::HashSet<_> = data.catalog.trash.iter().copied().collect();
        for e in data.links().episodes.iter().filter(|e| e.season == id) {
            let index = indices.entry(e.anchor).or_insert(0usize);
            *index += 1;
            if trash.contains(&e.source) {
                continue;
            }
            let watched = data.titles[&e.source].watched_episode(e.episode);
            let width = 15. + 7. * (e.anchor.ilog10() + index.ilog10() + 2) as f32;
            result.groups.entry(e.anchor).or_default().push(Extra {
                source: e.source,
                episode: e.episode,
                index: *index,
                watched,
                width,
            });
            result.count += 1;
            result.done += usize::from(watched);
            result.min_width += width;
        }
        result
    }
}

pub(super) fn strip(
    c: &State,
    t: &Title,
    total: u32,
    edit: Option<u32>,
    light: bool,
    available: f32,
) -> (Element<'static, Message>, String) {
    strip_inner(c, t, total, edit, light, available, None)
}

pub(super) fn strip_inner(
    c: &State,
    t: &Title,
    total: u32,
    edit: Option<u32>,
    light: bool,
    available: f32,
    wave: Option<&bridge::Wave>,
) -> (Element<'static, Message>, String) {
    let muted = tokens::muted(light);
    let readonly = c.data.needs_link_upgrade();
    let empty = Extras::default();
    let timeline = if edit.is_some() || c.data.links().episodes.is_empty() {
        &empty
    } else {
        c.episode_extras
            .get_or_init(|| Extras::for_season(&c.data, t.id))
    };
    let extras = &timeline.groups;
    let count = timeline.count;
    let done = timeline.done;
    let step = if total <= 13 {
        23.
    } else if total < 100 {
        30.
    } else {
        34. + 7. * total.ilog10().saturating_sub(2) as f32
    };
    let fit = fits_strip(total, edit.is_some(), timeline.min_width, available);
    let virtualize = !fit && total as usize + count > 72;
    let mut items = row![].align_y(iced::Alignment::Center).spacing(3);
    let mut x = 0.;
    let mut gap = 0.;
    let replay = if edit.is_none() { c.replay(t.id) } else { None };
    let pending = if let Some(marks) = replay {
        // The marks and their first gap are stable until the next journal change.
        *c.replay_next.get_or_init(|| {
            let mut marked = marks.iter().copied();
            (1..=total).find(|&n| marked.next() != Some(n))
        })
    } else {
        t.next_episode()
    };
    let first = pending.unwrap_or(u32::MAX);
    // A partially edited total may temporarily be smaller than the seen
    // count. Never virtualize past the last segment, including on cancel.
    let mut offset = edit.unwrap_or(first).min(total).saturating_sub(1) as f32 * step;
    // A transition snapshot does not receive the sensor's on_show event.
    // Virtualize around the same episode the live editor will reveal.
    let snapshot = wave.filter(|_| !fit).map(|_| c.editor_strip.target(offset));
    let visible_offset = snapshot.map_or(c.episode_offset, |target| target.offset(0.));
    let mut next = None;
    let mut group = None;
    let mut start = 1;
    // Emit spacers for off-screen series, including very large imported counts.
    let end = Vec::new();
    for (&anchor, group_items) in extras.iter().chain(std::iter::once((&total, &end))) {
        if start <= anchor as u64 {
            let length = anchor as u64 - start + 1;
            let skip = if !virtualize {
                0
            } else {
                (((visible_offset - x) / step).max(0.) as u64)
                    .saturating_sub(24)
                    .min(length)
            };
            gap += skip as f32 * step;
            x += skip as f32 * step;
            let stop = if virtualize && x > visible_offset + 1150. {
                skip
            } else {
                length.min(skip + 72)
            };
            for j in skip..stop {
                let n = (start + j) as u32;
                if gap > 0. {
                    items = items.push(Space::new().width(gap - 3.));
                    gap = 0.;
                }
                items = items.push(segment(
                    t,
                    n,
                    None,
                    if fit {
                        iced::Length::FillPortion(20)
                    } else {
                        (step - 3.).into()
                    },
                    replay.map(|m| (m.contains(&n), light)),
                    edit,
                    readonly,
                    wave,
                ));
                x += step;
            }
            let tail = (length - stop) as f32 * step;
            x += tail;
            gap += tail;
            start = anchor as u64 + 1;
        }
        if !group_items.is_empty() && (group.is_none() || x <= c.episode_offset + available * 0.5) {
            group = Some((anchor, group_items));
        }
        for &Extra {
            source,
            episode: n,
            index,
            watched,
            width,
        } in group_items
        {
            let label = || format!("{anchor}.{index}");
            if anchor < first && next.is_none() {
                if watched || replay.is_some() {
                    offset += width;
                } else {
                    offset = x;
                }
            }
            if replay.is_none() && !watched && next.is_none() {
                next = Some((
                    anchor,
                    label(),
                    c.data.titles[&source].name_in_links().to_owned(),
                ));
            }
            if !virtualize || (x + width >= c.episode_offset - 600. && x < c.episode_offset + 1150.)
            {
                if gap > 0. {
                    items = items.push(Space::new().width(gap - 3.));
                    gap = 0.;
                }
                items = items.push(segment(
                    &c.data.titles[&source],
                    n,
                    Some(label()),
                    if fit {
                        iced::Length::FillPortion((width - 2.).ceil() as u16)
                    } else {
                        (width - 3.).into()
                    },
                    None,
                    None,
                    readonly || replay.is_some() || c.data.titles[&source].status == REWATCHING,
                    None,
                ));
            } else {
                gap += width
            }
            x += width;
        }
    }
    if gap > 0. {
        items = items.push(Space::new().width(gap - 3.));
    }
    let rail: Element<'static, Message> = if fit {
        items.width(Fill).into()
    } else {
        let items = if edit.is_some() && wave.is_none() && c.draft.is_some() {
            c.editor_strip.remember(items)
        } else {
            items.into()
        };
        let scroll = scrollable(items)
            .id(STRIP)
            .direction(Direction::Horizontal(
                Scrollbar::new().width(3).scroller_width(3),
            ))
            .height(39)
            .width(Fill);
        // Resizing the viewport also fires on_scroll. During the panel slide
        // the overscan covers the entire width change. Publish the final
        // offset once the viewport settles instead of rebuilding every frame.
        let scroll = if !c.rail_motion.active()
            && !c.episode_motion.active()
            && (virtualize || extras.len() > 1)
        {
            scroll.on_scroll(|v| msg(Action::EpisodeOffset(v.absolute_offset().x)))
        } else {
            scroll
        };
        let id = t.id;
        let strip = iced::widget::sensor(scroll)
            .key((id, edit.is_some(), total, replay.is_some()))
            .on_show(move |size| {
                msg(Action::RevealEpisodes(
                    (offset - size.width * 0.42).clamp(0., (x - 3. - size.width).max(0.)),
                ))
            });
        row![
            link_icon(
                "Назад по сериям",
                Icon::Earlier,
                Some(Action::ScrollEpisodes(-270.)),
                24.
            ),
            strip,
            link_icon(
                "Далее по сериям",
                Icon::Next,
                Some(Action::ScrollEpisodes(270.)),
                24.
            )
        ]
        .align_y(iced::Alignment::Center)
        .into()
    };
    let mut body = column![rail].spacing(STRIP_GAP);
    if let Some((a, group_items)) = group {
        let start = group_items[0].index;
        let end = group_items.last().unwrap().index;
        let source = &c.data.titles[&group_items[0].source];
        let name = if group_items.iter().all(|other| other.source == source.id) {
            c.data.links().find(source.id).map_or_else(
                || source.name_in_links(),
                |(_, work)| work.display_name(source),
            )
        } else {
            "Дополнения"
        };
        let label = if start == end {
            format!("{a}.{start}")
        } else {
            format!("{a}.{start} – {a}.{end}")
        };
        let suffix = format!(" · параллельно серии {a}");
        let explanation = format!("{name}{suffix}");
        let room = (available - measured_width(&label, 12.) - 145.).max(80.);
        let short = shorten_at(name, room - measured_width(&suffix, 12.), 12.)
            .map_or_else(|| explanation.clone(), |short| format!("{short}{suffix}"));
        body = body.push(
            row![
                container(text(label).size(12))
                    .padding([3, 7])
                    .style(tokens::cinema_category_chip),
                link_hint(text(short).size(12).color(muted).width(Fill), explanation),
                text(format!("Доп. {done}/{count}")).size(12)
            ]
            .spacing(7)
            .align_y(iced::Alignment::Center),
        );
    }
    let label = match next {
        Some((a, l, name)) if a < first => format!("Далее  {l} · {name}"),
        _ if pending.is_some() => format!("Далее  Серия {first}"),
        _ if replay.is_some() => "Всё пересмотрено".into(),
        _ => "Всё просмотрено".into(),
    };
    let content = match wave {
        Some(wave) => wave.frame(body.into(), snapshot),
        None => body.into(),
    };
    (content, label)
}

pub(super) fn next_label(value: String, available: f32, light: bool) -> Element<'static, Message> {
    let muted = tokens::muted(light);
    let short = if measured_width(&value, 12.) > available - 22. {
        value.split(" · ").next().unwrap_or(&value).to_owned()
    } else {
        value.clone()
    };
    container(link_hint(
        row![
            Icon::Play
                .view()
                .width(12)
                .height(12)
                .style(move |_, _| iced::widget::svg::Style { color: Some(muted) }),
            text(short).size(12)
        ]
        .spacing(5)
        .align_y(iced::Alignment::Center),
        value,
    ))
    .align_right(Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_total_appends_one_more_slot_after_each_mark() {
        let mut t = Title::new("Series".into());
        t.film = false;
        t.set_series_progress(0, None);
        assert_eq!(t.strip_total(0, None), None);
        t.set_series_progress(10, None);
        for n in 11..=13 {
            assert_eq!(t.strip_total(t.seen, t.episodes), Some(n));
            assert!(!t.watched_episode(n));
            assert!(!t.toggle_episode(n + 1));
            assert!(t.toggle_episode(n));
            assert!(t.watched_episode(n));
            assert_eq!(t.seen, n);
            assert_eq!(t.episodes, None);
            assert_eq!(progress(&t), format!("{n} / ?"));
            assert_eq!(
                strip(&State::default(), &t, n + 1, None, false, 500.).1,
                format!("Далее  Серия {}", n + 1)
            );
        }
        assert!(t.toggle_episode(13));
        assert_eq!(t.strip_total(t.seen, None), Some(13));
        assert_eq!(t.strip_total(u32::MAX, None), Some(u32::MAX));
        t.set_series_progress(10, Some(12));
        assert_eq!(t.strip_total(t.seen, t.episodes), Some(12));
        assert!(t.toggle_episode(12));
        t.set_series_progress(11, None);
        assert_eq!(t.strip_total(t.seen, t.episodes), Some(13));
        t.film = true;
        assert_eq!(t.strip_total(1, Some(1)), None);
    }
    #[test]
    fn cinema_episode_strip_scrolls_from_fifteen_only_in_editor() {
        assert!(fits_strip(14, true, 0., 428.));
        assert!(!fits_strip(15, true, 0., 428.));
        assert!(!fits_strip(130, true, 0., 428.));
        assert!(fits_strip(15, false, 0., 428.));
        assert!(fits_strip(13, false, 105., 428.));
    }
    #[test]
    fn episode_numbers_survive_trash_and_large_ranges_are_bounded() {
        let mut state = State::default();
        let mut season = Title::new("Series".into());
        season.film = false;
        season.set_series_progress(10, Some(130));
        let mut source = Title::new("Extras".into());
        source.film = false;
        source.set_series_progress(0, Some(20_000));
        let hidden = Uuid::new_v4();
        state.data.catalog.trash.push(hidden);
        for id in [hidden, source.id] {
            state.data.catalog.links.episodes.push(EpisodeLink {
                season: season.id,
                source: id,
                anchor: 10,
                episode: 1,
            });
        }
        state.data.titles.insert(source.id, source.clone());
        state.data.titles.insert(season.id, season.clone());
        let next = strip(&state, &season, 130, None, false, 670.).1;
        assert!(next.contains("10.2"), "{next}");
        let mut updated = state.data.clone();
        assert!(
            updated
                .titles
                .get_mut(&source.id)
                .unwrap()
                .toggle_episode(1)
        );
        state.replace_data(updated);
        let next = strip(&state, &season, 130, None, false, 670.).1;
        assert_eq!(next, "Далее  Серия 11");
        assert_eq!(state.episode_extras.get().unwrap().done, 1);
        state.show(source.id);
        assert!(state.episode_extras.get().is_none());
        let mut form = Form {
            season: season.id,
            source: source.id,
            anchor: " 10 ".into(),
            numbers: "1-5000,5001-10001".into(),
        };
        assert!(form.links(&state).is_err());
        form.numbers = "1-5000,5001-10000".into();
        let links = form.links(&state).unwrap();
        assert_eq!(links.len(), 10000);
        state.draft_links.episodes = links;
        let order = [season.id, source.id];
        let rows = by_source(&state, &order);
        assert_eq!(rows[&source.id].count, 10000);
        assert!(rows[&source.id].entries.is_empty());
        state.expanded_episodes.insert(source.id);
        let rows = by_source(&state, &order);
        assert_eq!(rows[&source.id].entries.len(), PAGE_SIZE);
        assert!(linked(&state, &rows[&source.id], false).is_some());
    }

    #[test]
    fn cinema_links_individual_episodes_and_updates_only_the_source() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let mut data = Cinema::default();
        for (name, total) in [("Сезон", 13), ("Спешлы", 4)] {
            let mut t = Title::new("Аниме".into());
            t.name = name.into();
            t.film = false;
            t.episodes = Some(total);
            data.catalog.ids.push(t.id);
            data.titles.insert(t.id, t);
        }
        let a = data.catalog.ids[0];
        let b = data.catalog.ids[1];
        data.catalog.links.add_work(a, "Тест", b);
        shell.cinema.replace_data(data);
        for act in [
            Action::Open(a),
            Action::Edit,
            Action::Links,
            Action::ShowLinkOrder(true),
            action(Edit::Open),
            action(Edit::Anchor("10".into())),
            action(Edit::Numbers("1, 3–4".into())),
            action(Edit::Apply),
            Action::FinishLinks(true),
            Action::Save,
            Action::EpisodePanel(true),
            Action::ToggleEpisode(b, 3),
        ] {
            let _ = shell.update(msg(act));
        }
        assert!(shell.cinema.episode_panel);
        let data = &shell.cinema.data;
        assert_eq!(
            data.links()
                .episodes
                .iter()
                .map(|e| (e.anchor, e.episode))
                .collect::<Vec<_>>(),
            [(10, 1), (10, 3), (10, 4)]
        );
        assert_eq!(data.titles[&a].seen, 0);
        assert_eq!(data.titles[&b].seen, 1);
        assert!(data.titles[&b].watched_episode(3));
        assert!(!data.titles[&b].watched_episode(1));
    }
    #[test]
    #[ignore = "creates an isolated cinema preview and screenshots"]
    fn render_episode_preview() {
        use crate::app::shell::visual_tests::{render, render_with_scroll_offset};
        use crate::storage::library::Library;
        let dir = tempfile::tempdir().unwrap();
        let base = std::env::var_os("DREAMLIST_EPISODE_PREVIEW")
            .map(PathBuf::from)
            .unwrap_or_else(|| dir.path().to_owned());
        let root = base.join("library");
        if !root.exists() {
            let lib = Library::create_for_ui(&root).unwrap();
            let old = lib.cinema().unwrap();
            let mut data = old.clone();
            for (i, (name, total, seen)) in [
                ("Повелитель тайн · Клоун", 13, 10),
                ("Спецвыпуски", 3, 1),
                ("Длинный сезон", 130, 87),
            ]
            .into_iter()
            .enumerate()
            {
                let mut t = Title::new("Аниме".into());
                t.name = name.into();
                t.film = false;
                t.status = WATCHING;
                t.set_series_progress(seen, Some(total));
                t.downloaded = true;
                t.ratings = [9, 5, 4, 5, 4];
                t.premiere = "2025".into();
                if i == 0 {
                    t.description =
                        "История Солнца и капитана разворачивается параллельно десятой серии."
                            .into();
                }
                data.catalog.ids.push(t.id);
                data.titles.insert(t.id, t);
            }
            let season = data.catalog.ids[0];
            let source = data.catalog.ids[1];
            data.catalog
                .links
                .add_work(season, "Повелитель тайн", source);
            for episode in 1..=3 {
                data.catalog.links.episodes.push(EpisodeLink {
                    season,
                    source,
                    anchor: 10,
                    episode,
                });
            }
            lib.save_cinema(&old, data, None).unwrap();
        }
        let session =
            crate::app::session::Session::connect(&base.join("settings"), &root, false, true)
                .unwrap();
        let mut shell = Shell::with_demo(false);
        shell.settings_dir = Some(base.join("settings"));
        let _ = shell.update(Message::Connected(Ok(session)));
        shell.size = iced::Size::new(1120., 760.);
        shell.nav.page = Page::Cinema;
        let ids = shell.cinema.data.catalog.ids.clone();
        let _ = shell.update(msg(Action::Open(ids[2])));
        let _ = shell.update(msg(Action::EpisodePanel(true)));
        shell.cinema.tick(1.);
        let x = 82. * 34.;
        shell.cinema.episode_offset = x;
        render_with_scroll_offset(
            &shell,
            "episodes-long-view",
            Some((
                iced::widget::Id::new(STRIP),
                iced::advanced::widget::operation::scrollable::AbsoluteOffset {
                    x: Some(x),
                    y: None,
                },
            )),
        );
        let _ = shell.update(msg(Action::Edit));
        shell.cinema.episode_offset = x;
        render_with_scroll_offset(
            &shell,
            "episodes-long",
            Some((
                iced::widget::Id::new(STRIP),
                iced::advanced::widget::operation::scrollable::AbsoluteOffset {
                    x: Some(x),
                    y: None,
                },
            )),
        );
        let _ = shell.update(msg(Action::Links));
        render(&shell, "episodes-independent");
        for a in [
            Action::Close,
            Action::Close,
            Action::Close,
            Action::Open(ids[0]),
        ] {
            let _ = shell.update(msg(a));
        }
        render(&shell, "episodes-counter");
        let _ = shell.update(msg(Action::EpisodePanel(true)));
        shell.cinema.tick(1.);
        render(&shell, "episodes-view");
        let _ = shell.update(msg(Action::EpisodePanel(false)));
        shell.cinema.tick(1.);
        let _ = shell.update(msg(Action::ToggleRail));
        shell.cinema.tick(1.);
        render(&shell, "episodes-hidden");
        let _ = shell.update(msg(Action::HoverRail(true)));
        shell.cinema.tick(1.);
        render(&shell, "episodes-hover");
        let _ = shell.update(msg(Action::HoverRail(false)));
        shell.cinema.tick(1.);
        let _ = shell.update(msg(Action::EpisodePanel(true)));
        shell.cinema.tick(1.);
        render(&shell, "episodes-wide");
        let _ = shell.update(msg(Action::EpisodePanel(false)));
        shell.cinema.tick(1.);
        let _ = shell.update(msg(Action::ToggleRail));
        shell.cinema.tick(1.);
        let _ = shell.update(msg(Action::Edit));
        render(&shell, "episodes-edit");
        shell.cinema.total = "15".into();
        shell.size = iced::Size::new(900., 640.);
        render(&shell, "episodes-edit15");
        shell.size = iced::Size::new(1120., 760.);
        shell.cinema.total = "13".into();
        let _ = shell.update(msg(Action::Links));
        let _ = shell.update(msg(Action::ShowLinkOrder(true)));
        render(&shell, "episodes-folded");
        let _ = shell.update(msg(Action::ToggleLinked(ids[1])));
        render(&shell, "episodes-list");
        render(&shell, "ep-help");
        for e in shell.cinema.draft_links.episodes.clone() {
            let _ = shell.update(msg(action(Edit::Remove(e))));
        }
        for edit in [Edit::Open, Edit::Anchor("10".into()), Edit::All] {
            let _ = shell.update(msg(action(edit)));
        }
        render(&shell, "episodes-form");
        let _ = shell.update(msg(action(Edit::Apply)));
        assert_eq!(shell.cinema.draft_links.episodes.len(), 3);
    }
}
