//! A sphere is a view of many titles. Keep the identity and direction of each
//! chronology step, including steps that share both displayed endpoints.
use super::*;
use iced::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Step {
    from: Uuid,
    to: Uuid,
    src: usize,
    dst: usize,
}

pub(super) struct Plan {
    pub root: usize,
    steps: Vec<Step>,
    bridges: HashSet<(Uuid, Uuid, Uuid)>,
    slots: HashMap<usize, usize>,
}

// Clockwise around the series, starting at the lower left.
const SLOTS: [(f32, f32); 7] = [
    (-0.305, 0.76),
    (-0.379, 0.434),
    (-0.33, 0.14),
    (-0.132, 0.114),
    (0.225, 0.135),
    (0.375, 0.46),
    (0.312, 0.76),
];

impl Plan {
    pub(super) fn pose(
        &self,
        i: usize,
        node: &Node,
        g: &Geometry,
        h: f32,
        zoom: i8,
        orbit: orbit::Orbit,
    ) -> (Point, f32) {
        if i == self.root {
            (orbit.center, orbit.size)
        } else if let Some(&(_, y)) = self.slots.get(&i).and_then(|&s| SLOTS.get(s)) {
            let size = ((h * 0.14).clamp(36., 60.) * scale(zoom).min(1.15) * 0.5).floor() * 2.;
            let top = if y < 0.25 {
                size / 2. + g.caption + 8.
            } else {
                0.
            };
            (Point::new(node.x, (h * y).round().max(top)), size)
        } else {
            (g.center(node), g.size(node.hub))
        }
    }

    pub fn new(
        root: usize,
        ids: &[Uuid],
        indices: &HashMap<Uuid, usize>,
        u: &Universe,
        folded: &BTreeSet<Uuid>,
    ) -> Self {
        let mut steps = Vec::new();
        let mut known = HashSet::new();
        let mut bridges = HashSet::new();
        let mut neighbors = Vec::new();
        let ranks: HashMap<_, _> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        for ch in &u.chapters {
            if folded.contains(&ch.id) {
                continue;
            }
            // Only bridge consecutive triples in the same source chronology.
            // A shared special in another chapter must not imply a sequel.
            for trio in ch.ids.windows(3) {
                let (a, extra, b) = (trio[0], trio[1], trio[2]);
                if a != b
                    && ranks.contains_key(&a)
                    && ranks.contains_key(&b)
                    && indices.get(&extra).is_some_and(|&i| i != root)
                {
                    bridges.insert((a, extra, b));
                    bridges.insert((b, a, extra));
                }
            }
            for pair in ch.ids.windows(2) {
                let [from, to] = [pair[0], pair[1]];
                let (Some(&src), Some(&dst)) = (indices.get(&from), indices.get(&to)) else {
                    continue;
                };
                if src != root && dst != root || !known.insert((from, to)) {
                    continue;
                }
                steps.push(Step { from, to, src, dst });
                if src != dst {
                    let (other, index) = if src == root {
                        (dst, ranks[&from])
                    } else {
                        (src, ranks[&to])
                    };
                    // Spread the two sides of a season around its radial direction.
                    let reverse = index * 2 < ids.len() - 1;
                    neighbors.push((index, (src == root) ^ reverse, other));
                }
            }
        }
        neighbors.sort_unstable();
        let mut placed = HashSet::new();
        neighbors.retain(|&(_, _, n)| placed.insert(n));
        let mut slots = HashMap::new();
        let mut free = (0..SLOTS.len()).collect::<BTreeSet<_>>();
        for (rank, (i, _, n)) in neighbors.into_iter().enumerate() {
            let ideal = 6. * i as f32 / (ids.len() - 1) as f32;
            if let Some(best) = free.iter().copied().min_by(|a, b| {
                (*a as f32 - ideal)
                    .abs()
                    .total_cmp(&(*b as f32 - ideal).abs())
            }) {
                free.remove(&best);
                slots.insert(n, best);
            } else {
                slots.insert(n, rank);
            }
        }
        Self {
            root,
            steps,
            slots,
            bridges,
        }
    }
    pub fn arrange(&self, nodes: &mut [Node], width: f32, zoom: i8) -> (f32, f32) {
        // Fit the direct neighbors in one viewport. The rest of the universe
        // stays reachable on either side, in its original order.
        let span = span(width, zoom);
        let stride = 180. * scale(zoom).max(0.92);
        let left = (0..self.root)
            .filter(|n| !self.slots.contains_key(n))
            .count();
        let center = (left as f32 * stride + span / 2.).max(width / 2.);
        let mut before = 0;
        let mut after = self.slots.len().saturating_sub(SLOTS.len()).div_ceil(3);
        for (n, node) in nodes.iter_mut().enumerate() {
            node.x = if n == self.root {
                center
            } else if let Some(&slot) = self.slots.get(&n) {
                if let Some(&(dx, _)) = SLOTS.get(slot) {
                    // Keep both upper-left covers clear of the season buttons
                    // even with the inspector open at minimum window width.
                    let offset = (dx * span).round();
                    center
                        + match slot {
                            2 => offset.min(-205.),
                            3 => offset.min(-123.),
                            _ => offset,
                        }
                } else {
                    node.lane = (slot - SLOTS.len()) % 3;
                    center + span / 2. + stride * (0.5 + ((slot - SLOTS.len()) / 3) as f32)
                }
            } else if n < self.root {
                before += 1;
                center - span / 2. - stride * ((left - before) as f32 + 0.5)
            } else {
                after += 1;
                center + span / 2. + stride * (after as f32 - 0.5)
            };
        }
        (
            center,
            center + (span / 2. + stride * after as f32).max(width / 2.),
        )
    }

