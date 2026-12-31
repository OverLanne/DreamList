use super::*;
use crate::ui::effects::atlas::{Flight, Part, smooth};
use chrono::Datelike;
use iced::advanced::svg::{Handle, Renderer as _, Svg};
use iced::widget::column;
use iced::{
    Length, Point, Rectangle,
    advanced::{
        self, Renderer as _, Widget, layout, mouse, renderer,
        widget::{Tree, tree},
    },
};
use std::{cell::Cell, rc::Rc};

mod focus;
mod groups;
pub(super) mod orbit;

pub(super) const LABEL_WIDTH: f32 = 144.;

pub(super) fn scale(z: i8) -> f32 {
    1. + f32::from(z) * 0.16
}
pub(super) fn color(n: usize, light: bool) -> Color {
    let colors = if light {
        [0xb44723, 0x226aad, 0x7143b6, 0x047656, 0x98660c, 0xb13076]
    } else {
        [0xff986a, 0x71bdff, 0xbe94ff, 0x44dfa9, 0xffca5e, 0xf18fc1]
    };
    let c = colors[n % colors.len()];
    Color::from_rgb8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
#[derive(Clone, Copy)]
struct Node {
    id: Uuid,
    x: f32,
    sway: f32,
    lane: usize,
    tint: Option<usize>,
    dim: bool,
    hub: bool,
    chapter: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EdgeKind {
    Secondary,
    Forward,
    Both,
}

pub(super) struct Layout {
    nodes: Vec<Node>,
    series: HashMap<Uuid, Vec<Uuid>>,
    edges: Vec<(usize, usize, EdgeKind)>,
    focus: Option<focus::Plan>,
    groups: Option<groups::Groups>,
    pub offset: f32,
    pub max: f32,
}
impl Layout {
    pub fn seasons(&self, selected: Uuid) -> Option<&[Uuid]> {
        self.series
            .values()
            .find(|parts| parts.contains(&selected))
            .map(Vec::as_slice)
    }
    pub fn route(&self, c: &State, id: Uuid) -> Option<String> {
        Some(self.focus.as_ref()?.route(c, id))
    }
    pub fn selection_offset(&self, pick: Uuid, width: f32) -> Option<f32> {
        // A different series gets its own local orbit. Changing seasons keeps the viewport.
        if let Some(plan) = &self.focus {
            let node = self.nodes[plan.root];
            if self.series[&node.id].contains(&pick) {
                let side = 148_f32.min(width / 2.);
                return Some(
                    (self.offset + node.x - node.x.clamp(side, width - side)).clamp(0., self.max),
                );
            }
            return None;
        }
        let node = self.nodes.iter().find(|n| n.id == pick)?;
        let x = node.x;
        // Keep a selected film clear of the right-hand inspector.
        (self.seasons(pick).is_none() && x >= 90. && x <= width - 95.).then_some(self.offset)
    }
    pub fn new(c: &State, u: &Universe, width: f32) -> Self {
        let a = &c.atlas;
        let mut owner = HashSet::new();
        let mut hubs = HashSet::new();
        let mut folded_owner = HashMap::new();
        for ch in &u.chapters {
            if a.folded.contains(&ch.id) {
                for &id in &ch.ids {
                    folded_owner.entry(id).or_insert_with(Vec::new).push(ch.id);
                }
            } else {
                for &id in &ch.ids {
                    if !owner.insert(id) {
                        hubs.insert(id);
                    }
                }
            }
        }
        let mut nodes = Vec::new();
        let mut indices = HashMap::new();
        let mut collapsed = HashMap::new();
        // Projection only: do not change the source chronology or coalesce films.
        // An extra appearance of the same season resolves to the same sphere.
        let mut work_by_title = HashMap::new();
        for (work, _, parts) in u.chapters.iter().flat_map(|ch| &ch.works) {
            for &id in parts {
                if !c.data.titles[&id].film {
                    work_by_title.insert(id, *work);
                }
            }
        }
        let mut first = HashMap::new();
        let mut series = HashMap::<Uuid, Vec<Uuid>>::new();
        let mut list = Vec::new();
        for id in u.ordered(&c.data, a.order) {
            if u.memberships.get(&id).is_some_and(|groups| {
                !groups.is_empty() && groups.iter().all(|k| a.hidden.contains(k))
            }) {
                continue;
            }
            for &key in folded_owner.get(&id).into_iter().flatten() {
                if let std::collections::hash_map::Entry::Vacant(e) = collapsed.entry(key) {
                    e.insert(0);
                    list.push((key, true));
                }
            }
            if !owner.contains(&id) {
                continue;
            }
            if let Some(work) = work_by_title.get(&id) {
                let root = *first.entry(*work).or_insert(id);
                series.entry(root).or_default().push(id);
                if root != id {
                    continue;
                }
            }
            list.push((id, false));
        }
        series.retain(|_, parts| parts.len() > 1);
        let mut degree = HashMap::<Uuid, usize>::new();
        for key in u.crossings.iter().flatten() {
            *degree.entry(*key).or_default() += 1;
        }
        let largest = degree.values().max().copied().unwrap_or_default();
        for ch in &u.chapters {
            if largest > 1
                && degree.get(&ch.id) == Some(&largest)
                && let Some(i) = ch.ids.iter().find(|i| owner.contains(i))
            {
                hubs.insert(*i);
                break;
            }
        }
        let mut last = 0f32;
        let mut slots = [-500f32; 3];
        let mut last_in_chapter = HashMap::<Uuid, (f32, usize)>::new();
        let mut chapters_for = HashMap::<Uuid, Vec<Uuid>>::new();
        for ch in &u.chapters {
            for &id in &ch.ids {
                chapters_for.entry(id).or_default().push(ch.id);
            }
        }
        let mut anchor = 0.;
        let mut lane_steps = [0usize; 3];
        for (id, chapter) in list {
            let parts = series
                .get(&id)
                .map_or(std::slice::from_ref(&id), Vec::as_slice);
            let groups: BTreeSet<_> = parts
                .iter()
                .filter_map(|i| u.memberships.get(i))
                .flatten()
                .copied()
                .filter(|k| !a.hidden.contains(k))
                .collect();
            let visible = groups.first().copied();
            let selected = a.highlight.filter(|k| groups.contains(k));
            let tint = selected.or(visible).map(|k| u.branches[k].color);
            let hub = chapter || parts.iter().any(|i| hubs.contains(i)) || groups.len() > 1;
            let n = nodes.len();
            // Independent paths advance from their own preceding work. Shared
            // spheres wait for the furthest incoming branch. Vary the phase and
            // horizontal spacing while reserving space for two lines of text.
            let paths = parts
                .iter()
                .filter_map(|id| chapters_for.get(id))
                .flatten()
                .copied();
            let prior = paths
                .clone()
                .filter_map(|id| last_in_chapter.get(&id))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let story = a.order == Order::Story && u.chapters.len() > 1;
            let main = hub || n == 0 && story;
            let preferred = if main {
                1
            } else if !story {
                [1, 0, 2, 1, 2, 0, 1][n % 7]
            } else if let Some((_, lane)) = prior {
                *lane
            } else {
                [1, 0, 2, 0, 1, 2, 1, 2, 0][visible.unwrap_or(n) % 9]
            };
            let gap =
                [172., 217., 151., 182., 159., 229., 164.][(n + 2 * preferred) % 7] * scale(a.zoom);
            let start = if story {
                prior.map_or([0., 68., 142., 96., 38.][n % 5], |p| p.0 + gap)
            } else if n == 0 {
                0.
            } else {
                last + gap
            };
            let step =
                ([157., 203., 169., 189., 174.][n % 5] * scale(a.zoom)).max(LABEL_WIDTH + 10.);
            let room = |k: usize| start.max(slots[k] + step);
            // Let long paths bend into a free adjacent lane, avoiding
            // passages through an unrelated sphere on a crowded map.
            let preferred = if story && !main && prior.is_some() && lane_steps[preferred] % 4 == 3 {
                let adjacent = if preferred == 1 { (n % 2) * 2 } else { 1 };
                if room(adjacent) <= start && slots[adjacent] > 0. {
                    adjacent
                } else {
                    preferred
                }
            } else {
                preferred
            };
            let lane = if story && !main {
                (0..3)
                    .min_by_key(|&k| {
                        (room(k)
                            + if k == preferred {
                                0.
                            } else if prior.is_some() {
                                174.
                            } else {
                                74.
                            }) as i32
                    })
                    .unwrap_or(preferred)
            } else {
                preferred
            };
            let x = room(lane);
            for id in paths {
                last_in_chapter.insert(id, (x, lane));
            }
            last = x;
            slots[lane] = x;
            let x = x + 103.;
            if chapter {
                collapsed.insert(id, n);
            } else {
                for &part in parts {
                    indices.insert(part, n);
                }
            }
            if let Some(pick) = a.selection
                && (parts.contains(&pick)
                    || chapter
                        && !owner.contains(&pick)
                        && folded_owner.get(&pick).and_then(|k| k.first()) == Some(&id))
            {
                anchor = x;
            }
            let phase = lane_steps[lane] as f32 * 1.65 + lane as f32 * 2.31 + n as f32 * 0.37;
            lane_steps[lane] += 1;
            let sway = if hub { 0. } else { (phase + 1.1).sin() };
            nodes.push(Node {
                id,
                x,
                lane,
                tint,
                sway,
                dim: !chapter
                    && a.highlight.is_some()
                    && selected.is_none()
                    && !a.detail().is_some_and(|i| parts.contains(&i)),
                hub,
                chapter,
            });
        }
        let mut edges = Vec::new();
        let mut seen = HashMap::new();
        let mut link = |i: usize, j: usize, dashed: bool| {
            if i != j {
                let index = seen.entry((i.min(j), i.max(j))).or_insert_with(|| {
                    edges.push((i, j, EdgeKind::Secondary));
                    edges.len() - 1
                });
                if !dashed {
                    let edge = &mut edges[*index];
                    // A secondary link has no direction. Once seasons share a
                    // sphere, A1 → special → A2 has no single direction either.
                    if edge.2 == EdgeKind::Secondary {
                        *edge = (i, j, EdgeKind::Forward);
                    } else if edge.0 != i {
                        edge.2 = EdgeKind::Both;
                    }
                }
            }
        };
        let mut ends = HashMap::new();
        for ch in &u.chapters {
            if let Some(&n) = collapsed.get(&ch.id) {
                ends.insert(ch.id, n);
                for id in &ch.ids {
                    if let Some(&other) = indices.get(id) {
                        link(n, other, true);
                    }
                    for other in folded_owner.get(id).into_iter().flatten() {
                        if let Some(&m) = collapsed.get(other) {
                            link(n, m, true);
                        }
                    }
                }
                continue;
            }
            // All titles of a folded chapter may have been hidden.
            if a.folded.contains(&ch.id) {
                continue;
            }
            if let Some(&n) = ch.ids.iter().find_map(|id| indices.get(id)) {
                ends.insert(ch.id, n);
            }
            // Only adjacent titles in a source chronology get a solid line.
            for pair in ch.ids.windows(2) {
                if let (Some(&i), Some(&j)) = (indices.get(&pair[0]), indices.get(&pair[1])) {
                    link(i, j, false)
                }
            }
            for (_, _, parts) in &ch.works {
                for pair in parts.windows(2) {
                    if let (Some(&i), Some(&j)) = (indices.get(&pair[0]), indices.get(&pair[1])) {
                        link(i, j, true)
                    }
                }
            }
        }
        let focus = a.detail().and_then(|pick| {
            let root = *indices.get(&pick)?;
            let ids = series.get(&nodes[root].id)?;
            Some(focus::Plan::new(root, ids, &indices, u, &a.folded))
        });
        let groups = if focus.is_none() && a.order == Order::Story {
            groups::Groups::arrange(
                &mut nodes, u, &indices, &collapsed, &mut ends, width, a.zoom,
            )
        } else {
            None
        };
        if let Some(g) = &groups {
            let index = a
                .selection
                .and_then(|id| {
                    indices.get(&id).copied().or_else(|| {
                        folded_owner
                            .get(&id)?
                            .iter()
                            .find_map(|key| collapsed.get(key).copied())
                    })
                })
                .unwrap_or(g.center);
            anchor = nodes[index].x;
        }
        for [left, right] in &u.crossings {
            if let (Some(&i), Some(&j)) = (ends.get(left), ends.get(right)) {
                link(i, j, true)
            }
        }
        let width = a.map_width(width);
        let extent = if let Some(plan) = &focus {
            let (x, extent) = plan.arrange(&mut nodes, width, a.zoom);
            anchor = x;
            extent
        } else {
            nodes.iter().map(|n| n.x + 103.).fold(0f32, f32::max)
        };
        let max = (extent - width).max(0.);
        let offset = a.offset.unwrap_or(anchor - width / 2.).clamp(0., max);
        let shift = (width - extent).max(0.) / 2. - offset;
        for node in &mut nodes {
            node.x += shift
        }
        Self {
            nodes,
            series,
            edges,
            focus,
            groups,
            offset,
            max,
        }
    }
}

pub(super) fn map_height(height: f32) -> f32 {
    (height - tokens::HEADER_HEIGHT - 178.).max(304.)
}

// Keep just the visible poses, never another widget tree or decoded images.
// Redraws interpolate from these coordinates without re-running the layout.
pub(super) struct Transition {
    start: Instant,
    poses: HashMap<Uuid, (Point, f32)>,
    returning: Option<orbit::Orbit>,
    pub(super) inspector_from: f32,
    pub(super) leaving_route: Option<String>,
    pub(super) leaving_scroll: Option<progress::Position>,
    moon_phase: f32,
}

impl Transition {
    pub(super) fn active(&self) -> bool {
        self.start.elapsed() < crate::ui::effects::atlas::EXPAND
    }

    pub(super) fn timeline(&self) -> Flight {
        Flight {
            start: self.start,
            offset: iced::Vector::ZERO,
            scale: 1.,
        }
    }

    fn to(&self, id: Uuid, pos: Point, size: f32) -> Flight {
        let (origin, diameter) = self.poses.get(&id).copied().unwrap_or((pos, -8.));
        Flight {
            start: self.start,
            offset: origin - pos,
            scale: (diameter + 8.) / (size + 8.),
        }
    }

    pub(super) fn capture(
        c: &State,
        l: &Layout,
        window: Size,
        target: Uuid,
        click: Option<(Point, f32)>,
        overview: bool,
    ) -> Self {
        let a = &c.atlas;
        let h = map_height(window.height);
        let g = Geometry::new(h, a.zoom, a.order);
        let groups = l
            .groups
            .as_ref()
            .map(|v| v.scene(&l.nodes, h, a.zoom, a.detail(), &l.series));
        let orbit = l
            .focus
            .as_ref()
            .map(|plan| orbit::Orbit::new(h, l.nodes[plan.root].x, a.zoom));
        let start = Instant::now();
        let previous = a.expansion.as_ref().filter(|t| t.active());
        let mut poses = HashMap::new();
        // Preserve any covers still leaving the viewport on a quick reversal.
        if let Some(prev) = previous {
            let f = prev.timeline();
            let k = Part::Depart.frame(f, f.fraction(start)).1;
            if k > 0. {
                for (&id, &(pos, size)) in &prev.poses {
                    poses.insert(id, (pos, (size + 8.) * k - 8.));
                }
            }
        }
        for (i, node) in l.nodes.iter().enumerate() {
            if node.x < -LABEL_WIDTH / 2. || node.x > window.width + LABEL_WIDTH / 2. {
                continue;
            }
            let (mut pos, mut size) = if let (Some(plan), Some(o)) = (&l.focus, orbit) {
                plan.pose(i, node, &g, h, a.zoom, o)
            } else if let Some(s) = &groups {
                (s.positions[i], s.sizes[i])
            } else {
                (
                    g.center(node),
                    g.size(node.hub || a.detail() == Some(node.id)),
                )
            };
            if let Some(clicked) = click
                && l.series
                    .get(&node.id)
                    .is_some_and(|ids| ids.contains(&target))
            {
                (pos, size) = clicked;
            }
            if let Some(prev) = previous {
                let f = prev.to(node.id, pos, size);
                let (delta, k) = f.frame(f.fraction(start));
                pos += delta;
                size = (size + 8.) * k - 8.;
            }
            poses.insert(node.id, (pos, size));
        }
        let returning = orbit.filter(|_| overview && !a.all_links).map(|mut o| {
            // A background press can reverse the flight before the orbit settles.
            o.center = l
                .focus
                .as_ref()
                .and_then(|plan| poses.get(&l.nodes[plan.root].id))
                .map_or(o.center, |p| p.0);
            o
        });
        // A quick background press reverses from the current drawer position.
        let inspector_from = previous.map_or(if a.overview { 0. } else { 1. }, |t| {
            Inspector::progress(t.inspector_from, a.overview, t.timeline().fraction(start))
        });
        let moon_phase =
            previous.map_or(1., |t| smooth((t.timeline().fraction(start) - 0.18) / 0.82));
        Self {
            start,
            poses,
            returning,
            inspector_from,
            leaving_route: (overview && !a.all_links)
                .then(|| l.route(c, target))
                .flatten(),
            leaving_scroll: a.episode_scroll,
            moon_phase,
        }
    }
}

fn expand(
    flight: Option<Flight>,
    part: Part,
    child: impl Into<Element<'static, Message>>,
) -> Element<'static, Message> {
    match flight {
        Some(f) => motion(MotionFx::AtlasExpand(f, part), child),
        None => child.into(),
    }
}
struct Field {
    detail: Option<Uuid>,
    opening: Option<orbit::Opening>,
    timeline: Option<Flight>,
    links: Rc<Links>,
    moving: Vec<MovingLink>,
    labels: Rc<Cell<f32>>,
    selected_label: Rc<Cell<f32>>,
    animate: bool,
    offset: f32,
    max: f32,
}
// While the two layouts exchange places the path endpoints follow the
// same flight as the spheres. Small quads batch without resizing SVGs.
struct MovingLink {
    start: Point,
    end: Point,
    from: iced::Vector,
    to: iced::Vector,
    tint: Color,
}

impl MovingLink {
    fn draw(
        &self,
        r: &mut iced::Renderer,
        b: Rectangle,
        clip: Rectangle,
        phase: f32,
        strength: f32,
    ) {
        let k = 1. - smooth(phase / 0.88);
        let origin = iced::Vector::new(b.x, b.y);
        let start = self.start + self.from * k + origin;
        let end = self.end + self.to * k + origin;
        let clip = clip.expand(1.);
        if start.x.max(end.x) < clip.x || start.x.min(end.x) > clip.x + clip.width {
            return;
        }
        let d = end - start;
        let bend = (d.x.abs() * 0.13).min(32.);
        let count = ((d.x.abs() + d.y.abs()) / 5.).ceil().clamp(1., 280.) as usize;
        for i in 1..count {
            let t = i as f32 / count as f32;
            let p = start + iced::Vector::new(d.x * t, d.y * smooth(t) - 4. * bend * t * (1. - t));
            if clip.contains(p) {
                r.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: p.x - 1.,
                            y: p.y - 1.,
                            width: 2.,
                            height: 2.,
                        },
                        border: iced::border::rounded(1.),
                        ..Default::default()
                    },
                    self.tint.scale_alpha(strength),
                );
            }
        }
    }
}

