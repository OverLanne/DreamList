use super::*;
use iced::advanced::{Layout, Renderer as _, Widget, layout, mouse, renderer, widget::Tree};
use iced::widget::{column, svg};
use iced::{Alignment, Color, Font, Padding, font::Weight};
use iced::{Length, Rectangle};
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

fn priority_label(level: Priority, light: bool) -> (&'static str, Color) {
    match level {
        Priority::High => ("Высокий", tone(4, light)),
        Priority::Medium => ("Средний", tone(3, light)),
        Priority::Low => ("Низкий", tone(PLANNED, light)),
    }
}

fn compact_tickets(
    favorite: bool,
    priority: Option<Priority>,
) -> Option<Element<'static, Message>> {
    if !favorite && priority.is_none() {
        return None;
    }
    // Keep both tickets folded so they never cover the title in a narrow column.
    let folded = std::cell::OnceCell::new();
    let mut marks = column![].spacing(6);
    if favorite {
        let star = tile_ticket(
            "Избранное",
            Icon::Star,
            Color::from_rgb8(167, 224, 201),
            Color::from_rgb8(27, 73, 55),
            0.,
            &folded,
        );
        marks = marks.push(crate::ui::tooltip::hint(
            star,
            "Избранное",
            tooltip::Position::Right,
        ));
    }
    if let Some(level) = priority {
        let ticket = priorities::ticket(level, 0., &folded);
        marks = marks.push(crate::ui::tooltip::hint(
            ticket,
            format!("Приоритет · {}", priority_label(level, false).0),
            tooltip::Position::Right,
        ));
    }
    Some(container(marks).center_y(116).into())
}

fn catalog_marks(
    favorite: bool,
    priority: Option<Priority>,
    light: bool,
) -> Option<Element<'static, Message>> {
    use std::sync::LazyLock;
    fn filled(path: &str) -> svg::Handle {
        svg::Handle::from_memory(format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="{path}"/></svg>"#
        ).into_bytes())
    }
    static HEART: LazyLock<svg::Handle> = LazyLock::new(|| {
        filled("M10 18 2.6 10.6C-2.2 5.8 4.6-1.8 10 4.1 15.4-1.8 22.2 5.8 17.4 10.6Z")
    });
    static BOOKMARK: LazyLock<svg::Handle> =
        LazyLock::new(|| filled("M3.5 19V3Q3.5 1 5.5 1H14.5Q16.5 1 16.5 3V19L10 15Z"));
    if !favorite && priority.is_none() {
        return None;
    }
    let icon = |handle: &svg::Handle, color, label| {
        let size = 18.;
        let glyph = svg(handle.clone())
            .width(size)
            .height(size)
            .style(move |_, _| svg::Style { color: Some(color) });
        crate::ui::tooltip::hint(glyph, label, tooltip::Position::Top)
    };
    let mut marks = column![].spacing(2).align_x(Alignment::Center);
    if favorite {
        marks = marks.push(icon(
            &HEART,
            tokens::accent(light),
            String::from("Избранное"),
        ));
    }
    if let Some(priority) = priority {
        let (label, color) = priority_label(priority, light);
        marks = marks.push(icon(&BOOKMARK, color, format!("Приоритет · {label}")));
    }
    Some(marks.into())
}

// One widget per title. Long series use a proportional fill instead
// of building a widget for each episode or shrinking ticks below a pixel.
struct EpisodeMeter {
    seen: u32,
    total: u32,
    color: Color,
}

