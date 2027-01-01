//! Branch editor preview. Each season is a separate target here, even when the
//! main map folds its series into one planet. Only mount the visible covers.
use super::*;
use iced::widget::{column, svg};
use std::fmt::Write;

const GUTTER: f32 = 32.;
const LABEL: f32 = 18.;

struct Page {
    index: usize,
    count: usize,
    diameter: f32,
    label_width: f32,
    nodes: Vec<(Uuid, iced::Point)>,
}

impl Page {
    fn new(
        u: &Universe,
        members: &HashSet<Uuid>,
        width: f32,
        height: f32,
        current: Option<usize>,
    ) -> Self {
        // Keep a chapter together. Shared appearances still point at the same
        // planet, and toggling a planet must never reorder the draft.
        let mut seen = HashSet::new();
        let ids: Vec<_> = u
            .chapters
            .iter()
            .flat_map(|c| &c.ids)
            .copied()
            .filter(|id| seen.insert(*id))
            .collect();
        let gutter = if ids.len() > 2 * ((width / 100.) as usize).clamp(1, 6) {
            GUTTER
        } else {
            0.
        };
        let usable = width - 2. * gutter;
        let columns = ((usable / 100.) as usize).clamp(1, 6);
        let capacity = columns * 2;
        let count = ids.len().div_ceil(capacity).max(1);
        let index = current
            .unwrap_or_else(|| ids.iter().position(|i| members.contains(i)).unwrap_or(0) / capacity)
            .min(count - 1);
        let ids = &ids[index * capacity..ids.len().min((index + 1) * capacity)];
        let cols = if ids.len() <= columns.min(3) {
            ids.len()
        } else {
            ids.len().div_ceil(2)
        }
        .max(1);
        let rows = ids.len().div_ceil(cols).max(1);
        // Turn a continuous chronology at the right edge instead of drawing
        // a long diagonal through all the captions on the first row.
        let turn = rows == 2
            && u.chapters
                .iter()
                .any(|c| c.ids.windows(2).any(|pair| pair == &ids[cols - 1..=cols]));
        let step = usable / cols as f32;
        let lane = height / rows as f32;
        let diameter = (lane - LABEL - 14.).clamp(30., 44.);
        let amplitude = ((lane - diameter - LABEL) * 0.5 - 3.).clamp(0., 15.);
        let nodes = ids
            .iter()
            .enumerate()
            .map(|(i, &id)| {
                let row = i / cols;
                let n = cols.min(ids.len() - row * cols);
                let x = gutter + (i % cols) as f32 * step + (usable - (n - 1) as f32 * step) * 0.5;
                let x = if turn && row == 1 { width - x } else { x };
                let y = (row as f32 + 0.5) * lane - LABEL * 0.5
                    + amplitude * (i as f32 * 2.7 + 1.7).sin();
                (id, iced::Point::new(x, y))
            })
            .collect();
        Self {
            index,
            count,
            diameter,
            label_width: (step - 6.).min(154.),
            nodes,
        }
    }

    // Never join just because two titles happen to share a branch. In
    // particular, skipping a hidden page must not create a fake link.
    fn edges(&self, u: &Universe) -> BTreeMap<(usize, usize), bool> {
        let visible: HashMap<_, _> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.0, i))
            .collect();
        let mut edges = BTreeMap::new();
        let mut join = |a, b, primary| {
            if let (Some(&i), Some(&j)) = (visible.get(a), visible.get(b))
                && i != j
            {
                *edges.entry((i.min(j), i.max(j))).or_insert(false) |= primary;
            }
        };
        let mut roots = HashMap::new();
        for ch in &u.chapters {
            if let Some(id) = ch.ids.first() {
                roots.insert(ch.id, id);
            }
            for pair in ch.ids.windows(2) {
                join(&pair[0], &pair[1], true)
            }
            for (_, _, parts) in &ch.works {
                for pair in parts.windows(2) {
                    join(&pair[0], &pair[1], false)
                }
            }
        }
        for [a, b] in &u.crossings {
            if let (Some(x), Some(y)) = (roots.get(a), roots.get(b)) {
                join(x, y, false);
            }
        }
        edges
    }
}

