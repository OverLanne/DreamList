//! Shared compact controls for notes and cinema. Timings belong to the
//! section change, so changing a value never replays the entrance.
use super::*;
use iced::widget::{Space, column};

pub(super) fn reveal<'a>(
    start: Option<Instant>,
    delay: u64,
    child: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    motion(MotionFx::FilterRow(start, delay), child)
}

pub(super) fn style(
    theme: &iced::Theme,
    state: button::Status,
    active: bool,
    focus: bool,
) -> button::Style {
    let mut style = tokens::control(theme, state, false, focus);
    let accent = theme.palette().primary;
    if active {
        let hover = state == button::Status::Hovered;
        style.background =
            Some(tokens::selected_fill(theme, hover, if hover { 0.17 } else { 0.11 }).into());
        style.text_color = accent;
    }
    if !focus {
        style.border.color = if active {
            tokens::highlight(theme).scale_alpha(0.32)
        } else {
            tokens::panel(theme).border.color
        };
    }
    style
}

pub(super) fn segment_style(
    theme: &iced::Theme,
    state: button::Status,
    active: bool,
    focused: bool,
) -> button::Style {
    let mut segment = style(theme, state, active, focused);
    if !active && !focused {
        segment.border.width = 0.;
    }
    segment
}

// One random seed per launch. Sorting, filtering and redraws preserve the icon.
fn pick(key: impl std::hash::Hash, pool: &[Icon]) -> Icon {
    use std::hash::{BuildHasher, RandomState};
    static SEED: std::sync::LazyLock<RandomState> = std::sync::LazyLock::new(RandomState::new);
    pool[SEED.hash_one(key) as usize % pool.len()]
}
fn tile_icon(glyph: Icon) -> Icon {
    use Icon::*;
    let alternate = match glyph {
        Calendar => CalendarDays,
        Clock => HistoryClock,
        Hash => Numbered,
        Type => TextLines,
        CalendarPlus => PlusPage,
        Star => Heart,
        ScoreBars => Star,
        Flag => Pennant,
        Film => VideoCamera,
        Download => SaveDown,
        StackLayers => Pages,
        CircleCheck => Check,
        CircleMinus => Minus,
        _ => return glyph,
    };
    pick(glyph as usize, &[glyph, alternate])
}
fn tag_icon(id: TagId) -> Icon {
    use Icon::*;
    pick(
        id,
        &[
            Tag, Bookmark, Leaf, Spark, Diamond, Mountain, Moon, Sun, Star, Flag, Hash, Links,
        ],
    )
}
pub(super) fn heading(glyph: Icon, label: &'static str) -> Element<'static, Message> {
    row![
        glyph
            .view()
            .width(17)
            .height(17)
            .style(|t, _| iced::widget::svg::Style {
                color: Some(t.palette().primary)
            }),
        text(label)
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..crate::ui::fonts::FAMILY
            })
            .size(13)
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .into()
}
pub(super) fn tile(
    label: impl Into<String>,
    glyph: Icon,
    active: bool,
    focused: bool,
    action: Option<Message>,
) -> Element<'static, Message> {
    detail_tile(
        label.into(),
        tile_icon(glyph),
        active,
        focused,
        action,
        TileKind::Normal,
    )
}
enum TileKind {
    Normal,
    Tag(TagId),
    Media(String),
}
fn detail_tile(
    label: String,
    glyph: Icon,
    active: bool,
    focused: bool,
    action: Option<Message>,
    kind: TileKind,
) -> Element<'static, Message> {
    let (tag_id, detail) = match kind {
        TileKind::Tag(id) => (Some(id), None),
        TileKind::Media(value) => (None, Some(value)),
        TileKind::Normal => (None, None),
    };
    let compact = tag_id.is_some();
    let size = if compact { 16 } else { 20 };
    let content = column![
        glyph
            .view()
            .width(size)
            .height(size)
            .style(move |theme, _| iced::widget::svg::Style {
                color: Some(match tag_id {
                    Some(id) => tokens::tag_color(theme, id),
                    None if active => theme.palette().primary,
                    None => theme.palette().text,
                })
            })
            .opacity(if compact || active { 1. } else { 0.68 }),
        container(text(label).size(12).wrapping(text::Wrapping::None)).clip(true)
    ]
    .extend(detail.map(|value| {
        Element::from(text(value).size(11).style(|t: &iced::Theme| text::Style {
            color: Some(t.palette().text.scale_alpha(0.65)),
        }))
    }))
    .align_x(iced::Alignment::Center)
    .spacing(if compact { 4 } else { 6 });
    button(container(content).center_x(Fill))
        .width(Fill)
        .padding(if compact { [7, 7] } else { [10, 7] })
        .style(move |t, s| style(t, s, active, focused))
        .on_press_maybe(action)
        .into()
}