impl Widget<Message, iced::Theme, iced::Renderer> for EpisodeMeter {
    fn size(&self) -> Size<Length> {
        Size::new(Fill, 8.into())
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Fill, 8)
    }
    fn draw(
        &self,
        _: &Tree,
        r: &mut iced::Renderer,
        theme: &iced::Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        if self.total == 0 || !b.intersects(viewport) || b.width <= 0. {
            return;
        }
        let track = tokens::panel(theme).border.color;
        let mut bar = |x, width, color: Color| {
            r.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x, width, ..b },
                    border: iced::border::rounded(2.),
                    ..Default::default()
                },
                color,
            );
        };
        let step = (b.width + 2.) / self.total as f32;
        if step >= 4. {
            for i in 0..self.total {
                bar(
                    b.x + i as f32 * step,
                    step - 2.,
                    if i < self.seen { self.color } else { track },
                );
            }
        } else {
            bar(b.x, b.width, track);
            if self.seen > 0 {
                let ratio = self.seen.min(self.total) as f32 / self.total as f32;
                bar(b.x, (b.width * ratio).max(1.).min(b.width), self.color);
            }
        }
    }
}

fn metadata(t: &Title, list: bool, sort: CinemaSort) -> String {
    let kind = match (t.project_style(), t.film) {
        (ProjectStyle::Anime, _) => "Аниме",
        (ProjectStyle::Animation, true) => "Мультфильм",
        (ProjectStyle::Animation, false) => "Мультсериал",
        (_, true) => "Фильм",
        (_, false) => "Сериал",
    };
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
                    Some(level) => priority_label(level, light),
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

    fn catalog_notice(&self, t: &Title, width: Option<f32>) -> Option<Element<'static, Message>> {
        // A related announcement must never displace an actual episode count.
        let own = if announcement_only(t) {
            true
        } else if !t.upcoming
            && t.status == PLANNED
            && !t.film
            && t.seen == 0
            && t.episodes.is_none()
            && self.cinema.announced_projects().contains(&t.id)
        {
            false
        } else {
            return None;
        };
        let color = tone(if own { REWATCHING } else { PLANNED }, self.light_theme);
        static HORN: std::sync::LazyLock<svg::Handle> = std::sync::LazyLock::new(|| {
            svg::Handle::from_memory(
            br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linejoin="round"><path d="M3 9h4l14-6v16L7 15H3zM7 9v6m-2 0 2 6h4l-2-5"/></svg>"#.as_slice())
        });
        let icon = if own {
            svg(HORN.clone())
        } else {
            Icon::Links.view()
        };
        let label = row![
            icon.width(14)
                .height(14)
                .style(move |_, _| svg::Style { color: Some(color) }),
            text("Анонс").size(12).color(color)
        ]
        .align_y(Alignment::Center)
        .spacing(5);
        let content: Element<'static, Message> = if let Some(width) = width {
            let side = || {
                let mut segments = row![].spacing(2).width(Fill);
                for _ in 0..if width >= 130. { 4 } else { 3 } {
                    segments = segments.push(container(Space::new()).width(Fill).height(8).style(
                        move |_| container::Style {
                            background: Some(color.scale_alpha(0.18).into()),
                            border: iced::border::rounded(2),
                            ..Default::default()
                        },
                    ));
                }
                segments
            };
            row![side(), label, side()]
                .spacing(6)
                .align_y(Alignment::Center)
                .width(width)
                .into()
        } else {
            label.into()
        };
        Some(
            crate::ui::tooltip::hint(
                content,
                if own {
                    "Анонс тайтла"
                } else {
                    "Анонс в проекте"
                },
                tooltip::Position::Top,
            )
            .into(),
        )
    }

    fn list_progress(&self, t: &Title, width: f32) -> Element<'static, Message> {
        if let Some(notice) = self.catalog_notice(t, Some(width)) {
            return notice;
        }
        let (seen, total) = self.cinema.viewing_counts(t);
        let numerator = seen.to_string();
        let denominator = total.map_or_else(|| "/ ?".to_owned(), |n| format!("/ {n}"));
        let color = if t.status == WATCHED {
            if self.light_theme {
                Color::from_rgb8(38, 135, 110)
            } else {
                Color::from_rgb8(114, 197, 174)
            }
        } else {
            tone(t.status, self.light_theme)
        };
        let muted = tone(WATCHED, self.light_theme);
        let size = ((width - 4.) / ((numerator.len() + denominator.len()) as f32 * 0.65)).min(13.);
        let label: Element<'static, Message> = if size < 11. {
            self.catalog_text(&format_progress(seen, total), width, 11., muted)
        } else {
            row![
                text(numerator).size(size).font(Font {
                    weight: Weight::Bold,
                    ..crate::ui::fonts::FAMILY
                }),
                text(denominator).size(size).color(muted)
            ]
            .spacing(4)
            .into()
        };
        let mut meter = column![label].width(width).spacing(5);
        if let Some(total) = total {
            meter = meter.push(Element::new(EpisodeMeter { seen, total, color }));
        }
        meter.into()
    }

    fn compact_progress(&self, t: &Title, width: f32) -> Element<'static, Message> {
        let (seen, total) = self.cinema.viewing_counts(t);
        let count = format_progress(seen, total);
        let size = 12.;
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
                self.catalog_notice(t, None)
                    .unwrap_or_else(|| self.compact_progress(t, w - meta_width))
            ]
            .align_y(Alignment::Center)
        ]
        .width(w)
        .spacing(9);
        let mut picture = stack![Self::catalog_picture(
            Some(&self.poster_handle(t)),
            cover,
            116.,
            true
        )];
        if let Some(marks) = compact_tickets(t.favorite, self.cinema.data.priority(t.id)) {
            picture = picture.push(marks);
        }
        let body = row![picture, info].spacing(18).align_y(Alignment::Center);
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
            (100., 12., 65., 13., 114., 45.)
        } else {
            (118., 16., 76., 18., 142., 55.)
        };
        let (value, color) = self.timeline_value(t);
        let content_width = width - datum - Self::RAIL_WIDTH - 2. * gap;
        let marker = catalog_marks(t.favorite, self.cinema.data.priority(t.id), light);
        let show_rating = sort != CinemaSort::Rating;
        let badge_width = 145.;
        let title_width = content_width
            - 14.
            - cover
            - badge_width
            - 3. * spacing
            - stats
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
            container(badge(t.status, tone(t.status, light))).align_right(badge_width),
            self.list_progress(t, stats)
        ]
        .align_y(Alignment::Center)
        .spacing(spacing)
        .height(75)
        .padding(Padding::ZERO.left(2).right(12));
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
            Self::timeline_rail(first, last, color, marker),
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

    fn measure(mut element: Element<'static, Message>) -> layout::Node {
        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let mut tree = Tree::new(element.as_widget());
        element.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(300., 300.)),
        )
    }

    #[test]
    fn compact_tickets_center_the_group_at_the_left_edge() {
        for (favorite, priority, height) in [
            (true, None, 26.),
            (false, Some(Priority::Low), 26.),
            (true, Some(Priority::High), 58.),
        ] {
            let node = measure(compact_tickets(favorite, priority).unwrap());
            let group = Layout::new(&node).children().next().unwrap();
            assert_eq!(group.bounds().size(), Size::new(43., height));
            assert_eq!(group.bounds().center_y(), 58.);
            for mark in group.children() {
                assert_eq!(mark.bounds().x, 0.);
            }
        }
        assert!(compact_tickets(false, None).is_none());
    }

    #[test]
    fn linked_notice_preserves_available_progress() {
        let mut shell = Shell::with_demo(true);
        let id = Uuid::from_u128(106);
        let mut title = shell.cinema.data.titles[&id].clone();
        assert!(shell.catalog_notice(&title, Some(142.)).is_none());
        title.episodes = None;
        assert!(shell.catalog_notice(&title, Some(142.)).is_some());
        title.seen = 4;
        assert!(shell.catalog_notice(&title, None).is_none());
        let mut next = shell.cinema.data.clone();
        next.catalog.trash.push(Uuid::from_u128(100));
        shell.cinema.replace_data(next);
        title.seen = 0;
        assert!(shell.catalog_notice(&title, None).is_none());
    }

    #[test]
    #[ignore = "offscreen catalog marks and announcements"]
    fn render_catalog_badges() {
        let mut shell = Shell::with_demo(true);
        shell.reduce = true;
        let _ = shell.update(Message::Navigate(Intent::Page(Page::Cinema)));
        let data = &mut shell.cinema.data;
        for (i, level) in [(103, Priority::High), (106, Priority::Medium)] {
            let id = Uuid::from_u128(i);
            let title = data.titles.get_mut(&id).unwrap();
            title.upcoming = i == 103;
            title.episodes = None;
            title.favorite = i == 103;
            data.plans.insert(
                id,
                PlanEntry {
                    priority: Some(level),
                    added: chrono::Utc::now(),
                },
            );
        }
        let active = data.titles.get_mut(&Uuid::from_u128(100)).unwrap();
        active.favorite = true;
        active.seen = 4;
        active.episodes = None;
        for (width, light) in [(900., true), (1120., false)] {
            shell.light_theme = light;
            shell.size = Size::new(width, 850.);
            for mode in [ViewMode::Compact, ViewMode::List] {
                let _ = shell.update(Message::ChangeView(Page::Cinema, mode));
                crate::app::shell::visual_tests::render(&shell, &format!("badges-{mode:?}"));
            }
        }
    }

    #[test]
    fn timeline_marks_share_the_center_of_both_segments() {
        for favorite in [false, true] {
            for level in [None, Some(Priority::High)] {
                let marker = catalog_marks(favorite, level, false);
                let rail = measure(Shell::timeline_rail(false, false, Color::BLACK, marker));
                let axis = Layout::new(&rail);
                let mut children = axis.children();
                let top = children.next().unwrap().bounds();
                let marks = children.next().unwrap().children().next().unwrap();
                let bottom = children.next().unwrap().bounds();
                assert_eq!(axis.bounds().size(), Size::new(Shell::RAIL_WIDTH, 76.));
                assert_eq!(top.height, bottom.height);
                assert_eq!(marks.bounds().center(), axis.bounds().center());
                assert_eq!(top.center_x(), axis.bounds().center_x());
                assert_eq!(bottom.center_x(), axis.bounds().center_x());
                if favorite || level.is_some() {
                    assert_eq!(
                        marks.children().count(),
                        favorite as usize + level.is_some() as usize
                    );
                    for icon in marks.children() {
                        assert_eq!(icon.bounds().center_x(), axis.bounds().center_x());
                    }
                }
            }
        }
    }

    #[test]
    fn timeline_announcements_replace_only_unstarted_progress() {
        let shell = Shell::with_demo(true);
        let mut title = Title::new("Сериал".into());
        title.film = false;
        title.upcoming = true;
        title.episodes = None;
        for episodes in [None, Some(12)] {
            title.episodes = episodes;
            assert!(shell.catalog_notice(&title, None).is_some());
            let notice = measure(shell.list_progress(&title, 114.));
            assert_eq!(notice.size().width, 114.);
            assert!(notice.size().height > 0.);
        }
        title.upcoming = false;
        title.episodes = Some(12);
        for (status, seen) in [(PLANNED, 0), (WATCHING, 7), (WATCHED, 12)] {
            title.status = status;
            title.seen = seen;
            let progress = measure(shell.list_progress(&title, 114.));
            assert_eq!(progress.children()[1].size(), Size::new(114., 8.));
        }
    }

    #[test]
    fn unknown_series_progress_shows_the_next_episode_without_changing_the_title() {
        let shell = Shell::with_demo(true);
        let mut t = Title::new("Сериал".into());
        t.film = false;
        t.status = WATCHING;
        t.episodes = None;
        t.seen = 4;
        assert_eq!(shell.cinema.viewing_progress(&t), "4 / 5");
        assert_eq!(
            measure(shell.list_progress(&t, 114.)).children()[1].size(),
            Size::new(114., 8.)
        );
        assert_eq!(t.episodes, None);
        t.episodes = Some(12);
        assert_eq!(shell.cinema.viewing_progress(&t), "4 / 12");
    }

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
        assert_eq!(metadata(&title, true, CinemaSort::Premiere), "Аниме");
        assert_eq!(
            metadata(&title, false, CinemaSort::Premiere),
            "Аниме · 2027"
        );
    }
}
