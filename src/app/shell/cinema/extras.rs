use super::*;
use iced::Alignment::Center;
use iced::widget::column;
use iced::widget::scrollable::{AbsoluteOffset, Direction, Scrollbar};

pub(super) const STRIP: &str = "extra-episode-lengths";
const GAP: f32 = 4.;
const FIT: u32 = 13;

impl State {
    pub(super) fn select_length(&mut self, n: u32) {
        self.length_selection = n;
        self.length_jump = n.to_string();
    }
    pub(super) fn length_limit(&self) -> u32 {
        self.total.trim().parse().unwrap_or(0)
    }
    pub(super) fn valid_jump(&self) -> bool {
        self.length_jump
            .trim()
            .parse::<u32>()
            .is_ok_and(|n| n == self.length_selection && n > 0 && n <= self.length_limit())
    }
    fn length_stride(&self) -> f32 {
        match self.length_limit() {
            0..=999 => 36.,
            1000..=99999 => 45.,
            _ => 72.,
        }
    }

    pub(super) fn reveal_length(&mut self) -> Task<Message> {
        self.length_offset = 0;
        if self.length_limit() <= FIT || self.draft.as_ref().is_some_and(|t| t.film) {
            return Task::none();
        }
        let stride = self.length_stride();
        self.length_offset = self
            .length_selection
            .saturating_sub(1 + (140. / stride) as u32);
        iced::widget::operation::scroll_to(
            STRIP,
            AbsoluteOffset {
                x: self.length_offset as f32 * stride,
                y: 0.,
            },
        )
    }

    fn length_window(&self) -> (u32, u32) {
        let count = self.length_limit();
        if count <= 64 {
            return (1, count);
        }
        // Overscan on both sides, including the final viewport after a jump.
        let first = self.length_offset.min(count - 1).saturating_sub(16) + 1;
        (first, first.saturating_add(47).min(count))
    }
}

fn episode_strip(c: &State, light: bool) -> Element<'static, Message> {
    let count = c.length_limit();
    let (start, end) = c.length_window();
    let stride = c.length_stride();
    let mut strip = row![].spacing(GAP).align_y(Center);
    for n in start..=end {
        let selected = n == c.length_selection;
        let custom = c.lengths.get(&n);
        let special = custom.is_some();
        let color = if special {
            tokens::accent(light)
        } else {
            tokens::muted(light)
        };
        let mark = container(Space::new())
            .height(4)
            .width(Fill)
            .style(move |theme| {
                container::Style::default()
                    .background(if special {
                        color
                    } else {
                        tokens::panel(theme).border.color
                    })
                    .border(iced::border::rounded(3))
            });
        let size = if n > 99999 { 10 } else { 12 };
        let label = text(n.to_string()).size(size);
        let label = if selected && custom.is_none() {
            label
        } else {
            label.color(color)
        };
        let cell = button(column![mark, label].spacing(5).align_x(Center))
            .width(if count <= FIT {
                Fill
            } else {
                iced::Length::Fixed(stride - GAP)
            })
            .padding([5, 1])
            .on_press(msg(Action::SelectLength(n)))
            .style(move |theme, status| {
                let mut style = tokens::control(theme, status, selected, false);
                if selected {
                    style.border.color = tokens::panel(theme).border.color;
                } else if status == button::Status::Active {
                    style.background = None;
                }
                style
            });
        let time = custom.unwrap_or(&c.minutes).trim();
        let hint = if time.is_empty() {
            format!("Серия {n} · Длительность не указана")
        } else {
            format!("Серия {n} · {time} мин")
        };
        strip = strip.push(link_hint(cell, hint));
    }
    if count <= FIT {
        return strip.into();
    }
    let rail = scrollable(
        container(strip).padding(
            iced::Padding::ZERO
                .left((start - 1) as f32 * stride)
                .right((count - end) as f32 * stride),
        ),
    )
    .id(STRIP)
    .direction(Direction::Horizontal(
        Scrollbar::new().width(3).scroller_width(3),
    ))
    .width(Fill)
    .height(40);
    let rail = if count > 64 {
        rail.on_scroll(move |v| {
            msg(Action::LengthOffset(
                (v.absolute_offset().x / stride) as u32,
            ))
        })
    } else {
        rail
    };
    let step = (290. / stride).floor() * stride;
    row![
        link_icon(
            "Предыдущие серии",
            Icon::Earlier,
            Some(Action::ScrollLengths(-step)),
            26.
        ),
        rail,
        link_icon(
            "Следующие серии",
            Icon::Next,
            Some(Action::ScrollLengths(step)),
            26.
        )
    ]
    .spacing(3)
    .align_y(Center)
    .into()
}