fn sky(
    page: &Page,
    u: &Universe,
    members: &HashSet<Uuid>,
    tint: Color,
    light: bool,
    size: Size,
) -> Element<'static, Message> {
    let Size {
        width: w,
        height: h,
    } = size;
    let (base, violet, ocean, star) = if light {
        ("#eef3fc", "#cfc9f4", "#bce6ee", "#536084")
    } else {
        ("#101321", "#342e60", "#17394c", "#bec9ec")
    };
    let [r, g, b, _] = tint.into_rgba8();
    let mut data = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">
        <defs>
        <linearGradient id="sky" x2="1" y2=".35"><stop stop-color="{base}"/><stop offset="1" stop-color="{ocean}"/></linearGradient>
        <radialGradient id="haze" cx=".3" cy=".95" r=".7"><stop stop-color="{violet}"/><stop offset="1" stop-color="{violet}" stop-opacity="0"/></radialGradient>
        <pattern id="dust" width="113" height="67" patternUnits="userSpaceOnUse">
        <path fill="{star}" opacity=".55" d="M7 13h1v1H7zM45 40h1.4v1.4H45zM93 9h1.7v1.7H93zM62 19h1v1H62zM85 58h1v1H85zM24 57h1.2v1.2H24z"/></pattern>
        </defs>
        <rect width="100%" height="100%" fill="url(#sky)"/><rect width="100%" height="100%" fill="url(#haze)"/>
        <rect width="100%" height="100%" fill="url(#dust)"/>
        <g transform="translate({} {})" fill="none" stroke="{star}" opacity=".18">
        <ellipse rx="43%" ry="44%" transform="rotate(-16)"/><ellipse rx="39%" ry="45%" transform="rotate(14)"/></g>
        <g fill="none" stroke="rgb({r},{g},{b})">"##,
        w * 0.5,
        h * 0.5
    );
    for ((i, j), primary) in page.edges(u) {
        let (a, p) = page.nodes[i];
        let (b, q) = page.nodes[j];
        let active = members.contains(&a) && members.contains(&b);
        let side = (q.y - p.y).abs() > h * 0.3 && (q.x - p.x).abs() < w * 0.15;
        let bend = if side { (w - p.x - 4.).min(50.) } else { 0. };
        let d = format!(
            "M{} {} C{} {} {} {} {} {}",
            p.x,
            p.y,
            p.x + (q.x - p.x) * 0.45 + bend,
            p.y - 10.,
            q.x - (q.x - p.x) * 0.4 + bend,
            q.y - 10.,
            q.x,
            q.y
        );
        if active && primary {
            let _ = write!(
                data,
                r#"<path d="{d}" stroke-width="7" opacity=".16"/><path d="{d}" stroke-width="2"/>"#
            );
        } else {
            let stroke = if active {
                String::new()
            } else {
                format!(r#"stroke="{star}" opacity=".5""#)
            };
            let _ = write!(
                data,
                r#"<path d="{d}" {stroke} stroke-width="1.5" stroke-dasharray="4 5"/>"#
            );
        }
    }
    data.push_str("</g></svg>");
    svg(svg::Handle::from_memory(data.into_bytes()))
        .width(w)
        .height(h)
        .into()
}

// Shaping a label may take several passes. Do not repeat those passes on
// every keystroke in the search field or the branch editor.
fn caption(name: &str, suffix: &str, width: f32) -> String {
    thread_local! {
        static LABELS: RefCell<HashMap<(String, String, u32), String>> = RefCell::default();
    }
    LABELS.with(|labels| {
        let mut labels = labels.borrow_mut();
        let key = (name.to_owned(), suffix.to_owned(), width as u32);
        if let Some(label) = labels.get(&key) {
            return label.clone();
        }
        let clean = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let limit = width.floor() - 10. - measured_width(suffix, 11.);
        let mut label =
            shorten_to_fit(&clean, |s| measured_width(s, 11.) <= limit).unwrap_or(clean);
        label.push_str(suffix);
        if labels.len() >= 128 {
            labels.clear();
        }
        labels.insert(key, label.clone());
        label
    })
}

fn node(
    shell: &Shell,
    title: &Title,
    page: &Page,
    selected: bool,
    tint: Color,
) -> Element<'static, Message> {
    let id = title.id;
    let size = page.diameter;
    let ink = if selected {
        tint
    } else {
        tokens::muted(shell.light_theme)
    };
    let art: Element<'static, Message> = if title.cover && !shell.cinema.atlas.hide_covers {
        shell.poster(title, size - 6., size - 6., size / 2.)
    } else {
        planets::world((id.as_u128() % 6) as usize, id, size - 6.).into()
    };
    let ring = container(art)
        .center(size)
        .style(move |t| container::Style {
            background: Some(tokens::surface(t).into()),
            border: iced::border::rounded(size / 2.)
                .width(if selected { 1.6 } else { 1. })
                .color(ink),
            shadow: iced::Shadow {
                color: ink.scale_alpha(if selected { 0.35 } else { 0.1 }),
                blur_radius: 10.,
                ..Default::default()
            },
            ..Default::default()
        });
    let mut sphere = stack![ring];
    if selected {
        let badge = container(Space::new())
            .center(9)
            .style(move |t| container::Style {
                background: Some(ink.into()),
                border: iced::border::rounded(5).width(1.).color(tokens::surface(t)),
                ..Default::default()
            });
        sphere = sphere.push(pin(badge).x(size - 10.).y(size - 10.));
    }
    let season = if title.film {
        None
    } else {
        shell.cinema.atlas_season(id)
    };
    let suffix = season
        .map(|s| format!(" · {}", s.chip()))
        .unwrap_or_default();
    let caption = container(
        text(caption(title.name_in_links(), &suffix, page.label_width))
            .size(11)
            .line_height(iced::Pixels(14.))
            .wrapping(text::Wrapping::None),
    )
    .max_width(page.label_width)
    .clip(true)
    .padding([1, 4])
    .style(move |t: &iced::Theme| container::Style {
        background: Some(tokens::surface(t).scale_alpha(0.9).into()),
        border: iced::border::rounded(4),
        ..Default::default()
    });
    let button = button(column![sphere, caption].align_x(Center).spacing(2))
        .padding(0)
        .on_press(send(Command::Title(id)))
        .style(move |t, s| {
            let mut style = button::text(t, s);
            style.background = None;
            style.text_color = if s == button::Status::Hovered {
                tokens::accent(tokens::light(t))
            } else if selected {
                tint
            } else {
                t.palette().text
            };
            style
        });
    let season = season
        .map(|s| format!(" · {}", s.long()))
        .unwrap_or_default();
    let action = if selected {
        "Убрать из ветки"
    } else {
        "Добавить в ветку"
    };
    link_hint(button, format!("{}{season} · {action}", title.name))
}