    pub fn neighbor(&self, n: usize, pick: Uuid) -> Option<Uuid> {
        self.steps.iter().find_map(|s| {
            if s.src == n && s.to == pick {
                Some(s.from)
            } else if s.dst == n && s.from == pick {
                Some(s.to)
            } else {
                None
            }
        })
    }
    pub fn representative(&self, n: usize) -> Option<Uuid> {
        self.steps.iter().find_map(|s| {
            if s.src == n {
                Some(s.from)
            } else if s.dst == n {
                Some(s.to)
            } else {
                None
            }
        })
    }

    pub fn route(&self, c: &State, pick: Uuid) -> String {
        let label = |id: Uuid| {
            if (id == pick
                || self.steps.iter().any(|s| {
                    s.src == self.root && s.from == id || s.dst == self.root && s.to == id
                }))
                && let Some(label) = c.atlas_season(id)
            {
                format!("Сезон {}", label.chip())
            } else {
                let title = &c.data.titles[&id];
                view::short(&title.name, 19)
            }
        };
        let mut labels = vec![];
        if let Some(s) = self.steps.iter().find(|s| s.to == pick) {
            if let Some(prev) = self.steps.iter().find(|other| {
                other.to == s.from && self.bridges.contains(&(pick, other.from, s.from))
            }) {
                labels.push(label(prev.from));
            }
            labels.push(label(s.from));
        }
        labels.push(label(pick));
        if let Some(s) = self.steps.iter().find(|s| s.from == pick) {
            labels.push(label(s.to));
            if let Some(next) = self.steps.iter().find(|other| {
                other.from == s.to && self.bridges.contains(&(pick, other.from, other.to))
            }) {
                labels.push(label(next.to));
            }
        }
        labels.join(" → ")
    }
}

fn span(width: f32, zoom: i8) -> f32 {
    (width.min(1220.) * scale(zoom)).max(600.)
}