struct Links {
    universe: Uuid,
    lines: Vec<(Svg, Rectangle)>,
    rings_start: usize,
    tracks: Vec<focus::Track>,
}

struct LayerFade {
    opacity: f32,
    rings: f32,
    ready: f32,
}

impl Links {
    fn paint(
        &self,
        r: &mut iced::Renderer,
        clip: Rectangle,
        b: Rectangle,
        motion: &focus::Motion,
        fade: LayerFade,
    ) {
        let count = |len: usize| (len as f32 * fade.ready) as usize;
        for (i, (curve, relative)) in self.lines[..count(self.lines.len())].iter().enumerate() {
            let area = *relative + iced::Vector::new(b.x, b.y);
            if area.intersects(&clip) {
                let opacity = if i >= self.rings_start {
                    fade.rings
                } else {
                    fade.opacity
                };
                r.draw_svg(curve.clone().opacity(curve.opacity * opacity), area, area);
            }
        }
        motion.draw(&self.tracks[..count(self.tracks.len())], r, b, fade.opacity);
    }
}
#[derive(Default)]
struct FieldState {
    press: Option<Press>,
    motion: focus::Motion,
    phase: f32,
    // Keep one layer of paths, never the previous view or poster cache.
    settled: Option<(Rc<Links>, Rectangle)>,
    selection: Option<Uuid>,
    changed: Option<Instant>,
}

