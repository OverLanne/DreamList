//! Presentation of universe groups. Only mounted rows acquire poster handles.
use super::*;
use iced::widget::{column, svg};

const COVERS: usize = 4;
const CARD_RADIUS: f32 = 16.;
pub(super) const STRIDE: f32 = 166.;

impl SearchScope {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::All => "Все",
            Self::Universes => "Вселенные",
            Self::Titles => "Тайтлы",
        }
    }

    pub(super) fn matches(self, u: &Universe, data: &Cinema, needle: &str) -> bool {
        let contains = |name: &str| name.to_lowercase().contains(needle);
        needle.is_empty()
            || (self != Self::Titles && contains(&u.name))
            || (self == Self::All && u.chapters.iter().any(|ch| contains(&ch.name)))
            || (self != Self::Universes && u.ids.iter().any(|i| contains(&data.titles[i].name)))
    }
}

fn glyph(kind: Icon, color: Color) -> iced::widget::Svg<'static> {
    kind.view()
        .width(16)
        .height(16)
        .style(move |_, _| svg::Style { color: Some(color) })
}

fn round_action(icon: Icon, hint: &'static str, cmd: Command) -> Element<'static, Message> {
    crate::ui::tooltip::hint(
        button(container(icon.view().width(16).height(16)).center(32))
            .on_press(send(cmd))
            .padding(0)
            .style(|t, s| {
                let mut st = tokens::control(t, s, false, false);
                st.border = iced::border::rounded(16.);
                if matches!(s, button::Status::Hovered | button::Status::Pressed) {
                    st.background = Some(tokens::selected_fill(t, true, 0.18).into());
                } else {
                    st.background = None
                }
                st
            }),
        hint,
        tooltip::Position::Bottom,
    )
    .into()
}

pub(super) fn search(shell: &Shell, matches: usize) -> Element<'static, Message> {
    let atlas = &shell.cinema.atlas;
    let query = &atlas.query;
    let muted = tokens::muted(shell.light_theme);
    let label = atlas.scope.label();
    let scope = shell.atlas_menu(Menu::Scope, label, 12.);
    // Reserve the chip's width inside the input so even long queries scroll clear of it.
    let scope_width = font_width(label, 12., crate::ui::fonts::FAMILY).ceil() + 16. + 7. + 16.;
    let mut field = stack![
        text_input("Поиск по названию", query)
            .id("search")
            .on_input(|q| send(Command::Find(q)))
            .width(Fill)
            .size(14)
            .padding(iced::Padding {
                left: 34. + scope_width + 10.,
                right: if query.is_empty() { 12. } else { 90. },
                top: 10.,
                bottom: 10.
            })
            .style(tokens::input),
        pin(glyph(Icon::Search, muted)).x(11.).y(11.),
        pin(scope).x(34.).y(6.)
    ];
    if !query.is_empty() {
        let extra = row![
            text(matches.to_string()).size(12).color(muted),
            round_action(Icon::Close, "Очистить поиск", Command::Find(String::new()))
        ]
        .spacing(5)
        .align_y(Center);
        field = field.push(container(extra).padding([3, 4]).align_right(Fill));
    }
    container(field)
        .width((shell.size.width - 44.) * 0.6)
        .into()
}

fn branches(n: usize) -> String {
    let suffix = match (n % 100, n % 10) {
        (11..=14, _) => "веток",
        (_, 1) => "ветка",
        (_, 2..=4) => "ветки",
        _ => "веток",
    };
    format!("{n} {suffix}")
}
fn card_style(t: &iced::Theme, s: button::Status, tint: Color) -> button::Style {
    let hover = matches!(s, button::Status::Hovered | button::Status::Pressed);
    let bg = if tokens::light(t) {
        Color::WHITE
    } else {
        Color::from_rgb8(17, 20, 28)
    };
    let k = if hover { 0.14 } else { 0.065 };
    let blend = |a: f32, b: f32| a + (b - a) * k;
    let wash = Color::from_rgb(
        blend(bg.r, tint.r),
        blend(bg.g, tint.g),
        blend(bg.b, tint.b),
    );
    let mut border = tokens::panel(t).border.rounded(CARD_RADIUS);
    if hover {
        border.color = tokens::accent(tokens::light(t)).scale_alpha(0.65)
    }
    button::Style {
        background: Some(iced::Background::Gradient(
            iced::gradient::Linear::new(1.96)
                .add_stop(0., wash)
                .add_stop(0.84, bg)
                .into(),
        )),
        text_color: t.palette().text,
        border,
        ..Default::default()
    }
}