#[derive(Clone, Copy)]
pub(super) struct Curve(pub(super) [Point; 4]);
impl Curve {
    fn between_moons(start: Point, end: Point, center: Point) -> Self {
        let a = start - center;
        let b = end - center;
        // Long chords across the dial would disappear behind the cover.
        // Use the outer tangent at each moon, including a two-season arc.
        let cross = a.x * b.y - a.y * b.x;
        let angle = cross.atan2(a.x * b.x + a.y * b.y);
        let tangent =
            |v: iced::Vector| iced::Vector::new(-v.y, v.x) * ((angle / 4.).tan() * 4. / 3.);
        Self([start, start + tangent(a), end - tangent(b), end])
    }
    fn at(self, t: f32) -> Point {
        let [a, b, c, d] = self.0;
        let u = 1. - t;
        let xy =
            |a, b, c, d| a * u * u * u + 3. * b * t * u * u + 3. * c * t * t * u + d * t * t * t;
        Point::new(xy(a.x, b.x, c.x, d.x), xy(a.y, b.y, c.y, d.y))
    }
    // A cubic stays inside its control hull. Subdivide ambiguous bounds
    // rather than sampling a few points that could miss a corner of a label.
    pub(super) fn crosses(self, rect: Rectangle, depth: u8) -> bool {
        let [a, b, c, d] = self.0;
        if self.0.iter().all(|p| p.x < rect.x)
            || self.0.iter().all(|p| p.x > rect.x + rect.width)
            || self.0.iter().all(|p| p.y < rect.y)
            || self.0.iter().all(|p| p.y > rect.y + rect.height)
        {
            return false;
        }
        if depth == 0 || rect.contains(a) || rect.contains(d) {
            return true;
        }
        let mid = |p: Point, q: Point| p + (q - p) * 0.5;
        let (ab, bc, cd) = (mid(a, b), mid(b, c), mid(c, d));
        let (e, f) = (mid(ab, bc), mid(bc, cd));
        let m = mid(e, f);
        Self([a, ab, e, m]).crosses(rect, depth - 1) || Self([m, f, cd, d]).crosses(rect, depth - 1)
    }

    pub(super) fn path(
        curves: &[Self],
        active: bool,
        arrow: Option<(usize, f32)>,
    ) -> (Svg, Rectangle) {
        use std::fmt::Write;
        let points = || curves.iter().flat_map(|curve| curve.0);
        let x = points().map(|p| p.x).fold(f32::INFINITY, f32::min) - 8.;
        let y = points().map(|p| p.y).fold(f32::INFINITY, f32::min) - 8.;
        let w = (points().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max) - x + 8.).ceil();
        let h = (points().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max) - y + 8.).ceil();
        let pt = |p: Point| format!("{:.1} {:.1}", p.x - x, p.y - y);
        let mut path = format!("M{}", pt(curves[0].0[0]));
        for Self([_, b, c, d]) in curves {
            write!(path, " C{} {} {}", pt(*b), pt(*c), pt(*d)).unwrap();
        }
        let body = if active {
            let mut body = format!(
                "<path d='{path}' stroke-width='9' opacity='.15'/><path d='{path}' stroke-width='2'/>"
            );
            if let Some((index, t)) = arrow
                && let Some(piece) = curves.get(index)
            {
                let tip = piece.at(t);
                let v = piece.at(t + 0.01) - piece.at(t - 0.01);
                let angle = v.y.atan2(v.x).to_degrees();
                write!(body,"<path d='M-5 -4 L0 0 -5 4' transform='translate({}) rotate({angle:.1})' stroke-width='2'/>",pt(tip)).unwrap();
            }
            body
        } else {
            format!("<path d='{path}' stroke-width='1.35' stroke-dasharray='3 6'/>")
        };
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}' fill='none' stroke='white' stroke-linecap='round' stroke-linejoin='round'>{body}</svg>"
        );
        (
            Svg::new(Handle::from_memory(svg.into_bytes())),
            Rectangle {
                x,
                y,
                width: w,
                height: h,
            },
        )
    }
}

pub(super) struct Track {
    step: Step,
    live: bool,
    ink: Color,
    pieces: Vec<(Svg, Svg, Rectangle)>,
}

impl Curve {
    fn visible(self, width: f32, pieces: &mut Vec<(Svg, Svg, Rectangle)>) {
        self.visit(width, Some(0.52), &mut |curve, mark| {
            let (lit, area) = Self::path(&[curve], true, mark.map(|t| (0, t)));
            pieces.push((Self::path(&[curve], false, None).0, lit, area));
        })
    }

