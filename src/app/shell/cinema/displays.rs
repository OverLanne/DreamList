use super::*;
use iced::widget::column;
use iced::{Alignment, Color, Font, Padding, font::Weight};
use unicode_segmentation::UnicodeSegmentation;

// Only keep a small working set. Resizing replaces each caption's old measurement.
#[derive(Default)]
pub(in crate::app::shell) struct CatalogCaptions {
    entries: HashMap<String, Caption>,
}

struct Caption {
    width: f32,
    size: f32,
    font: Font,
    shortened: Option<String>,
}

impl CatalogCaptions {
    pub(in crate::app::shell) fn clear(&mut self) {
        self.entries.clear();
    }

    fn fit(&mut self, value: &str, width: f32, size: f32, font: Font) -> Option<String> {
        if let Some(saved) = self.entries.get(value)
            && (saved.width, saved.size, saved.font) == (width, size, font)
        {
            return saved.shortened.clone();
        }
        let caption = shorten_to_fit(value, |s| font_width(s, size, font) <= width);
        if self.entries.len() >= 512 {
            self.clear();
        }
        self.entries.insert(
            value.to_owned(),
            Caption {
                width,
                size,
                font,
                shortened: caption.clone(),
            },
        );
        caption
    }
}

impl Shell {
    pub(in crate::app::shell) fn catalog_name(
        &self,
        title: &str,
        width: f32,
        size: f32,
    ) -> Element<'static, Message> {
        self.catalog_label(title, width, size, Weight::Bold, None)
    }
    pub(in crate::app::shell) fn catalog_text(
        &self,
        value: &str,
        width: f32,
        size: f32,
        color: Color,
    ) -> Element<'static, Message> {
        self.catalog_label(value, width, size, Weight::Normal, Some(color))
    }
    fn catalog_label(
        &self,
        value: &str,
        width: f32,
        size: f32,
        weight: Weight,
        color: Option<Color>,
    ) -> Element<'static, Message> {
        let width = width.max(1.);
        let font = Font {
            weight,
            ..crate::ui::fonts::FAMILY
        };
        let line = if value.contains(['\n', '\r']) {
            std::borrow::Cow::Owned(value.split_whitespace().collect::<Vec<_>>().join(" "))
        } else {
            std::borrow::Cow::Borrowed(value)
        };
        let shortened = self
            .catalog_captions
            .borrow_mut()
            .fit(&line, width, size, font);
        let truncated = shortened.is_some();
        let mut label = text(shortened.unwrap_or_else(|| line.into_owned()))
            .font(font)
            .size(size)
            .width(width)
            .wrapping(text::Wrapping::None);
        if let Some(color) = color {
            label = label.color(color);
        }
        if truncated {
            crate::ui::tooltip::hint(label, value, tooltip::Position::Top).into()
        } else {
            label.into()
        }
    }
}

fn tone(status: usize, light: bool) -> Color {
    match (status, light) {
        (PLANNED, true) => Color::from_rgb8(51, 103, 155),
        (PLANNED, false) => Color::from_rgb8(169, 200, 238),
        (WATCHING, _) => tokens::accent(light),
        (3, true) => Color::from_rgb8(151, 85, 0),
        (3, false) => Color::from_rgb8(255, 200, 117),
        (4, true) => Color::from_rgb8(182, 65, 55),
        (4, false) => Color::from_rgb8(255, 147, 138),
        (REWATCHING, true) => Color::from_rgb8(117, 80, 160),
        (REWATCHING, false) => Color::from_rgb8(204, 175, 249),
        (_, true) => tokens::muted(true),
        (_, false) => Color::from_rgb8(160, 160, 174),
    }
}