pub(super) fn map(
    shell: &Shell,
    u: &Universe,
    b: &Branch,
    width: f32,
    height: f32,
) -> Element<'static, Message> {
    let members = u.members(b);
    let current = &shell.cinema.atlas.preview_page;
    let page = Page::new(u, &members, width, height, current.get());
    if current.get() != Some(page.index) {
        current.set(Some(page.index));
    }
    let tint = graph::color(b.color, shell.light_theme);
    let mut contents = stack![sky(
        &page,
        u,
        &members,
        tint,
        shell.light_theme,
        Size::new(width, height)
    )];
    for &(id, pos) in &page.nodes {
        let dot = node(
            shell,
            &shell.cinema.data.titles[&id],
            &page,
            members.contains(&id),
            tint,
        );
        contents = contents.push(
            pin(container(dot).center_x(page.label_width))
                .x(pos.x - page.label_width / 2.)
                .y(pos.y - page.diameter / 2.),
        );
    }
    if page.count > 1 {
        for (next, icon, x) in [
            (page.index.checked_sub(1), Icon::ChevronLeft, 0.),
            (
                (page.index + 1 < page.count).then_some(page.index + 1),
                Icon::ChevronRight,
                width - GUTTER,
            ),
        ] {
            if let Some(n) = next {
                let hint = format!("Страница {} из {}", n + 1, page.count);
                contents = contents.push(
                    pin(view::tool(icon, &hint, Command::PreviewPage(n)))
                        .x(x)
                        .y((height - GUTTER) / 2.),
                );
            }
        }
    }
    contents.width(width).height(height).clip(true).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_preserves_page_and_reaches_all_seasons_once() {
        let mut u = model::index(&State::demo().data).remove(0);
        u.chapters.truncate(1);
        u.chapters[0].ids = (1..=95).map(Uuid::from_u128).collect();
        let members = HashSet::from([Uuid::from_u128(83)]);
        for (width, height) in [(318., 136.), (465., 171.), (655., 198.)] {
            let first = Page::new(&u, &members, width, height, None);
            assert!(first.nodes.iter().any(|(id, _)| members.contains(id)));
            let edit = Page::new(&u, &HashSet::new(), width, height, Some(first.index));
            assert_eq!(edit.nodes, first.nodes);
            let mut ids = Vec::new();
            for i in 0..first.count {
                let page = Page::new(&u, &members, width, height, Some(i));
                for (id, p) in page.nodes {
                    assert!(p.x - page.label_width / 2. >= GUTTER);
                    assert!(p.x + page.label_width / 2. <= width - GUTTER);
                    assert!(
                        p.y >= page.diameter * 0.5 && p.y + page.diameter * 0.5 + LABEL <= height
                    );
                    ids.push(id)
                }
            }
            assert_eq!(ids, u.chapters[0].ids);
        }
    }

    #[test]
    fn preview_edges_follow_chapters_and_deduplicate_appearances() {
        let mut u = model::index(&State::demo().data).remove(0);
        let [a, b, c, d] = [1, 2, 3, 4].map(Uuid::from_u128);
        u.chapters = vec![
            model::Chapter {
                id: a,
                name: String::new(),
                ids: vec![a, b],
                works: vec![],
            },
            model::Chapter {
                id: b,
                name: String::new(),
                ids: vec![c, a, d],
                works: vec![],
            },
        ];
        let page = Page::new(&u, &HashSet::new(), 480., 186., None);
        assert_eq!(page.nodes.len(), 4);
        assert_eq!(
            page.edges(&u),
            BTreeMap::from([((0, 1), true), ((0, 2), true), ((0, 3), true)])
        );
    }
}