    pub(super) fn visit(
        self,
        width: f32,
        mark: Option<f32>,
        emit: &mut impl FnMut(Self, Option<f32>),
    ) {
        let lo = self.0.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
        let hi = self.0.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
        if hi < -8. || lo > width + 8. {
            return;
        }
        if hi - lo > 900. {
            let [a, b, c, d] = self.0;
            let mid = self.at(0.5);
            let ab = a + (b - a) * 0.5;
            let cd = c + (d - c) * 0.5;
            let bc = b + (c - b) * 0.5;
            Self([a, ab, ab + (bc - ab) * 0.5, mid]).visit(
                width,
                mark.filter(|&t| t < 0.5).map(|t| 2. * t),
                emit,
            );
            Self([mid, cd + (bc - cd) * 0.5, cd, d]).visit(
                width,
                mark.filter(|&t| t >= 0.5).map(|t| 2. * t - 1.),
                emit,
            );
        } else {
            emit(self, mark);
        }
    }
}

// Retain only fades for the currently visible connections. Interruption
// reverses the same animation, without queuing another timer.
#[derive(Default)]
pub(super) struct Motion {
    fades: HashMap<Step, iced::Animation<bool>>,
    now: Option<Instant>,
}
impl Motion {
    pub fn tick(&mut self, tracks: &[Track], now: Instant, animate: bool) -> bool {
        self.now = Some(now);
        if !animate || tracks.is_empty() {
            self.fades.clear();
            return false;
        }
        let mut moving = false;
        for t in tracks {
            let a = self.fades.entry(t.step).or_insert_with(|| {
                iced::Animation::new(t.live).duration(Duration::from_millis(280))
            });
            a.go_mut(t.live, now);
            moving |= a.is_animating(now);
        }
        if self.fades.len() > tracks.len() {
            let visible: HashSet<_> = tracks.iter().map(|t| t.step).collect();
            self.fades.retain(|key, _| visible.contains(key));
        }
        moving
    }
    pub fn draw(&self, tracks: &[Track], r: &mut iced::Renderer, b: Rectangle, strength: f32) {
        for bright in [false, true] {
            for t in tracks {
                let k = self
                    .now
                    .zip(self.fades.get(&t.step))
                    .map_or(if t.live { 1. } else { 0. }, |(now, a)| {
                        a.interpolate(0., 1., now)
                    });
                let visible = if bright { k } else { (1. - k) * 0.47 };
                if visible < 0.005 {
                    continue;
                }
                let opacity = strength * visible;
                for (dashed, solid, area) in &t.pieces {
                    let rect = *area + iced::Vector::new(b.x, b.y);
                    let svg = if bright {
                        solid.clone().color(t.ink)
                    } else {
                        dashed.clone().color(Color::from_rgb8(126, 139, 166))
                    };
                    r.draw_svg(svg.opacity(opacity), rect, rect);
                }
            }
        }
    }
}

pub(super) struct Scene {
    pub orbit: orbit::Orbit,
    pub positions: Vec<Point>,
    pub sizes: Vec<f32>,
    pub tracks: Vec<Track>,
    pub captions: HashMap<usize, Rectangle>,
}

fn square(p: Point, r: f32) -> Rectangle {
    Rectangle {
        x: p.x - r,
        y: p.y - r,
        width: r * 2.,
        height: r * 2.,
    }
}