pub(super) fn card(shell: &Shell, u: &Universe, width: f32) -> Element<'static, Message> {
    let c = &shell.cinema;
    let light = shell.light_theme;
    let accent = tokens::accent(light);
    let muted = tokens::muted(light);
    let total = u.ids.len();
    let available = u.directory_covers.get_or_init(|| {
        u.ids
            .iter()
            .copied()
            .filter(|i| c.data.titles[i].cover)
            .collect()
    });
    let mut handles: Vec<_> = available
        .iter()
        .take(COVERS)
        .map(|i| shell.poster_handle(&c.data.titles[i]))
        .collect();
    let more = available.len().saturating_sub(COVERS);
    if handles.is_empty() {
        handles.push(shell.poster_handle(&c.data.titles[&u.ids[0]]))
    }
    let fan_width = (width * 0.39).clamp(112., 142.);
    let mut fan = stack![
        container(Element::new(crate::ui::poster::CoverFan(handles)))
            .width(fan_width)
            .height(112)
    ];
    if more > 0 {
        let badge = container(text(format!("+{more}")).size(12))
            .padding([3, 9])
            .style(tokens::panel);
        fan = fan.push(pin(container(badge).center_x(fan_width)).y(90.));
    }
    let title_width = (width - fan_width - 68.).max(64.);
    let font = iced::Font {
        weight: iced::font::Weight::Semibold,
        ..crate::ui::fonts::FAMILY
    };
    let title = {
        let mut cache = u.directory_title.borrow_mut();
        let width = title_width.floor() as u32;
        if cache
            .as_ref()
            .is_some_and(|(previous, _)| *previous != width)
        {
            cache.take();
        }
        cache
            .get_or_insert_with(|| (width, two_lines(&u.name, width as f32, 16., font)))
            .1
            .clone()
    };
    let heading = container(
        text(title)
            .size(16)
            .font(font)
            .wrapping(text::Wrapping::None)
            .line_height(iced::Pixels(20.)),
    )
    .height(40)
    .width(Fill)
    .padding(iced::Padding {
        right: 24.,
        ..Default::default()
    })
    .clip(true);
    let fraction = u.watched as f32 / total as f32;
    let percent = container(
        text(format!("{}%", (fraction * 100.).round() as u32))
            .font(font)
            .size(12)
            .color(accent),
    )
    .padding([4, 7])
    .style(|theme| container::Style {
        background: Some(tokens::selected_fill(theme, false, 0.15).into()),
        border: iced::border::rounded(7.),
        ..Default::default()
    });
    let info = column![
        heading,
        row![
            glyph(Icon::Branch, muted),
            text(branches(u.branches.len())).size(12).color(muted)
        ]
        .spacing(6)
        .align_y(Center),
        Space::new().height(Fill),
        row![percent, text(format!("{} из {total}", u.watched)).size(13)]
            .spacing(6)
            .align_y(Center)
    ]
    .height(112)
    .spacing(6)
    .width(Fill);
    let tint = graph::color(u.branches.first().map_or(1, |b| b.color), light);
    let content = row![fan, info].align_y(Center).spacing(12);
    let card = button(content)
        .width(Fill)
        .padding(iced::Padding {
            left: 11.,
            right: 17.,
            top: 19.,
            bottom: 19.,
        })
        .on_press(send(Command::Enter(u.ids[0])))
        .style(move |t, s| card_style(t, s, tint));
    let settings = round_action(
        Icon::Settings,
        "Ветки и хронологии",
        Command::Configure(u.key),
    );
    stack![
        link_hint(
            motion(MotionFx::BottomEdge(fraction, CARD_RADIUS), card),
            format!("{} · Просмотрено {} из {total}", u.name, u.watched)
        ),
        container(settings).align_right(Fill).padding(5)
    ]
    .width(Fill)
    .into()
}

pub(super) fn two_lines(name: &str, width: f32, size: f32, font: iced::Font) -> String {
    let title = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let fits = |s: &str| font_width(s, size, font) <= width;
    if fits(&title) {
        return title;
    }
    let end = title
        .match_indices(' ')
        .map(|(i, _)| i)
        .take_while(|i| fits(&title[..*i]))
        .last()
        .unwrap_or_else(|| {
            shorten_to_fit(&title, fits).map_or(0, |s| s.trim_end_matches('…').len())
        });
    let second = title[end..].trim_start();
    let rest = shorten_to_fit(second, fits).unwrap_or_else(|| second.to_owned());
    format!("{}\n{rest}", &title[..end])
}