fn minutes(value: &str, episode: Option<u32>) -> Element<'_, Message> {
    let field = episode.map_or(Field::Minutes, Field::EpisodeLength);
    let mut input = text_input("—", value)
        .style(tokens::input)
        .size(14)
        .padding([6, 9])
        .width(75)
        .on_input(move |v| msg(Action::Field(field, v)));
    if episode.is_some() {
        input = input.id("extra-duration");
    }
    row![input, text("мин").size(13)]
        .spacing(6)
        .align_y(Center)
        .into()
}

fn alias_chip(i: usize, name: &str) -> Element<'static, Message> {
    let short = shorten_at(name, 329., 13.);
    let title = button(text(short.clone().unwrap_or_else(|| name.to_owned())).size(13))
        .padding([6, 9])
        .on_press(msg(Action::EditAlias(Some(i))))
        .style(|theme, s| tokens::neutral_control(theme, s, false));
    let title: Element<'static, Message> = if short.is_some() {
        link_hint(title, name.to_owned())
    } else {
        title.into()
    };
    let remove = button(Icon::Close.view().width(13).height(13))
        .padding(6)
        .on_press(msg(Action::RemoveAlias(i)))
        .style(|theme, s| tokens::neutral_control(theme, s, false));
    container(row![title, link_hint(remove, "Удалить название".into())].align_y(Center))
        .style(|theme| {
            container::Style::default()
                .background(
                    tokens::neutral_control(theme, button::Status::Active, false)
                        .background
                        .unwrap_or_else(|| tokens::surface(theme).into()),
                )
                .border(iced::border::rounded(9))
        })
        .into()
}