fn badge(status: usize, color: Color) -> Element<'static, Message> {
    container(
        row![
            status_icon(status, color).width(12).height(12),
            text(STATUSES[status]).size(12).color(color)
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([3, 9])
    .style(move |_| container::Style {
        background: Some(color.scale_alpha(0.12).into()),
        border: iced::border::rounded(20),
        ..Default::default()
    })
    .into()
}

fn rating(score: Option<u16>, light: bool, sorted: bool) -> Element<'static, Message> {
    let gold = tone(3, light);
    let Some(n) = score else {
        return if sorted {
            text("Без оценки")
                .size(14)
                .color(tone(WATCHED, light))
                .into()
        } else {
            Space::new().into()
        };
    };
    let mut label = text(score_label(n)).size(14);
    if sorted {
        label = label.color(gold);
    }
    row![text("★").size(14).color(gold), label]
        .align_y(Alignment::Center)
        .spacing(4)
        .into()
}

// Imported and demo titles can keep an old announcement flag after viewing has started.
fn announcement_only(t: &Title) -> bool {
    t.upcoming && t.seen == 0 && !matches!(t.status, WATCHING | WATCHED | REWATCHING)
}

fn metadata(t: &Title, list: bool, sort: CinemaSort) -> String {
    let kind = match (t.project_style(), t.film) {
        (ProjectStyle::Anime, _) => "Аниме",
        (ProjectStyle::Animation, true) => "Мультфильм",
        (ProjectStyle::Animation, false) => "Мультсериал",
        (_, true) => "Фильм",
        (_, false) => "Сериал",
    };
    if list && announcement_only(t) {
        return format!("{kind} · Анонс");
    }
    if (!list || sort != CinemaSort::Premiere)
        && let Some(day) = t.premiere_date()
    {
        return format!("{kind} · {}", day.year());
    }
    kind.into()
}

pub(in crate::app::shell) fn calendar_day(day: NaiveDate) -> String {
    let month = [
        "янв.",
        "февр.",
        "мар.",
        "апр.",
        "мая",
        "июня",
        "июля",
        "авг.",
        "сент.",
        "окт.",
        "нояб.",
        "дек.",
    ][day.month0() as usize];
    format!("{} {month}", day.day())
}

fn date_key(t: &Title, sort: CinemaSort) -> (String, Option<String>) {
    if sort == CinemaSort::Updated {
        let local = t.updated.with_timezone(&Local);
        return (
            calendar_day(local.date_naive()),
            Some(local.format("%H:%M").to_string()),
        );
    }
    match t.premiere_date() {
        None => ("Нет даты".into(), None),
        Some(day) if t.premiere.len() == 4 => (day.year().to_string(), None),
        Some(day) => (calendar_day(day), Some(day.year().to_string())),
    }
}

fn initial(t: &Title) -> String {
    crate::domain::model::name_key(&t.name)
        .graphemes(true)
        .next()
        .unwrap_or("…")
        .to_uppercase()
}