fn link_mix(t: f32) -> f32 {
    smooth((t - 0.55) / 0.37)
}

struct Press {
    origin: Point,
    offset: f32,
    detail: Option<Uuid>,
    moved: bool,
}
impl Press {
    fn pan(&mut self, position: Point) -> Option<f32> {
        self.moved |= self.origin.distance(position) > 4.;
        self.moved
            .then_some(self.offset + self.origin.x - position.x)
    }

    fn click(self, position: Point, detail: Option<Uuid>) -> Option<Uuid> {
        self.detail
            .filter(|id| Some(*id) == detail && !self.moved && self.origin.distance(position) <= 4.)
    }
}

impl Widget<Message, iced::Theme, iced::Renderer> for Field {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<FieldState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(FieldState::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Fill)
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        l: advanced::Layout<'_>,
        cursor: mouse::Cursor,
        _: &iced::Renderer,
        _: &mut dyn advanced::Clipboard,
        sh: &mut advanced::Shell<'_, Message>,
        _: &Rectangle,
    ) {
        if let iced::Event::Window(iced::window::Event::RedrawRequested(now)) = event {
            let state = tree.state.downcast_mut::<FieldState>();
            state.phase = self.timeline.map_or(1., |f| f.fraction(*now));
            if state.selection != self.detail {
                state.changed =
                    (self.animate && state.selection.is_some() && self.timeline.is_none())
                        .then_some(*now);
                state.selection = self.detail;
            }
            let fade = if self.animate {
                state.changed.map_or(1., |start| {
                    smooth(now.saturating_duration_since(start).as_secs_f32() / 0.19)
                })
            } else {
                1.
            };
            if fade >= 1. {
                state.changed = None;
            }
            let entering = smooth((state.phase - 0.38) / 0.56);
            self.labels.set(entering);
            self.selected_label.set(entering * (0.3 + 0.7 * fade));
            if state.phase >= 1. {
                state.settled = Some((self.links.clone(), l.bounds()));
            }
            if state.motion.tick(&self.links.tracks, *now, self.animate)
                || state.phase < 1.
                || fade < 1.
            {
                sh.request_redraw();
            }
            return;
        }
        let drag = &mut tree.state.downcast_mut::<FieldState>().press;
        let over = cursor.is_over(l.bounds());
        let to = match event {
            iced::Event::Mouse(mouse::Event::WheelScrolled { delta })
                if cursor.land().is_over(l.bounds()) =>
            {
                *drag = None;
                let (x, y) = match *delta {
                    mouse::ScrollDelta::Pixels { x, y } => (x, y),
                    mouse::ScrollDelta::Lines { x, y } => (x * 48., y * 48.),
                };
                self.offset - if x.abs() > y.abs() { x } else { y }
            }
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if over && (self.max > 0. || self.detail.is_some()) =>
            {
                *drag = cursor.position().map(|origin| Press {
                    origin,
                    offset: self.offset,
                    detail: self.detail,
                    moved: false,
                });
                sh.capture_event();
                return;
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let Some(to) = drag.as_mut().and_then(|press| press.pan(*position)) else {
                    return;
                };
                to
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(press) = drag.take() {
                    if over
                        && let Some(p) = cursor.position()
                        && let Some(id) = press.click(p, self.detail)
                    {
                        sh.publish(send(Command::Overview(id)));
                    }
                    sh.capture_event();
                }
                return;
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(_) | mouse::Event::CursorLeft)
            | iced::Event::Window(iced::window::Event::Unfocused) => {
                *drag = None;
                return;
            }
            _ => return,
        };
        let to = to.clamp(0., self.max);
        if to.is_finite() && (self.offset - to).abs() > 0.01 {
            sh.publish(send(Command::Scroll(to)))
        }
        sh.capture_event()
    }
    fn mouse_interaction(
        &self,
        t: &Tree,
        l: advanced::Layout<'_>,
        c: mouse::Cursor,
        _: &Rectangle,
        _: &iced::Renderer,
    ) -> mouse::Interaction {
        if self.max > 0. && t.state.downcast_ref::<FieldState>().press.is_some() {
            mouse::Interaction::Grabbing
        } else if self.max > 0. && c.is_over(l.bounds()) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut iced::Renderer,
        _: &iced::Theme,
        _: &renderer::Style,
        l: advanced::Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let b = l.bounds();
        let Some(clip) = b.intersection(viewport) else {
            return;
        };
        r.with_layer(clip, |r| {
            let state = tree.state.downcast_ref::<FieldState>();
            let phase = if self.timeline.is_some() {
                state.phase
            } else {
                1.
            };
            let previous = state
                .settled
                .as_ref()
                .filter(|(old, _)| old.universe == self.links.universe);
            let mix = if previous.is_some() {
                link_mix(phase)
            } else {
                smooth(phase / 0.65)
            };
            let moving = !self.moving.is_empty();
            let leave = if moving { smooth(phase / 0.28) } else { mix };
            if leave < 1.
                && let Some((old, bounds)) = previous
            {
                old.paint(
                    r,
                    clip,
                    *bounds,
                    &focus::Motion::default(),
                    LayerFade {
                        opacity: 1. - leave,
                        rings: 1. - smooth(phase / 0.12),
                        ready: 1.,
                    },
                );
            }
            if moving && mix < 1. && leave > 0. {
                for link in &self.moving {
                    link.draw(r, b, clip, phase, leave * (1. - mix));
                }
            }
            // Prime destination SVGs incrementally while the old map is visible.
            let ready = if mix > 0. {
                1.
            } else if matches!(r, iced::Renderer::Primary(_)) {
                (phase / 0.53).min(1.)
            } else {
                0.
            };
            if let Some(o) = &self.opening {
                o.draw(r, b, phase);
            }
            // Static rings only coincide with the moving covers at the ends of a flight.
            self.links.paint(
                r,
                clip,
                b,
                &state.motion,
                LayerFade {
                    opacity: mix,
                    rings: smooth((phase - 0.81) / 0.17),
                    ready,
                },
            );
        })
    }
}