impl Scene {
    pub fn new(plan: &Plan, l: &Layout, shell: &Shell, g: &Geometry, h: f32) -> Self {
        let c = &shell.cinema;
        let a = &c.atlas;
        let w = shell.size.width;
        let root = plan.root;
        let ids = &l.series[&l.nodes[root].id];
        let pick = a.selection.unwrap_or(ids[0]);
        let orbit = orbit::Orbit::new(h, l.nodes[root].x, a.zoom);
        let chips = season_chips(c, ids, pick, 5);
        let mut occupied = Vec::new();
        let mut positions = Vec::new();
        let mut sizes = Vec::new();
        for (i, node) in l.nodes.iter().enumerate() {
            let (p, size) = plan.pose(i, node, g, h, a.zoom, orbit);
            positions.push(p);
            sizes.push(size);
            if p.x > -200. && p.x < w + 200. {
                occupied.push(square(p, size / 2. + 6.));
                if l.series.contains_key(&node.id) {
                    occupied.push(Rectangle {
                        x: p.x - 40.,
                        y: p.y + size / 2. - 3.,
                        width: 80.,
                        height: 18.,
                    });
                }
            }
        }
        let mut ports: HashMap<_, _> = ids
            .iter()
            .enumerate()
            .map(|(i, &id)| (id, orbit.rim(i, ids.len())))
            .collect();
        if !a.all_links && chips.len() > 1 {
            for (i, &(id, _)) in chips.iter().enumerate() {
                let point = orbit.point(i, chips.len());
                ports.insert(id, point);
                occupied.push(square(point, 19.));
            }
        }
        let port = |i: usize, id: Uuid| {
            if i == root {
                ports.get(&id).copied()
            } else {
                Some(positions[i])
            }
        };
        let mut tracks = vec![];
        let mut curves = vec![];
        for &step in &plan.steps {
            let (Some(start), Some(end)) = (port(step.src, step.from), port(step.dst, step.to))
            else {
                continue;
            };
            let internal = step.src == step.dst;
            if internal
                && (a.all_links
                    || !chips
                        .iter()
                        .any(|(id, _)| *id == step.from || *id == step.to))
            {
                continue;
            }
            // A distant extra can share the central sphere with hundreds of
            // others. Keep the selected path, and page the rest with their covers.
            if !internal && step.from != pick && step.to != pick {
                let neighbor = if step.src == root { end } else { start };
                if !(-200. ..=w + 200.).contains(&neighbor.x) {
                    continue;
                }
            }
            let d = end - start;
            let curve = if internal {
                Curve::between_moons(start, end, orbit.center)
            } else {
                let control = iced::Vector::new(d.x * 0.43, d.y * 0.09);
                Curve([start, start + control, end - control, end])
            };
            let mut pieces = vec![];
            curve.visible(w, &mut pieces);
            if pieces.is_empty() {
                continue;
            }
            let incoming = if internal {
                step.to == pick
            } else {
                step.dst == root
            };
            let ink = if incoming {
                color(2, shell.light_theme)
            } else {
                tokens::accent(shell.light_theme)
            };
            let live = a.all_links
                || step.from == pick
                || step.to == pick
                || plan.bridges.contains(&(pick, step.from, step.to));
            tracks.push(Track {
                step,
                live,
                ink,
                pieces,
            });
            curves.push(curve);
        }
        let mut captions = HashMap::new();
        // Reserve space for every season path, including the ones fading out.
        // Keep priorities independent of the current selection and scroll offset.
        for i in std::iter::once(root).chain((0..l.nodes.len()).filter(|i| *i != root)) {
            let p = positions[i];
            if p.x < -200. || p.x > w + 200. {
                continue;
            }
            let badge = l.series.contains_key(&l.nodes[i].id);
            if let Some(rect) = place_caption(
                p,
                sizes[i] / 2.,
                badge,
                g.caption - 5.,
                Size::new(w, h),
                &occupied,
                &curves,
            ) {
                occupied.push(rect);
                captions.insert(i, rect);
            }
        }
        Self {
            orbit,
            positions,
            sizes,
            tracks,
            captions,
        }
    }
}