impl Shell {
    fn timeline_value(&self, t: &Title) -> (Element<'static, Message>, Color) {
        let light = self.light_theme;
        let accent = tokens::accent(light);
        let sort = self.cinema.sort;
        let label: Element<'static, Message> = match sort {
            CinemaSort::Title => text(initial(t)).size(20).color(accent).into(),
            CinemaSort::Rating => rating(t.score(), light, true),
            CinemaSort::Priority => {
                let (label, color) = match self.cinema.data.priority(t.id) {
                    Some(Priority::High) => ("Высокий", tone(4, light)),
                    Some(Priority::Medium) => ("Средний", tone(3, light)),
                    Some(Priority::Low) => ("Низкий", tone(PLANNED, light)),
                    None => ("Без метки", tone(WATCHED, light)),
                };
                return (text(label).size(13).color(color).into(), color);
            }
            CinemaSort::Updated | CinemaSort::Premiere => {
                let (main, sub) = date_key(t, sort);
                let mut key = column![text(main).size(15)]
                    .spacing(3)
                    .align_x(Alignment::End);
                if let Some(sub) = sub {
                    key = key.push(text(sub).size(12).color(tone(WATCHED, light)));
                }
                if sort == CinemaSort::Updated {
                    crate::ui::tooltip::hint(
                        key,
                        format!(
                            "{sort} · {}",
                            t.updated.with_timezone(&Local).format("%d.%m.%Y %H:%M")
                        ),
                        tooltip::Position::Top,
                    )
                    .into()
                } else {
                    key.into()
                }
            }
        };
        (label, accent)
    }

    fn catalog_progress(&self, t: &Title, width: f32, list: bool) -> Element<'static, Message> {
        let (seen, total) = self.cinema.viewing_counts(t);
        let count = format_progress(seen, total);
        let size = if list { 13. } else { 12. };
        let mut stat = row![].spacing(7).align_y(Alignment::Center);
        let available = width - count.len() as f32 * size * 0.6 - 7.;
        if let Some(n) = total
            && seen > 0
            && seen < n
            && available >= 20.
        {
            let w = available.min(54.);
            let color = tone(t.status, self.light_theme);
            let bar = container(Space::new())
                .width(w * seen as f32 / n as f32)
                .height(3)
                .style(move |_| container::Style {
                    background: Some(color.into()),
                    border: iced::border::rounded(2),
                    ..Default::default()
                });
            stat = stat.push(
                container(bar)
                    .width(w)
                    .height(3)
                    .style(|theme| container::Style {
                        background: Some(tokens::panel(theme).border.color.into()),
                        border: iced::border::rounded(2),
                        ..Default::default()
                    }),
            );
        }
        stat.push(
            text(count)
                .size(size)
                .color(tone(WATCHED, self.light_theme))
                .wrapping(text::Wrapping::None),
        )
        .into()
    }
}