// Both iced renderers preserve the SVG aspect ratio even for non-square bounds.
// Use exact integer dimensions. Only the placement changes during a pan, so
// the renderer keeps the same content-addressed raster between frames.
fn connect(
    lines: &mut Vec<(Svg, Rectangle)>,
    mut p: Point,
    mut q: Point,
    ink: Color,
    dashed: bool,
    viewport: f32,
) {
    if p.x > q.x {
        std::mem::swap(&mut p, &mut q)
    }
    let dx = (q.x - p.x).round();
    let dy = (q.y - p.y).round();
    let dash = if dashed { "stroke-dasharray='3 6'" } else { "" };
    let mut line = |x: f32, y: f32, w: f32, h: f32, path: String| {
        let halo = if dashed {
            String::new()
        } else {
            format!("<path d='{path}' fill='none' stroke='white' stroke-width='9' opacity='.13'/>")
        };
        let bytes=format!("<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}'>{halo}<path d='{path}' fill='none' stroke='white' stroke-width='1.45' {dash}/></svg>").into_bytes();
        let curve = Svg::new(Handle::from_memory(bytes))
            .color(Color { a: 1., ..ink })
            .opacity(ink.a);
        lines.push((
            curve,
            Rectangle {
                x,
                y,
                width: w,
                height: h,
            },
        ));
    };
    let top = p.y.min(q.y) - 2.;
    let start = 2. + (-dy).max(0.);
    let end = 2. + dy.max(0.);
    if dx < 2. {
        line(
            p.x - 58.,
            top,
            60.,
            dy.abs() + 4.,
            format!("M58 {start} Q-50 {} 58 {end}", (start + end) / 2.),
        );
    } else if dx <= 480. {
        let mid = 2. + dx / 2.;
        let right = 2. + dx;
        if dy.abs() < 72. {
            line(
                p.x - 2.,
                top - 32.,
                dx + 4.,
                dy.abs() + 36.,
                format!(
                    "M2 {} Q{mid} {} {right} {}",
                    start + 32.,
                    (start + end) / 2. - 26.,
                    end + 32.
                ),
            );
        } else {
            line(
                p.x - 2.,
                top,
                dx + 4.,
                dy.abs() + 4.,
                format!("M2 {start} C{mid} {start} {mid} {end} {right} {end}"),
            );
        }
    } else {
        // Split long connections into visible portions of one parabola. No
        // enormous textures and no per-pixel quads for a distant endpoint.
        let y = |x: f32| {
            let t = x / dx;
            (dy * t - 144. * t * (1. - t)).round()
        };
        const SPAN: f32 = 352.;
        let mut x = ((-p.x).max(0.) / SPAN).floor() * SPAN;
        while x < dx && x + p.x < viewport {
            let w = SPAN.min(dx - x);
            let (a, b) = (y(x), y(x + w));
            let c = 2. * y(x + w / 2.) - (a + b) / 2.;
            let low = a.min(b).min(c).floor() - 2.;
            let height = a.max(b).max(c).ceil() - low + 2.;
            line(
                p.x + x,
                p.y + low,
                w,
                height,
                format!("M0 {} Q{} {} {w} {}", a - low, w / 2., c - low, b - low),
            );
            x += SPAN;
        }
    }
}

