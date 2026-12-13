use super::*;
use crate::storage::cinema::SeasonNumber;
use iced::widget::column;
use std::num::NonZeroU16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Label {
    pub number: usize,
    pub part: Option<NonZeroU16>,
}

impl Label {
    pub fn chip(self) -> String {
        let mut label = self.number.to_string();
        if let Some(part) = self.part {
            for digit in part.to_string().bytes() {
                label.push(
                    ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][(digit - b'0') as usize],
                );
            }
        }
        label
    }
    pub fn long(self) -> String {
        match self.part {
            Some(part) => format!("Сезон {}, часть {part}", self.number),
            None => format!("Сезон {}", self.number),
        }
    }
    pub fn width(self) -> f32 {
        (self.chip().chars().count() as f32 * 8. + 9.).max(PART_BUTTON_SIZE)
    }
}

fn named_number(name: &str, keyword: &str) -> Option<NonZeroU16> {
    let mut words = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty());
    while let Some(word) = words.next() {
        if word == keyword
            && let Some(number) = words.clone().next().and_then(|s| s.parse().ok())
        {
            return Some(number);
        }
    }
    None
}

pub(super) fn labels_for(data: &Cinema, parts: &[Uuid]) -> Vec<Label> {
    labels_impl(data, parts, None)
}

pub(super) fn season_count(labels: &[Label]) -> usize {
    labels
        .iter()
        .map(|label| label.number)
        .collect::<std::collections::HashSet<_>>()
        .len()
}

pub(super) fn draft_labels(c: &State, parts: &[Uuid]) -> Vec<Label> {
    labels_impl(&c.data, parts, Some(c))
}
fn labels_impl(data: &Cinema, parts: &[Uuid], editor: Option<&State>) -> Vec<Label> {
    let mut previous = None::<Label>;
    parts
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let draft = editor.filter(|c| c.current == Some(*id));
            let title = draft
                .and_then(|c| c.draft.as_ref())
                .unwrap_or_else(|| &data.titles[id]);
            let manual = match draft {
                Some(c) => parse(&c.season, &c.part).ok().flatten(),
                None => data.season_numbers.get(id).copied(),
            };
            let mut label = Label {
                number: i + 1,
                part: None,
            };
            if !title.film {
                let (season, part) = if let Some(manual) = manual {
                    (Some(manual.season), manual.part)
                } else {
                    let name = title.name.to_lowercase();
                    (named_number(&name, "сезон"), named_number(&name, "часть"))
                };
                label.part = part;
                label.number = season.map_or_else(
                    || match previous {
                        Some(prev) if part.is_some() && prev.part.is_some() && part > prev.part => {
                            prev.number
                        }
                        Some(prev) => prev.number + 1,
                        None => 1,
                    },
                    |n| n.get() as usize,
                );
            }
            previous = Some(label);
            label
        })
        .collect()
}

pub(super) fn parse(season: &str, part: &str) -> Result<Option<SeasonNumber>, &'static str> {
    let (season, part) = (season.trim(), part.trim());
    if season.is_empty() && part.is_empty() {
        return Ok(None);
    }
    let season = season
        .parse()
        .map_err(|_| "Укажите номер сезона от 1 до 65535")?;
    let part = if part.is_empty() {
        None
    } else {
        Some(
            part.parse()
                .map_err(|_| "Укажите номер части от 1 до 65535")?,
        )
    };
    Ok(Some(SeasonNumber { season, part }))
}

pub(super) fn fields(c: &State) -> Element<'_, Message> {
    let input = |label: &'static str, value: &str, key: Field| {
        column![
            text(label).size(12),
            text_input("Авто", value)
                .padding(6)
                .size(13)
                .style(framed_input)
                .on_input(move |s| msg(Action::Field(key, s)))
        ]
        .spacing(4)
        .width(Fill)
    };
    link_hint(
        row![
            input("Сезон", &c.season, Field::Season),
            input("Часть", &c.part, Field::Part)
        ]
        .spacing(6),
        "Например, сезон 4 и часть 2 → 4². Очистите оба поля для автоматической нумерации.".into(),
    )
}