impl Shell {
    fn catalog_button(
        &self,
        t: &Title,
        content: Element<'static, Message>,
        width: f32,
        list: bool,
    ) -> Element<'static, Message> {
        let hover = self
            .cinema
            .tile_motion
            .get(&t.id)
            .map_or(0., Transition::value);
        let tile = button(content)
            .width(width)
            .height(if list { 76. } else { 118. })
            .padding(0)
            .clip(true)
            .on_press(msg(Action::Open(t.id)))
            .style(move |theme, _| {
                let accent = tokens::highlight(theme);
                let mut style = button::Style {
                    text_color: theme.palette().text,
                    ..Default::default()
                };
                if list {
                    style.background = Some(accent.scale_alpha(0.07 * hover).into());
                    style.border = iced::border::rounded(10);
                } else {
                    let panel = tokens::panel(theme);
                    style.background = panel.background;
                    style.border = panel.border;
                    if hover > 0. {
                        let base = style.border.color;
                        let blend = |a: f32, b: f32| a + (b - a) * hover * 0.75;
                        style.border.color = Color::from_rgb(
                            blend(base.r, accent.r),
                            blend(base.g, accent.g),
                            blend(base.b, accent.b),
                        );
                    }
                }
                style
            });
        if self.cinema_present() || self.nav.overlay.is_some() || self.nav.dialog.is_some() {
            return tile.into();
        }
        mouse_area(tile)
            .on_enter(msg(Action::Hover(t.id, true)))
            .on_exit(msg(Action::Hover(t.id, false)))
            .into()
    }

    pub(super) fn cinema_block(&self, t: &Title, width: f32) -> Element<'static, Message> {
        let light = self.light_theme;
        let cover = width * 0.31;
        let w = width - cover - 36.;
        let kind = metadata(t, false, self.cinema.sort);
        let meta_width = if kind.starts_with("Мульт") {
            113.
        } else {
            86.
        };
        let info = column![
            row![
                badge(t.status, tone(t.status, light)),
                Space::new().width(Fill),
                rating(t.score(), light, false)
            ]
            .align_y(Alignment::Center),
            self.catalog_name(&t.name, w, 16.),
            row![
                text(kind).size(12).color(tone(WATCHED, light)),
                Space::new().width(Fill),
                self.catalog_progress(t, w - meta_width, false)
            ]
            .align_y(Alignment::Center)
        ]
        .width(w)
        .spacing(9);
        let body = row![
            Self::catalog_picture(Some(&self.poster_handle(t)), cover, 116., true),
            info
        ]
        .spacing(18)
        .align_y(Alignment::Center);
        self.catalog_button(t, container(body).padding(1).into(), width, false)
    }

    pub(super) fn cinema_entry(
        &self,
        t: &Title,
        width: f32,
        first: bool,
        last: bool,
    ) -> Element<'static, Message> {
        let light = self.light_theme;
        let sort = self.cinema.sort;
        let narrow = self.size.width < 1120.;
        let (datum, gap, cover, spacing, stats, rate) = if narrow {
            (100., 12., 65., 13., 94., 45.)
        } else {
            (118., 16., 76., 18., 123., 55.)
        };
        let (value, color) = self.timeline_value(t);
        let content_width = width - datum - 12. - 2. * gap;
        let show_progress = !announcement_only(t);
        let reserve_progress = show_progress || self.cinema.filter.announcements[0] != Some(true);
        let show_rating = sort != CinemaSort::Rating;
        let badge_width = 145.;
        let title_width = content_width
            - 14.
            - cover
            - badge_width
            - 2. * spacing
            - if reserve_progress {
                stats + spacing
            } else {
                0.
            }
            - if show_rating { rate + spacing } else { 0. };
        let info = column![
            self.catalog_name(&t.name, title_width, 15.),
            text(metadata(t, true, sort))
                .size(12)
                .color(tone(WATCHED, light))
        ]
        .width(title_width)
        .spacing(5);
        let mut content = row![
            Self::catalog_picture(Some(&self.poster_handle(t)), cover, 54., false),
            info,
            container(badge(t.status, tone(t.status, light))).align_right(badge_width)
        ]
        .align_y(Alignment::Center)
        .spacing(spacing)
        .height(75)
        .padding(Padding::ZERO.left(2).right(12));
        if show_progress {
            content =
                content.push(container(self.catalog_progress(t, stats, true)).align_right(stats));
        } else if reserve_progress {
            content = content.push(Space::new().width(stats));
        }
        if show_rating {
            content = content.push(container(rating(t.score(), light, false)).align_right(rate));
        }
        let mut body = column![content].width(content_width).height(76);
        if !last {
            body = body.push(
                container(Space::new())
                    .height(1)
                    .width(Fill)
                    .style(|theme| container::Style {
                        background: Some(tokens::panel(theme).border.color.into()),
                        ..Default::default()
                    }),
            );
        }
        let entry = row![
            container(value).align_right(datum),
            Self::timeline_rail(first, last, color),
            body
        ]
        .spacing(gap)
        .align_y(Alignment::Center);
        self.catalog_button(t, entry.into(), width, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn announcement_flag_does_not_hide_active_progress() {
        let state = State::demo();
        let title = &state.data.titles[&Uuid::from_u128(100)];
        assert!(!announcement_only(title));
        assert_eq!(state.viewing_progress(title), "7 / 12");
        assert_eq!(metadata(title, true, CinemaSort::Updated), "Аниме · 2024");
    }

    #[test]
    fn cinema_rail_maps_premiere_precision_initial_and_rating() {
        let mut title = Title::new("Аниме".into());
        title.premiere.clear();
        assert_eq!(
            date_key(&title, CinemaSort::Premiere),
            ("Нет даты".into(), None)
        );
        title.premiere = "2027".into();
        assert_eq!(
            date_key(&title, CinemaSort::Premiere),
            ("2027".into(), None)
        );
        title.premiere = "2027-07-18".into();
        assert_eq!(
            date_key(&title, CinemaSort::Premiere),
            ("18 июля".into(), Some("2027".into()))
        );
        title.name = "  ёжик".into();
        assert_eq!(initial(&title), "Ё");
        assert_eq!(score_label(92), "9,2");
        assert_eq!(score_label(100), "10");
        title.upcoming = true;
        assert_eq!(
            metadata(&title, true, CinemaSort::Premiere),
            "Аниме · Анонс"
        );
        assert_eq!(
            metadata(&title, false, CinemaSort::Premiere),
            "Аниме · 2027"
        );
    }
}