struct Geometry {
    step: f32,
    max_size: f32,
    sway: f32,
    caption: f32,
    year: bool,
}
impl Geometry {
    fn new(h: f32, zoom: i8, order: Order) -> Self {
        let step = h / 3.;
        let year = order == Order::Release && h >= 380.;
        let caption = if year { 50. } else { 35. };
        let max_size = (82. * scale(zoom).min(1.18))
            .min(step - caption - 27.)
            .max(30.)
            .floor();
        // The progress badge needs another seven pixels above the caption.
        let sway = ((step - caption - max_size.max(38.) - 24.) / 2.).clamp(0., 60.);
        Self {
            step,
            max_size,
            sway,
            caption,
            year,
        }
    }
    fn center(&self, node: &Node) -> Point {
        Point::new(
            node.x,
            ((node.lane as f32 + 0.5) * self.step - self.caption / 2. + node.sway * self.sway)
                .round(),
        )
    }
    fn size(&self, hub: bool) -> f32 {
        let diameter = if hub {
            self.max_size
        } else {
            (self.max_size * 0.68).max(38.)
        };
        // Integral half-height for both halves of the software circle clip.
        (diameter / 2.).floor() * 2.
    }
}

const LABEL_FONT: iced::Font = iced::Font {
    weight: iced::font::Weight::Bold,
    ..crate::ui::fonts::FAMILY
};
const TEXT_WIDTH: f32 = LABEL_WIDTH - 11.;

// The same visible nodes are rebuilt on every pan. Measure each distinct
// title once per layout type, including the real bold face and ellipsis.
fn caption(label: &str, one_line: bool) -> String {
    thread_local! {
        static CAPTIONS: [std::cell::RefCell<HashMap<String, String>>; 2] =
            std::array::from_fn(|_| Default::default());
    }
    CAPTIONS.with(|caches| {
        let mut cache = caches[usize::from(one_line)].borrow_mut();
        if let Some(value) = cache.get(label) {
            return value.clone();
        }
        let value = if one_line {
            let title = label.split_whitespace().collect::<Vec<_>>().join(" ");
            shorten_to_fit(&title, |s| font_width(s, 12., LABEL_FONT) <= TEXT_WIDTH)
                .unwrap_or(title)
        } else {
            directory::two_lines(label, TEXT_WIDTH, 12., LABEL_FONT)
        };
        if cache.len() >= 256 {
            cache.clear();
        }
        cache.insert(label.to_owned(), value.clone());
        value
    })
}