pub(super) fn navigation(
    data: &Cinema,
    id: Uuid,
    light: bool,
) -> Option<Element<'static, Message>> {
    let (chronology, _) = data.links().find(id)?;
    let index = chronology.order.iter().position(|&item| item == id)?;
    let visible = |item: &&Uuid| !data.catalog.trash.contains(item);
    let previous = chronology.order[..index]
        .iter()
        .rev()
        .find(visible)
        .copied();
    let next = chronology.order[index + 1..].iter().find(visible).copied();
    if previous.is_none() && next.is_none() {
        return None;
    }
    let mut bar = row![
        link_icon(
            "Назад по хронологии",
            Icon::Earlier,
            previous.map(Action::Open),
            32.
        ),
        Space::new().width(Fill)
    ]
    .align_y(iced::Alignment::Center);
    if let Some(target) = next {
        let t = &data.titles[&target];
        let full = t.name_in_links();
        let (_, work) = data.links().find(target)?;
        let name = if work.titles.len() == 1 && !work.short.is_empty() && t.link_name.is_empty() {
            work.short.as_str()
        } else if t.link_name.is_empty() {
            full.strip_prefix(&chronology.name)
                .and_then(|s| s.strip_prefix(" — "))
                .unwrap_or(full)
        } else {
            full
        };
        let name = name.replace(['\r', '\n'], " ");
        let name = shorten_at(&name, 295., 13.).unwrap_or(name);
        let content = row![
            column![
                text("Следующее произведение")
                    .size(11)
                    .color(tokens::muted(light)),
                text(name).size(13)
            ],
            Icon::Next.view().width(17).height(17)
        ]
        .spacing(14)
        .align_y(iced::Alignment::Center);
        bar = bar.push(link_hint(
            button(content)
                .padding([4, 10])
                .on_press(msg(Action::Open(target)))
                .style(|theme, status| {
                    let mut style = tokens::control(theme, status, false, false);
                    let accent = theme.palette().primary;
                    style.background = Some(
                        accent
                            .scale_alpha(if status == button::Status::Active {
                                0.11
                            } else {
                                0.21
                            })
                            .into(),
                    );
                    style.border.color = accent.scale_alpha(0.36);
                    style.border.width = 1.;
                    style
                }),
            full.into(),
        ));
    } else {
        bar = bar.push(
            text("Конец хронологии")
                .size(12)
                .color(tokens::muted(light)),
        );
    }
    Some(bar.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (Cinema, Vec<Uuid>) {
        let mut data = Cinema::default();
        let mut ids = vec![];
        for name in [
            "Сезон 1",
            "Сезон 2",
            "Сезон 3",
            "Сезон 4, часть 1",
            "Сезон 4, часть 2",
            "Финал",
            "Меч Оратории",
        ] {
            let mut t = Title::new("Аниме".into());
            t.name = name.into();
            t.film = false;
            t.set_series_progress(12, Some(12));
            ids.push(t.id);
            data.catalog.ids.push(t.id);
            data.titles.insert(t.id, t);
        }
        for &id in &ids[1..6] {
            data.join(ids[0], id);
        }
        data.catalog.links.add_work(ids[0], "Сериал", ids[6]);
        (data, ids)
    }
    #[test]
    fn season_parts_automatic_and_manual() {
        let (mut data, ids) = sample();
        let chips = |d: &Cinema| {
            labels_for(d, &ids[..6])
                .iter()
                .map(|n| n.chip())
                .collect::<Vec<_>>()
        };
        assert_eq!(chips(&data), ["1", "2", "3", "4¹", "4²", "5"]);
        assert_eq!(season_count(&labels_for(&data, &ids[..6])), 5);
        data.season_numbers
            .insert(ids[5], parse("4", "13").unwrap().unwrap());
        assert_eq!(chips(&data)[5], "4¹³");
        assert_eq!(season_count(&labels_for(&data, &ids[..6])), 4);
        assert_eq!(parse("", "").unwrap(), None);
        for bad in [("", "1"), ("1", "0"), ("-1", ""), ("4", "a")] {
            assert!(parse(bad.0, bad.1).is_err())
        }
    }
    #[test]
    fn cinema_rail_preference_survives_restart() {
        let settings = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let (data, ids) = sample();
        for (i, hidden) in [false, true, false].into_iter().enumerate() {
            let session = Session::connect(settings.path(), root.path(), i == 0, false).unwrap();
            let mut shell = Shell::with_demo(false);
            shell.settings_dir = Some(settings.path().into());
            // Load preferences without launching background optimization workers
            // that retain the exclusive library lock beyond the shell lifetime.
            let token = shell.loader.switch_library();
            assert!(shell.loader.complete(token, Ok(Some(session))));
            shell.restore_selected_tabs();
            shell.cinema.replace_data(data.clone());
            let _ = shell.update(msg(Action::Open(ids[0])));
            assert_eq!(shell.cinema.rail_hidden, hidden);
            assert_eq!(shell.cinema.rail_motion.value(), u8::from(hidden) as f32);
            let _ = shell.update(msg(Action::ToggleRail));
            assert_eq!(shell.cinema.rail_hidden, !hidden);
        }
    }

    #[test]
    fn season_draft_and_rail_survive_navigation() {
        let (data, ids) = sample();
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::Cinema;
        shell.cinema.replace_data(data);
        for a in [
            Action::Open(ids[0]),
            Action::ToggleRail,
            Action::Open(ids[1]),
            Action::Edit,
            Action::Field(Field::Season, "4".into()),
            Action::Field(Field::Part, "2".into()),
            Action::Save,
        ] {
            let _ = shell.update(msg(a));
        }
        assert!(shell.cinema.rail_hidden);
        assert_eq!(shell.cinema.rail_motion.value(), 1.);
        assert_eq!(
            shell.cinema.data.season_numbers.get(&ids[1]),
            parse("4", "2").unwrap().as_ref()
        );
        for a in [
            Action::Edit,
            Action::Field(Field::Season, "".into()),
            Action::Field(Field::Part, "".into()),
            Action::Save,
        ] {
            let _ = shell.update(msg(a));
        }
        assert!(shell.cinema.data.season_numbers.is_empty());
        let _ = shell.update(msg(Action::ToggleRail));
        let _ = shell.update(msg(Action::ToggleRail));
        assert!(!shell.cinema.rail_motion.active());
        for _ in 0..6 {
            let _ = shell.update(msg(Action::ToggleRail));
            shell.cinema.tick(0.03);
        }
        shell.cinema.tick(1.);
        assert!(!shell.cinema.rail_motion.active());
    }

    #[test]
    #[ignore = "renders the chronology controls on a local copy"]
    fn render_season_controls() {
        use crate::app::shell::visual_tests::render;
        let Some(path) = std::env::var_os("DREAMLIST_SEASON_PREVIEW") else {
            return;
        };
        let lib =
            crate::storage::library::Library::open_for_ui(std::path::Path::new(&path)).unwrap();
        let data = lib.cinema().unwrap();
        let id = data
            .titles
            .values()
            .find(|t| t.name == "Может, я встречу тебя в подземелье? — сезон 1")
            .unwrap()
            .id;
        let parts = data.visible_parts(id);
        let source = data
            .links()
            .episodes
            .iter()
            .find(|e| e.season == id)
            .unwrap()
            .source;
        let mut shell = Shell::with_demo(true);
        shell.size = Size::new(1120., 760.);
        shell.nav.page = Page::Cinema;
        shell.cinema.replace_data(data);
        shell.cinema.query = "Может, я встречу".into();
        let mut show = |a: Action, name: &str| {
            let _ = shell.update(msg(a));
            shell.cinema.tick(1.);
            if !name.is_empty() {
                render(&shell, name);
            }
        };
        show(Action::Open(id), "season-open");
        show(Action::ToggleRail, "season-hidden");
        show(Action::Open(parts[4]), "");
        show(Action::Edit, "");
        show(Action::Field(Field::Season, "4".into()), "");
        show(Action::Field(Field::Part, "2".into()), "season-edit");
        show(Action::Links, "season-works");
        show(Action::ShowLinkOrder(true), "season-order");
        show(Action::ToggleLinked(source), "season-order-open");
    }
}