fn place_caption(
    p: Point,
    r: f32,
    badge: bool,
    height: f32,
    viewport: Size,
    occupied: &[Rectangle],
    curves: &[Curve],
) -> Option<Rectangle> {
    let bottom = p.y + r + if badge { 19. } else { 10. };
    let top = p.y - r - height - 10.;
    let side = LABEL_WIDTH / 2. + r + 12.;
    let middle = p.y - height / 2.;
    [
        (0., bottom),
        (0., bottom + 7.),
        (0., top),
        (-38., bottom),
        (38., bottom),
        (-38., top),
        (38., top),
        (-side, middle),
        (side, middle),
        (-side, top + height / 2.),
        (side, top + height / 2.),
    ]
    .into_iter()
    .map(|(dx, y)| Rectangle {
        x: p.x + dx - LABEL_WIDTH / 2.,
        y,
        width: LABEL_WIDTH,
        height,
    })
    .find(|rect| {
        rect.y >= 2.
            && rect.y + rect.height <= viewport.height - 2.
            && rect.x >= 3.
            && rect.x + rect.width <= viewport.width - 3.
            && !occupied
                .iter()
                .any(|other| other.intersects(&rect.expand(2.)))
            && !curves.iter().any(|curve| curve.crosses(rect.expand(8.), 8))
    })
}

impl Scene {
    pub fn tint(&self, i: usize) -> Option<Color> {
        self.tracks
            .iter()
            .find(|t| t.live && (t.step.src == i || t.step.dst == i))
            .map(|t| t.ink)
    }
}