#[derive(Clone, Copy)]
pub(super) enum Order {
    Date,
    Name,
    Number,
    Priority,
}

pub(super) fn direction_words(order: Order) -> [&'static str; 2] {
    match order {
        Order::Date => ["Сначала новые", "Сначала старые"],
        Order::Name => ["От Я до А", "От А до Я"],
        Order::Number => [labels::PO_UBYVANIYU, labels::PO_VOZRASTANIYU],
        Order::Priority => ["Сначала высокий", "Сначала низкий"],
    }
}

pub(super) fn direction(
    asc: bool,
    order: Order,
    focus: Option<bool>,
    reverse: Option<Message>,
) -> Element<'static, Message> {
    let words = direction_words(order);
    paired_choice(
        "filter-direction",
        asc,
        focus,
        reverse,
        [
            (Icon::SortDescending, labels::PO_UBYVANIYU),
            (Icon::SortAscending, labels::PO_VOZRASTANIYU),
        ],
        words,
    )
}

pub(super) fn paired_choice(
    id: &'static str,
    selected: bool,
    focus: Option<bool>,
    toggle: Option<Message>,
    choices: [(Icon, &'static str); 2],
    words: [&'static str; 2],
) -> Element<'static, Message> {
    let choice = |second: bool| {
        let active = second == selected;
        let (icon, label) = choices[second as usize];
        crate::ui::tooltip::hint(
            button(
                container(
                    icon.view()
                        .width(16)
                        .height(16)
                        .style(move |theme, _| iced::widget::svg::Style {
                            color: Some(if active {
                                theme.palette().primary
                            } else {
                                theme.palette().text
                            }),
                        })
                        .opacity(if active { 1. } else { 0.66 }),
                )
                .center_x(38.5)
                .center_y(33),
            )
            .padding(0)
            .style(move |t, s| segment_style(t, s, active, focus == Some(second)))
            .on_press_maybe(
                toggle
                    .clone()
                    .map(|m| if active { Message::Noop } else { m }),
            ),
            label,
            iced::widget::tooltip::Position::Bottom,
        )
    };
    row![
        container(row![choice(false), choice(true)].spacing(3))
            .padding(4)
            .style(|t| container::Style {
                border: tokens::panel(t).border.rounded(11),
                ..tokens::panel(t)
            })
            .id(id),
        text(words[selected as usize])
            .size(12)
            .style(|t: &iced::Theme| text::Style {
                color: Some(t.palette().text.scale_alpha(0.66))
            })
    ]
    .spacing(7)
    .align_y(iced::Alignment::Center)
    .into()
}

impl Shell {
    pub(super) fn note_sort_panel(&self) -> Element<'static, Message> {
        use crate::domain::query::Direction;
        let sort = self.nav.list.sort;
        let asc = matches!(self.nav.list.direction, Direction::Ascending);
        let enabled = !self.nav.saving;
        let mut choices = row![].spacing(8);
        for (criterion, icon) in SortBy::ALL.into_iter().zip([
            Icon::Calendar,
            Icon::Hash,
            Icon::CalendarPlus,
            Icon::Clock,
            Icon::Type,
        ]) {
            let label = criterion.to_string();
            let message = Message::Sort(criterion);
            let tile = tile(
                label.clone(),
                icon,
                sort == criterion,
                self.keyboard_focus && self.focus == Some(Focus::Sort(criterion)),
                enabled.then_some(message.clone()),
            );
            choices = choices.push(self.accessible_control(
                format!("notes-sort-{criterion:?}"),
                &label,
                enabled,
                message,
                tile,
            ));
        }
        let order = match sort {
            SortBy::Title => Order::Name,
            SortBy::Number => Order::Number,
            _ => Order::Date,
        };
        let arrows = direction(
            asc,
            order,
            (self.keyboard_focus && self.focus == Some(Focus::Direction)).then_some(!asc),
            enabled.then_some(Message::Direction),
        );
        let arrows = self.accessible_control(
            "notes-sort-direction".into(),
            if asc {
                labels::PO_UBYVANIYU
            } else {
                labels::PO_VOZRASTANIYU
            },
            enabled,
            Message::Direction,
            arrows,
        );
        let grouping = self.accessible_control(
            "group-by-tags".into(),
            labels::GRUPPIROVAT_PO_TEGAM,
            true,
            Message::Group,
            iced::widget::toggler(self.grouped)
                .label(labels::GRUPPIROVAT_PO_TEGAM)
                .text_size(13)
                .style(tokens::switch)
                .on_toggle(|_| Message::Group),
        );
        column![
            reveal(self.notes_reveal, 0, choices),
            reveal(
                self.notes_reveal,
                90,
                row![arrows, Space::new().width(Fill), grouping]
                    .spacing(10)
                    .align_y(iced::Alignment::Center)
            )
        ]
        .spacing(14)
        .into()
    }
}

pub(super) fn parse_day(value: &str) -> Option<chrono::NaiveDate> {
    use chrono::Datelike;
    chrono::NaiveDate::parse_from_str(value.trim(), "%d.%m.%Y")
        .ok()
        .filter(|d| (1..=9999).contains(&d.year()))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Today,
    Yesterday,
    Week,
    Month,
}
impl Period {
    pub(super) const ALL: [Self; 4] = [Self::Today, Self::Yesterday, Self::Week, Self::Month];
    pub(super) fn bounds(self, today: chrono::NaiveDate) -> (chrono::NaiveDate, chrono::NaiveDate) {
        let (start, end) = match self {
            Self::Today => (0, 0),
            Self::Yesterday => (1, 1),
            Self::Week => (6, 0),
            Self::Month => (29, 0),
        };
        (
            today - chrono::Duration::days(start),
            today - chrono::Duration::days(end),
        )
    }
    fn label(self) -> &'static str {
        match self {
            Self::Today => "Сегодня",
            Self::Yesterday => "Вчера",
            Self::Week => "7 дней",
            Self::Month => "30 дней",
        }
    }
}
fn clamp_week(end: chrono::NaiveDate) -> chrono::NaiveDate {
    end.clamp(
        chrono::NaiveDate::from_ymd_opt(1, 1, 7).unwrap(),
        chrono::NaiveDate::from_ymd_opt(9999, 12, 31).unwrap(),
    )
}
pub(super) fn shift_week(end: chrono::NaiveDate, next: bool) -> Option<chrono::NaiveDate> {
    let date = clamp_week(end + chrono::Duration::days(if next { 7 } else { -7 }));
    (date != end).then_some(date)
}
impl Shell {
    pub(super) fn filter_days(&self) -> [chrono::NaiveDate; 7] {
        let end = self
            .week_end
            .unwrap_or_else(|| chrono::Local::now().date_naive());
        let end = clamp_week(end);
        std::array::from_fn(|i| end - chrono::Duration::days(6 - i as i64))
    }
    pub(super) fn note_media_panel(&self) -> Element<'static, Message> {
        use crate::domain::model::MediaKind;
        let filter = &self.nav.list.filter;
        let mut counts = [0usize; 3];
        for card in &self.cards {
            let media = &card.manifest.media;
            counts[2] += media.is_empty() as usize;
            let mut present = [false; 2];
            for m in media {
                present[match m.kind {
                    MediaKind::Photo => 0,
                    MediaKind::Video => 1,
                }] = true;
                if present == [true, true] {
                    break;
                }
            }
            counts[0] += present[0] as usize;
            counts[1] += present[1] as usize;
        }
        let mut types = row![].spacing(8);
        for ((label, icon, focus, action, active), count) in [
            (
                labels::FOTO,
                Icon::Picture,
                Focus::FilterPhoto,
                Message::FilterPhoto,
                filter.photos,
            ),
            (
                labels::VIDEO,
                Icon::Film,
                Focus::FilterVideo,
                Message::FilterVideo,
                filter.videos,
            ),
            (
                "Без медиа",
                Icon::FileText,
                Focus::NoMedia,
                Message::NoMedia,
                filter.no_media,
            ),
        ]
        .into_iter()
        .zip(counts)
        {
            let detail = format!("{count} из {}", self.cards.len());
            let tile = detail_tile(
                label.into(),
                tile_icon(icon),
                active,
                self.keyboard_focus && self.focus.as_ref() == Some(&focus),
                Some(action.clone()),
                TileKind::Media(detail.clone()),
            );
            types = types.push(self.accessible_control(
                format!("notes-{focus:?}"),
                &format!("{label}, {detail}"),
                true,
                action,
                tile,
            ));
        }
        column![
            reveal(self.notes_reveal, 0, heading(Icon::Attach, "Тип вложений")),
            reveal(self.notes_reveal, 90, types)
        ]
        .spacing(10)
        .into()
    }

    pub(super) fn tag_columns(&self) -> usize {
        (((self.size.width - 300.) / 112.) as usize).clamp(4, 10)
    }
    pub(super) fn note_tags_panel(&self) -> Element<'_, Message> {
        let search = stack![
            text_input(labels::NAYTI_TEG, &self.filter_tag_search)
                .id("filter-tag-search")
                .style(tokens::input)
                .on_input(Message::FilterTagSearch)
                .padding(iced::Padding {
                    top: 8.,
                    right: 38.,
                    bottom: 8.,
                    left: 10.
                })
                .width(Fill),
            container(if self.filter_tag_search.is_empty() {
                Element::from(iced::widget::Space::new())
            } else {
                self.action(
                    labels::OCHISTIT_POISK_TEGOV,
                    Focus::ClearTagSearch,
                    Message::ClearTagSearch,
                    false,
                )
            })
            .align_right(Fill),
        ];
        let filter = &self.nav.list.filter;
        let all = matches!(filter.tag_match, crate::domain::query::TagMatch::All);
        let mode = |label: &'static str, glyph: Icon, active: bool| {
            let focused = !active && self.keyboard_focus && self.focus == Some(Focus::FilterMode);
            let action = if active {
                Message::Noop
            } else {
                Message::FilterMode
            };
            let hint = if matches!(glyph, Icon::AnyTag) {
                "Хотя бы один из выбранных тегов"
            } else {
                "Все выбранные теги одновременно"
            };
            crate::ui::tooltip::hint(
                self.accessible_control(
                    format!("filter-mode-{label}"),
                    &format!("{label} — {hint}"),
                    true,
                    action.clone(),
                    button(
                        container(
                            row![
                                glyph.view().width(16).height(16).style(move |t, _| {
                                    iced::widget::svg::Style {
                                        color: Some(if active {
                                            t.palette().primary
                                        } else {
                                            tokens::muted(t.palette().background.r >= 0.5)
                                        }),
                                    }
                                }),
                                text(label).size(12)
                            ]
                            .spacing(6)
                            .align_y(iced::Alignment::Center),
                        )
                        .center_x(100),
                    )
                    .padding([6, 4])
                    .style(move |t, s| segment_style(t, s, active, focused))
                    .on_press(action),
                ),
                hint,
                iced::widget::tooltip::Position::Bottom,
            )
        };
        let modes = container(
            row![
                mode(labels::LYUBOY_TEG, Icon::AnyTag, !all),
                mode(labels::VSE_TEGI, Icon::MatchAll, all)
            ]
            .spacing(3),
        )
        .padding(3)
        .style(tokens::card_frame);
        let header = row![search, modes]
            .spacing(10)
            .align_y(iced::Alignment::Center);
        let mut grid = column![].spacing(6).width(Fill);
        let cols = self.tag_columns();
        let tags: Vec<_> = self.matching_filter_tags().collect();
        if tags.is_empty() {
            grid = grid.push(
                text("Нет тегов")
                    .size(13)
                    .color(tokens::muted(self.light_theme)),
            );
        }
        let mut captions = self.filter_tag_captions.borrow_mut();
        if captions.len() > self.tags.len() + 64 {
            captions.clear();
        }
        let label_width = ((self.size.width - 340.) / cols as f32 - 20.).clamp(78., 180.);
        for chunk in tags.chunks(cols) {
            let mut line = row![].spacing(8);
            for tag in chunk {
                let active = filter.tags.contains(&tag.id);
                let focus = Focus::FilterTag(tag.id);
                let action = Message::FilterTag(tag.id);
                let item = detail_tile(
                    captions
                        .entry(tag.id)
                        .or_default()
                        .filter_tag(&tag.name, label_width),
                    if active {
                        Icon::Check
                    } else {
                        tag_icon(tag.id)
                    },
                    active,
                    self.keyboard_focus && self.focus.as_ref() == Some(&focus),
                    (!self.nav.saving).then_some(action.clone()),
                    TileKind::Tag(tag.id),
                );
                line = line.push(self.accessible_control(
                    format!("tag:{focus:?}"),
                    &tag.name,
                    !self.nav.saving,
                    action,
                    crate::ui::tooltip::hint(
                        item,
                        tag.name.clone(),
                        iced::widget::tooltip::Position::Top,
                    ),
                ));
            }
            for _ in chunk.len()..cols {
                line = line.push(Space::new().width(Fill));
            }
            grid = grid.push(line);
        }
        column![
            reveal(self.notes_reveal, 0, header),
            reveal(
                self.notes_reveal,
                90,
                scrollable(grid.padding(iced::Padding::default().right(8)))
                    .id("filter-tag-results")
                    .height(Fill)
                    .width(Fill)
            )
        ]
        .spacing(8)
        .into()
    }

    pub(super) fn note_dates_panel(&self) -> Element<'static, Message> {
        use chrono::Datelike;
        let days = self.filter_days();
        let today = chrono::Local::now().date_naive();
        let filter = &self.nav.list.filter;
        let focused = |f| self.keyboard_focus && self.focus == Some(f);
        let all_focus = focused(Focus::AllDates);
        let all = self.filter_from.is_empty() && self.filter_through.is_empty();
        let reset = button(text("Всё время").size(12))
            .padding([6, 10])
            .style(move |t, s| style(t, s, all, all_focus))
            .on_press(Message::AllDates);
        let mut presets = row![].spacing(6);
        for p in Period::ALL {
            let (a, b) = p.bounds(today);
            let active = self.date_anchor.is_none()
                && self.filter_date_error.is_empty()
                && filter.from == Some(a)
                && filter.through == Some(b);
            let focus = focused(Focus::DatePreset(p));
            let action = Message::DatePreset(p);
            presets = presets.push(
                self.accessible_control(
                    format!("date-{p:?}"),
                    p.label(),
                    true,
                    action.clone(),
                    button(text(p.label()).size(12))
                        .padding([6, 10])
                        .style(move |t, s| style(t, s, active, focus))
                        .on_press(action),
                ),
            );
        }
        let info: Element<'_, Message> = if self.filter_date_error.is_empty() {
            container(
                text({
                    let years = if days[0].year() == days[6].year() {
                        days[0].year().to_string()
                    } else {
                        format!("{}–{}", days[0].year(), days[6].year())
                    };
                    if self.date_anchor.is_some() {
                        format!("{years} · Вторая дата")
                    } else {
                        years
                    }
                })
                .size(12)
                .color(tokens::muted(self.light_theme)),
            )
            .center_x(Fill)
            .into()
        } else {
            self.validation_slot(
                if self.filter_date_error == labels::NACHALO_DIAPAZONA_POZZHE_KONTSA {
                    "Начало позже конца"
                } else {
                    &self.filter_date_error
                },
            )
        };
        let header = row![
            presets,
            info,
            self.accessible_control(
                "filter-all-dates".into(),
                "Всё время",
                true,
                Message::AllDates,
                reset
            )
        ]
        .height(32)
        .spacing(8)
        .align_y(iced::Alignment::Center);
        let arrow = |next: bool| {
            let focus = focused(Focus::DateWeek(next));
            let label = if next {
                "Следующая неделя"
            } else {
                "Предыдущая неделя"
            };
            let action = Message::DateWeek(next);
            let enabled = shift_week(days[6], next).is_some();
            self.accessible_control(
                format!("date-week-{next}"),
                label,
                enabled,
                action.clone(),
                crate::ui::tooltip::hint(
                    button(
                        if next { Icon::Next } else { Icon::Earlier }
                            .view()
                            .width(16)
                            .height(16),
                    )
                    .padding([18, 6])
                    .style(move |t, s| style(t, s, false, focus))
                    .on_press_maybe(enabled.then_some(action)),
                    label,
                    iced::widget::tooltip::Position::Bottom,
                ),
            )
        };
        let mut week = row![arrow(false)]
            .spacing(6)
            .align_y(iced::Alignment::Center);
        for (i, d) in days.into_iter().enumerate() {
            let weekday = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"]
                [d.weekday().num_days_from_monday() as usize];
            let active = (filter.from.is_some() || filter.through.is_some())
                && filter.from.is_none_or(|start| d >= start)
                && filter.through.is_none_or(|end| d <= end);
            let focus = focused(Focus::FilterDay(i));
            let endpoint = filter.from == Some(d) || filter.through == Some(d);
            let content = column![
                text(weekday).size(11),
                text(d.format("%d.%m").to_string()).size(13)
            ]
            .spacing(3)
            .align_x(iced::Alignment::Center);
            let action = Message::FilterDay(d);
            week = week.push(
                self.accessible_control(
                    format!("filter-day-{i}"),
                    &d.format("%d.%m.%Y").to_string(),
                    true,
                    action.clone(),
                    button(container(content).center_x(Fill))
                        .width(Fill)
                        .padding([10, 5])
                        .style(move |t, s| {
                            let mut st = style(t, s, active, focus);
                            if endpoint {
                                st.border.color = tokens::highlight(t);
                                st.background = Some(tokens::selected_fill(t, false, 0.21).into());
                            }
                            st
                        })
                        .on_press(action),
                ),
            );
        }
        let field = |end: bool| {
            let value = if end {
                &self.filter_through
            } else {
                &self.filter_from
            };
            let invalid = !self.filter_date_error.is_empty()
                && (self.filter_date_error == labels::NACHALO_DIAPAZONA_POZZHE_KONTSA
                    || (!value.trim().is_empty() && parse_day(value).is_none()));
            let input = text_input("дд.мм.гггг", value)
                .id(if end { "filter-through" } else { "filter-from" })
                .style(tokens::input)
                .size(14)
                .padding(8)
                .on_input(move |s| Message::FilterDate(end, s));
            let focus = focused(Focus::ClearDate(end));
            let clear = Message::FilterDate(end, String::new());
            let enabled = !value.is_empty();
            let x = button(Icon::Close.view().width(14).height(14))
                .padding(8)
                .style(move |t, s| style(t, s, false, focus))
                .on_press_maybe(enabled.then_some(clear.clone()));
            row![
                if end {
                    Icon::CalendarCheck
                } else {
                    Icon::Calendar
                }
                .view()
                .width(16)
                .height(16),
                text(if end { "До" } else { "От" }).size(13),
                motion(MotionFx::Invalid(invalid), input),
                self.accessible_control(
                    format!("clear-date-{end}"),
                    if end {
                        "Очистить конец периода"
                    } else {
                        "Очистить начало периода"
                    },
                    enabled,
                    clear,
                    x
                )
            ]
            .spacing(8)
            .width(Fill)
            .align_y(iced::Alignment::Center)
        };
        column![
            reveal(self.notes_reveal, 0, header),
            reveal(self.notes_reveal, 45, week.push(arrow(true))),
            reveal(
                self.notes_reveal,
                90,
                row![field(false), field(true)].spacing(20)
            )
        ]
        .spacing(10)
        .into()
    }
}