pub(super) fn view<'a>(c: &'a State, t: &Title, light: bool, fill: bool) -> Element<'a, Message> {
    let mut content = column![
        row![
            Icon::Clock.view().width(16).height(16),
            text(if t.film {
                "Длительность фильма"
            } else {
                "Одна серия"
            })
            .size(14),
            Space::new().width(Fill),
            minutes(&c.minutes, None)
        ]
        .spacing(8)
        .align_y(Center)
    ]
    .spacing(9);
    if !t.film && c.length_limit() > 0 {
        let n = c.length_selection;
        let mut edit = row![].align_y(Center).spacing(8);
        if c.length_limit() > FIT {
            let jump = text_input("№", &c.length_jump)
                .width(101)
                .size(13)
                .padding(6)
                .style(tokens::input)
                .on_input(|v| msg(Action::JumpLength(v)))
                .on_submit(msg(Action::SelectLength(n)));
            edit = edit
                .push(text("Серия").size(13))
                .push(link_hint(jump, "Перейти к серии по номеру".into()));
        } else {
            edit = edit.push(text(format!("Серия {n}")).size(14));
        }
        edit = edit.push(Space::new().width(Fill));
        if c.length_limit() > FIT && !c.valid_jump() && n <= c.length_limit() {
            let prompt = format!("Номер от 1 до {}", c.length_limit());
            edit = edit.push(text(prompt).size(13).color(tokens::muted(light)));
        } else if let Some(value) = c.lengths.get(&n) {
            edit = edit.push(minutes(value, Some(n))).push(link_icon(
                "Вернуть обычную длительность",
                Icon::Reset,
                Some(Action::RemoveLength(n)),
                28.,
            ));
        } else {
            if !c.minutes.trim().is_empty() {
                edit = edit.push(
                    text(format!("{} мин", c.minutes.trim()))
                        .size(13)
                        .color(tokens::muted(light)),
                );
            }
            edit = edit.push(
                button(
                    row![
                        Icon::Edit.view().width(14).height(14),
                        text("Изменить").size(13)
                    ]
                    .spacing(6)
                    .align_y(Center),
                )
                .padding([6, 9])
                .on_press(msg(Action::EditLength(n)))
                .style(|t, s| tokens::control(t, s, false, false)),
            );
        }
        content = content.push(episode_strip(c, light)).push(edit);
    }
    let add = button(
        row![
            Icon::New.view().width(15).height(15),
            text("Добавить").size(13)
        ]
        .align_y(Center)
        .spacing(5),
    )
    .padding([6, 8])
    .on_press(msg(Action::AddAlias))
    .style(|t, s| {
        let mut b = tokens::control(t, s, false, false);
        b.text_color = t.palette().primary;
        b
    });
    content = content.push(iced::widget::rule::horizontal(1)).push(
        row![
            Icon::Languages.view().width(16).height(16),
            text("Другие названия").size(14),
            Space::new().width(Fill),
            add
        ]
        .spacing(7)
        .align_y(Center),
    );
    if let Some(i) = c.editing_alias
        && let Some(value) = c.aliases.get(i)
    {
        content = content.push(
            row![
                text_input("Название для поиска", value)
                    .id("alias-edit")
                    .size(14)
                    .padding(7)
                    .style(tokens::input)
                    .on_input(move |v| msg(Action::Field(Field::Alias(i), v)))
                    .on_submit(msg(Action::EditAlias(None))),
                link_icon("Готово", Icon::Check, Some(Action::EditAlias(None)), 28.),
                link_icon(
                    "Удалить название",
                    Icon::Close,
                    Some(Action::RemoveAlias(i)),
                    28.
                )
            ]
            .spacing(5)
            .align_y(Center),
        );
    }
    let mut tags = row![].spacing(6).width(Fill);
    let mut any = false;
    for (i, alias) in c.aliases.iter().enumerate() {
        let title = alias.trim();
        if !title.is_empty() && c.editing_alias != Some(i) {
            tags = tags.push(alias_chip(i, title));
            any = true;
        }
    }
    let list: Element<'a, Message> = if any {
        tags.wrap().vertical_spacing(6).into()
    } else if c.editing_alias.is_none() {
        text("Добавьте варианты названия для поиска.")
            .size(13)
            .color(tokens::muted(light))
            .into()
    } else {
        Space::new().into()
    };
    content
        .push(
            scrollable(
                container(list)
                    .width(Fill)
                    .padding(iced::Padding::ZERO.right(10)),
            )
            .id("aliases")
            .height(Fill),
        )
        .height(if fill {
            Fill
        } else {
            iced::Length::Fixed(275.)
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extras_scroll_is_bounded_and_reaches_final_episode() {
        let mut c = State::default();
        for limit in [1, 11, 13, 14, 20, 999, 1000, 100_000, u32::MAX] {
            c.total = limit.to_string();
            for n in [1, limit / 2 + 1, limit] {
                c.select_length(n);
                let _ = c.reveal_length();
                let (start, end) = c.length_window();
                assert!((start..=end).contains(&n));
                assert!(end <= limit && end - start < 48);
                assert_eq!(c.length_limit() > FIT, limit > 13);
            }
        }
    }
    #[test]
    fn extras_unknown_count_hides_details_and_keeps_saved_durations() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        let mut title = Title::new("Сериалы".into());
        title.name = "Истории".into();
        title.film = false;
        title.set_series_progress(1, Some(12));
        let id = title.id;
        shell.cinema.data.catalog.ids.push(id);
        shell.cinema.data.titles.insert(id, title);
        for action in [
            Action::Open(id),
            Action::Edit,
            Action::ExtraSettings,
            Action::EditLength(1),
            Action::Field(Field::EpisodeLength(1), "45".into()),
            Action::DetailRatings(false),
            Action::Field(Field::Episodes, String::new()),
            Action::ExtraSettings,
            Action::Field(Field::Minutes, "24".into()),
            Action::JumpLength("15".into()),
            Action::EditLength(15),
        ] {
            let _ = shell.update(msg(action));
        }
        assert_eq!(shell.cinema.length_window(), (1, 0));
        assert!(!shell.cinema.valid_jump());
        assert_eq!(shell.cinema.length_offset, 0);
        assert_eq!(shell.cinema.lengths.len(), 1);
        let _ = shell.update(msg(Action::Save));
        assert!(shell.cinema.draft.is_none(), "{}", shell.cinema.error);
        let profile = &shell.cinema.data.journal[&id];
        assert_eq!(profile.minutes, Some("24".parse().unwrap()));
        assert_eq!(profile.episode_minutes[&1], "45".parse().unwrap());
        assert_eq!(shell.cinema.data.titles[&id].episodes, None);
        for action in [
            Action::Edit,
            Action::Field(Field::Episodes, "12".into()),
            Action::ExtraSettings,
        ] {
            let _ = shell.update(msg(action));
        }
        assert_eq!(shell.cinema.length_window(), (1, 12));
        assert_eq!(shell.cinema.lengths[&1], "45");
    }
    #[test]
    fn extras_scroll_keeps_selection_and_reveals_typed_episode() {
        let mut shell = Shell::with_demo(false);
        let c = &mut shell.cinema;
        c.total = "130".into();
        c.extra_settings = true;
        c.select_length(1);
        let _ = shell.update(msg(Action::LengthOffset(100)));
        let c = &shell.cinema;
        assert_eq!(c.length_selection, 1);
        let (start, end) = c.length_window();
        assert!(start > 1 && end == 130);
        let _ = shell.update(msg(Action::JumpLength("50".into())));
        let c = &shell.cinema;
        assert_eq!(c.length_selection, 50);
        assert!((c.length_offset..c.length_offset + 8).contains(&49));
    }
    #[test]
    fn extras_edit_reset_and_reopen() {
        let mut shell = Shell::with_demo(false);
        shell.demo = true;
        shell.nav.page = super::Page::Cinema;
        let mut t = Title::new("Сериалы".into());
        t.name = "Истории".into();
        t.film = false;
        t.set_series_progress(3, Some(25));
        let id = t.id;
        shell.cinema.data.catalog.ids.push(id);
        shell.cinema.data.titles.insert(id, t);
        let act = |s: &mut Shell, a| {
            let _ = s.update(msg(a));
        };
        for a in [
            Action::Open(id),
            Action::Edit,
            Action::ExtraSettings,
            Action::Field(Field::Minutes, "23,5".into()),
            Action::SelectLength(1),
            Action::EditLength(1),
            Action::Field(Field::EpisodeLength(1), "81".into()),
            Action::JumpLength("500".into()),
            Action::EditLength(1),
            Action::JumpLength("25".into()),
            Action::EditLength(25),
            Action::Field(Field::EpisodeLength(25), "50.5".into()),
            Action::AddAlias,
            Action::Field(Field::Alias(0), "Alternate, one".into()),
            Action::EditAlias(None),
            Action::AddAlias,
            Action::Field(Field::Alias(1), "Second".into()),
            Action::RemoveAlias(0),
            Action::Save,
        ] {
            act(&mut shell, a);
        }
        assert!(shell.cinema.draft.is_none(), "{}", shell.cinema.error);
        let p = &shell.cinema.data.journal[&id];
        assert_eq!(p.timing(1, 25, p.minutes, false), (6720, 0));
        assert!(p.history.is_empty());
        assert_eq!(shell.cinema.data.titles[&id].seen, 3);
        for a in [
            Action::Edit,
            Action::ExtraSettings,
            Action::EditAlias(Some(0)),
            Action::Field(Field::Alias(0), "Second, renamed".into()),
            Action::RemoveLength(1),
            Action::DetailRatings(false),
            Action::Field(Field::Episodes, "20".into()),
            Action::Save,
        ] {
            act(&mut shell, a);
        }
        assert!(shell.cinema.extra_settings && !shell.cinema.error.is_empty());
        assert_eq!(shell.cinema.length_selection, 25);
        act(&mut shell, Action::RemoveLength(25));
        act(&mut shell, Action::Save);
        assert!(shell.cinema.draft.is_none(), "{}", shell.cinema.error);
        let p = &shell.cinema.data.journal[&id];
        assert!(p.episode_minutes.is_empty());
        assert_eq!(journal::alias_rows(&p.aliases), ["Second, renamed"]);
        assert_eq!(shell.cinema.data.titles[&id].seen, 3);
        act(&mut shell, Action::Edit);
        act(&mut shell, Action::ExtraSettings);
        act(&mut shell, Action::JumpLength("99".into()));
        assert!(!shell.cinema.valid_jump());
        act(&mut shell, Action::EditLength(1));
        assert!(shell.cinema.lengths.is_empty());
        act(&mut shell, Action::Field(Field::Episodes, String::new()));
        act(&mut shell, Action::JumpLength("1234".into()));
        assert!(!shell.cinema.valid_jump());
        act(&mut shell, Action::EditLength(1234));
        assert!(shell.cinema.lengths.is_empty());
        act(
            &mut shell,
            Action::Field(Field::EpisodeLength(1234), "42,5".into()),
        );
        act(&mut shell, Action::Save);
        assert!(shell.cinema.draft.is_none(), "{}", shell.cinema.error);
        assert!(shell.cinema.data.journal[&id].episode_minutes.is_empty());
        assert_eq!(shell.cinema.data.titles[&id].episodes, None);
        assert_eq!(shell.cinema.data.titles[&id].seen, 3);
    }
}