impl Plan {
    pub fn caption(&self, c: &State, target: Uuid) -> Option<String> {
        let before = self
            .steps
            .iter()
            .find(|s| s.from == target)
            .and_then(|s| c.atlas_season(s.to));
        let after = self
            .steps
            .iter()
            .find(|s| s.to == target)
            .and_then(|s| c.atlas_season(s.from));
        match (after, before) {
            (Some(a), Some(b)) => Some(format!("{} → {}", a.chip(), b.chip())),
            (None, Some(b)) => Some(format!("До {}", b.chip())),
            (Some(a), None) => Some(format!("После {}", a.chip())),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_neighbors_clear_the_season_buttons_in_a_narrow_window() {
        let plan = Plan {
            root: 0,
            steps: vec![],
            bridges: HashSet::new(),
            slots: (0..SLOTS.len()).map(|i| (i + 1, i)).collect(),
        };
        let mut nodes = [Node {
            id: Uuid::nil(),
            x: 0.,
            sway: 0.,
            lane: 0,
            tint: None,
            dim: false,
            hub: false,
            chapter: false,
        }; SLOTS.len() + 1];
        for zoom in -1..=3 {
            let (x, _) = plan.arrange(&mut nodes, Inspector::available_width(900.), zoom);
            for h in [map_height(640.), 444., 520., 740.] {
                let orbit = orbit::Orbit::new(h, x, zoom);
                for order in [Order::Release, Order::Story] {
                    let g = Geometry::new(h, zoom, order);
                    let mut covers = Vec::new();
                    for (i, node) in nodes.iter().enumerate().skip(1) {
                        let (p, size) = plan.pose(i, node, &g, h, zoom, orbit);
                        let cover = square(p, size / 2. + 2.);
                        for count in 2..=5 {
                            for m in 0..count {
                                assert!(
                                    cover
                                        .intersection(&square(orbit.point(m, count), 17.))
                                        .is_none(),
                                    "slot {i}, {h}, {zoom}, {count}, {m}"
                                );
                            }
                        }
                        assert!(
                            covers
                                .iter()
                                .all(|other| cover.intersection(other).is_none())
                        );
                        covers.push(cover);
                    }
                }
            }
        }
    }

    #[test]
    fn adjacent_seasons_follow_the_orbit_outside_the_poster() {
        for h in [304., 519.] {
            let o = orbit::Orbit::new(h, 450., 0);
            for count in 2..=5 {
                for i in 1..count {
                    let c =
                        Curve::between_moons(o.point(i - 1, count), o.point(i, count), o.center);
                    for j in 0..=40 {
                        assert!(c.at(j as f32 / 40.).distance(o.center) > o.size / 2. + 12.);
                    }
                }
            }
        }
    }

    #[test]
    fn move_a_plaque_away_from_the_entire_lit_stroke() {
        let p = Point::new(250., 120.);
        let path = Curve([
            Point::new(30., 80.),
            Point::new(160., 70.),
            Point::new(310., 290.),
            Point::new(460., 290.),
        ]);
        let usual = place_caption(p, 30., false, 30., Size::new(500., 400.), &[], &[]).unwrap();
        assert!(path.crosses(usual, 8));
        let clear = place_caption(p, 30., false, 30., Size::new(500., 400.), &[], &[path]).unwrap();
        assert_ne!(usual, clear);
        assert!(!path.crosses(clear.expand(8.), 8));
        let full = Rectangle {
            x: 0.,
            y: 0.,
            width: 500.,
            height: 400.,
        };
        assert!(
            place_caption(p, 30., false, 30., Size::new(500., 400.), &[full], &[path]).is_none()
        );
    }

    #[test]
    fn a_shared_sphere_labels_only_the_season_on_its_cover() {
        let c = State::demo();
        let [a, b, x, y] = [105, 100, 101, 102].map(Uuid::from_u128);
        let plan = Plan {
            root: 0,
            bridges: HashSet::new(),
            slots: HashMap::new(),
            steps: vec![
                Step {
                    from: a,
                    to: x,
                    src: 0,
                    dst: 1,
                },
                Step {
                    from: x,
                    to: b,
                    src: 1,
                    dst: 0,
                },
                Step {
                    from: b,
                    to: y,
                    src: 0,
                    dst: 1,
                },
            ],
        };
        let first = c.atlas_season(a).unwrap().chip();
        let second = c.atlas_season(b).unwrap().chip();
        assert_eq!(plan.caption(&c, x), Some(format!("{first} → {second}")));
        assert_eq!(plan.caption(&c, y), Some(format!("После {second}")));
    }

    #[test]
    fn a_special_between_two_seasons_retains_both_directions() {
        let mut shell = Shell::with_demo(true);
        shell.size = Size::new(1000., 700.);
        let [first, special, last] = [105, 100, 106].map(Uuid::from_u128);
        shell.cinema.data.titles.get_mut(&special).unwrap().film = true;
        let u = &model::index(&shell.cinema.data)[0];
        let mut previous = None;
        for pick in [first, last] {
            shell.cinema.atlas.selection = Some(pick);
            let l = Layout::new(&shell.cinema, u, shell.size.width);
            let f = l.focus.as_ref().unwrap();
            assert_eq!(f.steps.len(), 2);
            let n = l.nodes.iter().position(|n| n.id == special).unwrap();
            assert_eq!(f.neighbor(n, pick), Some(special));
            let s = Scene::new(f, &l, &shell, &Geometry::new(400., 0, Order::Story), 400.);
            let live = s
                .tracks
                .iter()
                .filter(|t| t.live)
                .map(|t| (t.step.from, t.step.to))
                .collect::<Vec<_>>();
            assert_eq!(live, [(first, special), (special, last)]);
            assert_eq!(
                f.route(&shell.cinema, pick),
                format!(
                    "Сезон {} → {} → Сезон {}",
                    shell.cinema.atlas_season(first).unwrap().chip(),
                    view::short(&shell.cinema.data.titles[&special].name, 19),
                    shell.cinema.atlas_season(last).unwrap().chip()
                )
            );
            let pos = (s.positions, s.captions);
            if let Some(prev) = previous.replace(pos.clone()) {
                assert_eq!(prev, pos);
            }
        }
    }

    #[test]
    fn fast_switches_finish_without_an_idle_redraw_loop() {
        let mut motion = Motion::default();
        let mut tracks = [Track {
            step: Step {
                from: Uuid::nil(),
                to: Uuid::from_u128(2),
                src: 0,
                dst: 1,
            },
            live: false,
            ink: Color::WHITE,
            pieces: vec![],
        }];
        let t = Instant::now();
        assert!(!motion.tick(&tracks, t, true));
        tracks[0].live = true;
        assert!(motion.tick(&tracks, t + Duration::from_millis(10), true));
        tracks[0].live = false;
        motion.tick(&tracks, t + Duration::from_millis(120), true);
        assert!(!motion.tick(&tracks, t + Duration::from_secs(1), true));
        tracks[0].live = true;
        assert!(!motion.tick(&tracks, t + Duration::from_secs(2), false));
        assert!(motion.fades.is_empty());
    }
}