pub(super) fn map(
    shell: &Shell,
    u: &Universe,
    l: &Layout,
    h: f32,
    animate: bool,
) -> Element<'static, Message> {
    let c = &shell.cinema;
    let a = &c.atlas;
    let w = shell.size.width;
    let selected = tokens::accent(shell.light_theme);
    let ink = |n: &Node| n.tint.map_or(selected, |k| color(k, shell.light_theme));
    let geometry = Geometry::new(h, a.zoom, a.order);
    let focus = l.focus.as_ref();
    let scene = focus.map(|plan| focus::Scene::new(plan, l, shell, &geometry, h));
    let grouped = l
        .groups
        .as_ref()
        .map(|g| g.scene(&l.nodes, h, a.zoom, a.detail(), &l.series));
    let transition = a.expansion.as_ref().filter(|t| animate && t.active());
    let opening = scene.as_ref().and_then(|s| {
        let parts = l.seasons(a.selection?)?;
        let orbit = s.orbit;
        let flight = transition?.to(l.nodes[focus?.root].id, orbit.center, orbit.size);
        Some(orbit::Opening {
            flight,
            orbit,
            colors: orbit::inks(c, parts, shell.light_theme),
        })
    });
    let flight = opening.as_ref().map(|o| o.flight);
    let mut returning = None;
    let center = |i: usize| {
        if let Some(g) = &grouped {
            return g.positions[i];
        }
        scene
            .as_ref()
            .map_or_else(|| geometry.center(&l.nodes[i]), |s| s.positions[i])
    };
    let mut lines = vec![];
    let mut moving = vec![];
    for &(i, j, kind) in &l.edges {
        let dash = kind == EdgeKind::Secondary;
        if let Some(t) = transition
            && moving.len() < 48
            && [i, j]
                .iter()
                .all(|&n| (-LABEL_WIDTH..=w + LABEL_WIDTH).contains(&l.nodes[n].x))
        {
            let start = center(i);
            let end = center(j);
            let offset = |n: usize, target: Point| {
                t.poses
                    .get(&l.nodes[n].id)
                    .map_or(iced::Vector::ZERO, |(p, _)| *p - target)
            };
            moving.push(MovingLink {
                start,
                end,
                from: offset(i, start),
                to: offset(j, end),
                tint: ink(&l.nodes[i]).scale_alpha(if dash { 0.32 } else { 0.86 }),
            });
        }
        if !dash && focus.is_some_and(|f| i == f.root || j == f.root) {
            continue;
        }
        let p = &l.nodes[i];
        let q = &l.nodes[j];
        if let (Some(g), Some(layout)) = (&grouped, &l.groups) {
            if p.x.min(q.x) <= w + 130. && p.x.max(q.x) >= -130. {
                let tint = if dash && layout.branch(i) == 0 {
                    ink(q)
                } else {
                    ink(p)
                };
                let dim = p.dim || q.dim || g.dim(layout, i) || g.dim(layout, j);
                g.connect(
                    &mut lines,
                    (i, j),
                    tint.scale_alpha(if dim {
                        0.15
                    } else if (p.x - q.x).abs() > w * 0.36 {
                        if dash { 0.30 } else { 0.49 }
                    } else if dash {
                        0.64
                    } else {
                        0.93
                    }),
                    kind,
                    w,
                    h,
                );
            }
            continue;
        }
        if p.x.min(q.x) > w + 60. || p.x.max(q.x) < -42. {
            continue;
        }
        let tint = if dash {
            tokens::muted(shell.light_theme)
        } else if p.hub {
            ink(q)
        } else {
            ink(p)
        };
        connect(
            &mut lines,
            center(i),
            center(j),
            tint.scale_alpha(if focus.is_some() || p.dim || q.dim {
                0.13
            } else if dash {
                if p.hub || q.hub { 0.45 } else { 0.29 }
            } else {
                0.85
            }),
            dash || focus.is_some(),
            w,
        );
    }
    let rings_start = lines.len();
    let label_opacity = Rc::new(Cell::new(1.));
    let selected_opacity = Rc::new(Cell::new(1.));
    let mut contents = stack![Space::new().width(Fill).height(Fill)];
    // The moving selection must pass over its neighbours.
    let foreground = transition.and(a.selection).and_then(|id| {
        l.nodes.iter().position(|node| {
            node.id == id
                || l.series
                    .get(&node.id)
                    .is_some_and(|parts| parts.contains(&id))
        })
    });
    for index in (0..l.nodes.len())
        .filter(|&i| Some(i) != foreground)
        .chain(foreground)
    {
        let node = &l.nodes[index];
        let departing = if node.x < -LABEL_WIDTH / 2. || node.x > w + LABEL_WIDTH / 2. {
            let Some(&pose) = transition.and_then(|t| t.poses.get(&node.id)) else {
                continue;
            };
            if pose.1 < 2. {
                continue;
            }
            Some(pose)
        } else {
            None
        };
        let parts = l.series.get(&node.id);
        let active = a
            .detail()
            .is_some_and(|id| node.id == id || parts.is_some_and(|ids| ids.contains(&id)));
        let orbit = scene.as_ref().filter(|_| active).map(|s| s.orbit);
        let size = if let Some(g) = &grouped {
            g.sizes[index]
        } else {
            scene
                .as_ref()
                .map_or_else(|| geometry.size(node.hub || active), |s| s.sizes[index])
        };
        let (pos, size) = departing.unwrap_or((center(index), size));
        let direct = focus.and_then(|f| f.neighbor(index, a.selection?));
        let mut count_badge = None;
        let mut episode_caption = None;
        let mut premiere = None;
        let dim = if let (Some(g), Some(layout)) = (&grouped, &l.groups) {
            node.dim || g.dim(layout, index)
        } else if focus.is_some() && !a.all_links {
            !active && direct.is_none()
        } else {
            node.dim
        };
        let tint = if active {
            selected
        } else if dim {
            tokens::muted(shell.light_theme).scale_alpha(0.58)
        } else if let Some(ink) = scene.as_ref().and_then(|s| s.tint(index)) {
            ink
        } else {
            ink(node)
        };
        if departing.is_some() {
            // Only the cover exits. No offscreen labels, paths or hit targets.
        } else if let Some(orbit) = orbit.filter(|_| !a.all_links) {
            lines.push(orbit.line(selected));
        } else if let Some(parts) = parts {
            let (svg, done) = orbit::segments(c, parts, shell.light_theme);
            let diameter = size + 22.;
            lines.push((
                svg.opacity(if dim { 0.35 } else { 1. }),
                Rectangle {
                    x: pos.x - diameter / 2.,
                    y: pos.y - diameter / 2.,
                    width: diameter,
                    height: diameter,
                },
            ));
            count_badge = Some(orbit::counter(done, parts.len(), dim));
        } else if node.hub || active {
            static ORBIT: std::sync::LazyLock<Handle> = std::sync::LazyLock::new(|| {
                Handle::from_memory(br#"<svg xmlns="http://www.w3.org/2000/svg" width="110" height="110"><circle cx="55" cy="55" r="54" fill="none" stroke="white" stroke-width="1.2" stroke-dasharray="3 3"/></svg>"#.as_slice())
            });
            let diameter = size + 20.;
            let p = pos;
            lines.push((
                Svg::from(&*ORBIT)
                    .color(tint)
                    .opacity(if dim { 0.16 } else { 0.64 }),
                Rectangle {
                    x: p.x - diameter / 2.,
                    y: p.y - diameter / 2.,
                    width: diameter,
                    height: diameter,
                },
            ));
        }
        let mut dot = stack![Space::new().width(size).height(size)];
        let (label, cmd) = if node.chapter {
            let Some(ch) = u.chapters.iter().find(|ch| ch.id == node.id) else {
                continue;
            };
            dot = dot.push(container(Icon::StackLayers.view().width(23).height(23)).center(size));
            (
                format!("{} · {}", ch.name, ch.ids.len()),
                Command::Chapter(ch.id),
            )
        } else {
            let ids = parts.map_or(std::slice::from_ref(&node.id), Vec::as_slice);
            let work = parts.and_then(|_| {
                u.chapters
                    .iter()
                    .flat_map(|ch| &ch.works)
                    .find(|work| work.2.contains(&node.id))
            });
            let target = if active {
                a.selection.unwrap_or(node.id)
            } else {
                direct
                    .or_else(|| focus.and_then(|f| f.representative(index)))
                    .or_else(|| work.and_then(|(key, _, _)| a.last_season.get(key).copied()))
                    .filter(|id| ids.contains(id))
                    .or_else(|| {
                        ids.iter()
                            .copied()
                            .find(|i| matches!(c.data.titles[i].status, WATCHING | REWATCHING))
                    })
                    .unwrap_or(node.id)
            };
            let t = &c.data.titles[&target];
            if geometry.year {
                premiere = t.premiere_date();
            }
            if !a.hide_covers && t.cover {
                dot = dot.push(shell.poster(t, size, size, size / 2.));
            } else {
                dot = dot.push(super::planets::world(node.tint.unwrap_or(3), target, size));
            }
            let progress = progress::Progress::new(c, t);
            if let Some(p) = &progress {
                if parts.is_some()
                    && let Some(label) = c.atlas_season(target)
                {
                    episode_caption = Some(format!("Сезон {} · {}", label.chip(), p.summary()));
                }
                if active && !a.all_links {
                    count_badge = Some(p.dots(shell.light_theme, size));
                } else if !active {
                    dot = dot.push(p.notches(size));
                }
            }
            let complete = matches!(t.status, WATCHED | REWATCHING);
            if parts.is_none() && progress.is_none() && (complete || t.status == WATCHING) {
                dot = dot.push(
                    pin(container(
                        if !complete { Icon::Play } else { Icon::Check }
                            .view()
                            .style(move |_, _| iced::widget::svg::Style {
                                color: Some(selected),
                            })
                            .width(12)
                            .height(12),
                    )
                    .center(19)
                    .style(move |theme: &iced::Theme| container::Style {
                        background: Some(
                            if tokens::light(theme) {
                                Color::from_rgb8(212, 246, 232)
                            } else {
                                Color::from_rgb8(14, 53, 44)
                            }
                            .into(),
                        ),
                        text_color: Some(selected),
                        border: iced::Border::default()
                            .rounded(20)
                            .color(tokens::surface(theme))
                            .width(2.),
                        ..Default::default()
                    }))
                    .x(size - 19.)
                    .y(size - 19.),
                );
            }
            let name = if let Some((_, name, _)) = work {
                let title = name.as_str();
                title.split(" — сезон ").next().unwrap_or(title).to_owned()
            } else {
                t.name_in_links().to_owned()
            };
            if !active && let Some(summary) = focus.and_then(|f| f.caption(c, target)) {
                episode_caption = Some(summary);
            }
            (
                if focus.is_some() && !active {
                    t.name.clone()
                } else {
                    name
                },
                if active && parts.is_some() {
                    Command::AllLinks(target)
                } else if parts.is_some() {
                    Command::ExpandSeries(target, pos, size)
                } else {
                    Command::Select(target)
                },
            )
        };
        let dot: Element<'static, Message> = if scene.is_some() || dim {
            motion(MotionFx::AtlasDim(dim), dot)
        } else {
            dot.into()
        };
        let ring = container(dot)
            .padding(4)
            .style(move |theme: &iced::Theme| container::Style {
                background: Some(tokens::surface(theme).into()),
                border: iced::Border::default()
                    .rounded(100)
                    .color(tint)
                    .width(if active { 2.5 } else { 1. }),
                shadow: iced::Shadow {
                    color: tint.scale_alpha(if active { 0.5 } else { 0.18 }),
                    blur_radius: if active { 23. } else { 10. },
                    ..Default::default()
                },
                ..Default::default()
            });
        if departing.is_some() {
            contents = contents.push(
                pin(expand(
                    transition.map(Transition::timeline),
                    Part::Depart,
                    ring,
                ))
                .x(pos.x - size / 2. - 4.)
                .y(pos.y - size / 2. - 4.),
            );
            continue;
        }
        let compact = grouped.as_ref().is_some_and(|g| g.compact);
        if compact || (grouped.is_some() && caption(&label, true).ends_with('…')) {
            episode_caption = None;
        }
        let cap = caption(&label, compact || episode_caption.is_some());
        let alpha = if active {
            &selected_opacity
        } else {
            &label_opacity
        };
        let muted = tokens::muted(shell.light_theme);
        let faded = |ink: Color| {
            let alpha = alpha.clone();
            move |_: &iced::Theme| text::Style {
                color: Some(ink.scale_alpha(alpha.get())),
            }
        };
        let mut labels = column![
            text(cap)
                .font(LABEL_FONT)
                .size(12)
                .line_height(iced::Pixels(14.))
                .align_x(Center)
                .wrapping(text::Wrapping::None)
        ]
        .align_x(Center);
        if let Some(summary) = episode_caption {
            labels = labels.push(
                text(summary)
                    .size(11)
                    .line_height(iced::Pixels(14.))
                    .wrapping(text::Wrapping::None)
                    .style(faded(if !active && direct.is_some() {
                        tint
                    } else {
                        muted
                    })),
            );
        }
        if let Some(date) = premiere {
            labels = labels.push(
                text(date.year().to_string())
                    .size(11)
                    .line_height(iced::Pixels(14.))
                    .style(faded(muted)),
            );
        }
        let paper = alpha.clone();
        let caption = container(labels)
            .padding([1, 5])
            .max_width(LABEL_WIDTH)
            .max_height(geometry.caption - 5.)
            .clip(true)
            .style(move |theme: &iced::Theme| container::Style {
                background: Some(
                    theme
                        .palette()
                        .background
                        .scale_alpha(paper.get() * if dim { 0.45 } else { 0.86 })
                        .into(),
                ),
                border: iced::Border::default().rounded(6),
                ..Default::default()
            });
        let style = move |theme: &iced::Theme, status| {
            let mut st = button::text(theme, status);
            st.background = None;
            st.text_color = if active || status == button::Status::Hovered {
                selected
            } else if dim {
                theme.palette().text.scale_alpha(0.48)
            } else {
                theme.palette().text
            };
            st
        };
        let node_button = button(ring)
            .padding(0)
            .style(style)
            .on_press(send(cmd.clone()));
        let hint = if active && orbit.is_some() {
            if a.all_links {
                format!("{label} · Выделить сезон")
            } else {
                format!("{label} · Все связи")
            }
        } else {
            label
        };
        let node_flight = transition.map(|t| t.to(node.id, pos, size));
        if let Some(t) = transition
            && let Some(o) = t.returning
            && let Some(f) = node_flight
            && let Some(pick) = a.selection
            && let Some(ids) = parts.filter(|ids| ids.contains(&pick))
        {
            returning = Some((o, ids, pick, f, t.moon_phase));
        }
        let node_view = expand(
            node_flight,
            Part::Sphere,
            link_hint(node_button, hint.clone()),
        );
        contents = contents.push(
            pin(node_view)
                .x(pos.x - size / 2. - 4.)
                .y(pos.y - size / 2. - 4.),
        );
        let placement = match &scene {
            Some(s) => s.captions.get(&index).map(|r| (r.x, r.y)),
            None => Some((
                pos.x - LABEL_WIDTH / 2.,
                pos.y + size / 2. + if count_badge.is_some() { 16. } else { 9. },
            )),
        };
        if let Some((x, y)) = placement {
            let opacity = alpha.clone();
            let name_button = button(caption)
                .padding(0)
                .style(move |theme, status| {
                    let mut st = style(theme, status);
                    st.text_color = st.text_color.scale_alpha(opacity.get());
                    st
                })
                .on_press(send(cmd));
            let plaque = link_hint(name_button, hint);
            contents = contents.push(
                pin(container(expand(node_flight, Part::Title, plaque)).center_x(LABEL_WIDTH))
                    .x(x)
                    .y(y),
            );
        }
        if let Some(badge) = count_badge {
            contents = contents.push(
                pin(expand(node_flight, Part::Label, badge))
                    .x(pos.x - LABEL_WIDTH / 2.)
                    .y(pos.y + size / 2. - if active { 2. } else { 1. }),
            );
        }
    }
    // Keep the motion widgets in stable slots when a caption moves or disappears.
    let mut moons = stack![Space::new().width(Fill).height(h)];
    if let (Some(s), Some(pick)) = (&scene, a.selection)
        && let Some(ids) = l.seasons(pick)
        && s.orbit.center.x > -160.
        && s.orbit.center.x < w + 160.
    {
        for moon in s.orbit.moons(c, ids, pick, flight, None) {
            moons = moons.push(moon);
        }
    }
    if let Some((orbit, ids, pick, f, phase)) = returning {
        for moon in orbit.moons(c, ids, pick, Some(f), Some(phase)) {
            moons = moons.push(moon);
        }
    }
    // Allow a caption to straddle the right edge of the viewport.
    let layer = |children| {
        container(children)
            .padding(iced::Padding {
                right: -LABEL_WIDTH,
                ..Default::default()
            })
            .width(Fill)
    };
    stack![
        Element::new(Field {
            detail: a.detail(),
            opening,
            timeline: transition.map(Transition::timeline),
            moving,
            links: Rc::new(Links {
                universe: u.key,
                rings_start,
                tracks: scene.map_or_else(Vec::new, |s| s.tracks),
                lines
            }),
            labels: label_opacity,
            selected_label: selected_opacity,
            animate,
            offset: l.offset,
            max: l.max
        }),
        layer(contents),
        layer(moons)
    ]
    .width(Fill)
    .height(h)
    .clip(transition.is_none())
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_during_expansion_returns_from_the_visible_pose() {
        let mut c = State::demo();
        let id = Uuid::from_u128(105);
        let u = &model::index(&c.data)[0];
        let size = Size::new(1280., 850.);
        c.atlas.selection = Some(id);
        c.atlas.overview = true;
        let l = Layout::new(&c, u, size.width);
        let mut first =
            Transition::capture(&c, &l, size, id, Some((Point::new(120., 164.), 48.)), false);
        first.start -= crate::ui::effects::atlas::EXPAND / 2;
        c.atlas.overview = false;
        c.atlas.expansion = Some(first);
        let detail = Layout::new(&c, u, size.width);
        let back = Transition::capture(&c, &detail, size, id, None, true);
        let node = detail.nodes[detail.focus.as_ref().unwrap().root];
        let orbit = orbit::Orbit::new(map_height(size.height), node.x, 0);
        let flight = c
            .atlas
            .expansion
            .as_ref()
            .unwrap()
            .to(node.id, orbit.center, orbit.size);
        let (shift, scale) = flight.frame(flight.fraction(back.start));
        let (start, diameter) = back.poses[&node.id];
        assert!((start.x - orbit.center.x - shift.x).abs() < 0.001);
        assert!((diameter + 8. - (orbit.size + 8.) * scale).abs() < 0.001);
        assert_eq!(back.returning.unwrap().center, start);
        assert!(back.moon_phase > 0. && back.moon_phase < 1.);
    }

    #[test]
    fn background_press_ignores_drag_return_and_changed_selection() {
        let id = Some(Uuid::from_u128(100));
        let origin = Point::new(20., 25.);
        let press = || Press {
            origin,
            offset: 40.,
            detail: id,
            moved: false,
        };
        assert_eq!(press().click(Point::new(21., 26.), id), id);
        assert!(press().click(origin, None).is_none());
        assert!(press().click(Point::new(20., 38.), id).is_none());
        let mut drag = press();
        assert_eq!(drag.pan(Point::new(40., 24.)), Some(20.));
        assert_eq!(drag.pan(origin), Some(40.));
        assert!(drag.click(origin, id).is_none());
    }

    #[test]
    fn one_sphere_per_series_keeps_season_targets_and_separate_films() {
        let mut c = State::demo();
        let [a, b, d] = [105, 100, 106].map(Uuid::from_u128);
        let u = &model::index(&c.data)[0];
        c.atlas.selection = Some(b);
        for order in [Order::Story, Order::Release, Order::Manual] {
            c.atlas.order = order;
            let l = Layout::new(&c, u, 900.);
            assert_eq!(l.nodes.len(), 1);
            assert!(l.edges.is_empty());
            for id in [a, b, d] {
                assert_eq!(l.seasons(id).unwrap(), u.ordered(&c.data, order));
            }
        }
        c.data.titles.get_mut(&a).unwrap().film = true;
        let l = Layout::new(&c, u, 900.);
        assert_eq!(l.nodes.len(), 2);
        assert!(l.seasons(a).is_none());
        assert_eq!(l.seasons(b).unwrap().len(), 2);
        assert_eq!(l.edges.len(), 1);
        c.atlas.folded.insert(u.chapters[0].id);
        let l = Layout::new(&c, u, 900.);
        assert_eq!(l.nodes.len(), 1);
        assert!(l.nodes[0].chapter && l.series.is_empty());
        c.atlas.folded.clear();
        c.atlas.hidden.extend(0..u.branches.len());
        assert!(Layout::new(&c, u, 900.).nodes.is_empty());
    }

    #[test]
    fn captions_keep_the_beginning_and_only_ellipsize_the_end() {
        let name = "Шан-Чи и легенда десяти колец";
        assert_eq!(caption("Сага — Путь", true), "Сага — Путь");
        assert!(caption(name, true).starts_with("Шан-Чи"));
        for one_line in [true, false] {
            let long = format!("{name} — {} 12", "Ш".repeat(50));
            let short = caption(&long, one_line);
            assert!(
                short.starts_with("Шан-Чи") && short.ends_with('…'),
                "{short}"
            );
            assert!(short.lines().count() <= if one_line { 1 } else { 2 });
            for line in short.lines() {
                assert!(font_width(line, 12., LABEL_FONT) <= TEXT_WIDTH);
            }
        }
    }

    #[test]
    fn parallel_nodes_fit_even_with_two_lines_and_year() {
        for height in [304., 317., 380., 460., 527., 820.] {
            for zoom in -1..=3 {
                for order in [Order::Story, Order::Release] {
                    let g = Geometry::new(height, zoom, order);
                    let radius = g.size(true).max(g.size(false)) / 2. + 4.;
                    for lane in 0..3 {
                        for sway in [-1., 1.] {
                            let node = Node {
                                id: Uuid::nil(),
                                x: 0.,
                                sway,
                                lane,
                                tint: None,
                                dim: false,
                                hub: true,
                                chapter: false,
                            };
                            let y = g.center(&node).y;
                            assert!(y - radius >= lane as f32 * g.step);
                            assert!(y + radius + 7. + g.caption <= (lane + 1) as f32 * g.step);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn wide_connections_only_render_visible_tiles_and_reuse_rasters() {
        let curves = |offset: f32| {
            let mut lines = Vec::new();
            connect(
                &mut lines,
                Point::new(-10_000. - offset, 150.),
                Point::new(20_000. - offset, 72.),
                Color::WHITE,
                true,
                900.,
            );
            lines
        };
        let lines = curves(0.);
        assert!((3..=4).contains(&lines.len()));
        assert!(lines[0].1.x <= 0.);
        let last = lines.last().unwrap().1;
        assert!(last.x + last.width >= 900.);
        let shifted = curves(2.);
        assert_eq!(lines[0].0.handle.id(), shifted[0].0.handle.id());
        assert_eq!(lines[0].1.x - 2., shifted[0].1.x);
    }
}
