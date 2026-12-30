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
    pub fn new(
        root: usize,
        ids: &[Uuid],
        indices: &HashMap<Uuid, usize>,
        u: &Universe,
        folded: &BTreeSet<Uuid>,
    ) -> Self {
        let mut steps = Vec::new();
        let mut known = HashSet::new();
        let mut neighbors = Vec::new();
        let ranks: HashMap<_, _> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        for ch in &u.chapters {
            if folded.contains(&ch.id) {
                continue;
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
        Self { root, steps, slots }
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
                    center + (dx * span).round()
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

    pub fn route(&self, c: &State, pick: Uuid, universe: &str) -> String {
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
                short_title(&title.name, universe)
            }
        };
        let mut labels = vec![];
        if let Some(s) = self.steps.iter().find(|s| s.to == pick) {
            labels.push(label(s.from));
        }
        labels.push(label(pick));
        if let Some(s) = self.steps.iter().find(|s| s.from == pick) {
            labels.push(label(s.to));
        }
        labels.join(" → ")
    }
}

// Keep a differentiating subtitle instead of repeating the franchise name
// on every special. The tooltip still exposes the complete title.
pub(super) fn short_title(name: &str, universe: &str) -> String {
    let suffix = name
        .strip_prefix(universe)
        .unwrap_or(name)
        .trim_start_matches([' ', ':', '—', '-', '.']);
    let tail = if suffix.is_empty() { name } else { suffix };
    let mut segments = tail.split(" — ");
    let first = segments.next().unwrap_or(tail);
    let last = segments.last().unwrap_or(first);
    let detail = last.split_once(". ").map_or(last, |(_, s)| s);
    let generic = matches!(
        detail
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_lowercase()
            .as_str(),
        "сезон"
            | "том"
            | "часть"
            | "фильм"
            | "сериал"
            | "эпизод"
            | "season"
            | "part"
            | "volume"
            | "movie"
    );
    let choice = if first != last && !generic && (4..=18).contains(&detail.chars().count()) {
        detail
    } else {
        first
    };
    let mut chars = choice.chars();
    let value = if let Some(ch) = chars.next() {
        format!("{}{}", ch.to_uppercase(), chars.as_str())
    } else {
        choice.to_owned()
    };
    view::short(&value, 19)
}

fn span(width: f32, zoom: i8) -> f32 {
    (width.min(1220.) * scale(zoom)).max(900.)
}

#[derive(Clone, Copy)]
struct Curve([Point; 4]);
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
    fn crosses(self, rect: Rectangle, depth: u8) -> bool {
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

    fn svg(self, active: bool) -> (Svg, Rectangle) {
        let [a, b, c, d] = self.0;
        let x = self.0.iter().map(|p| p.x).fold(f32::INFINITY, f32::min) - 8.;
        let y = self.0.iter().map(|p| p.y).fold(f32::INFINITY, f32::min) - 8.;
        let w = (self.0.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max) - x + 8.).round();
        let h = (self.0.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max) - y + 8.).round();
        let pt = |p: Point| format!("{:.1} {:.1}", p.x - x, p.y - y);
        let path = format!("M{} C{} {} {}", pt(a), pt(b), pt(c), pt(d));
        let body = if active {
            let tip = self.at(0.52);
            let v = tip - self.at(0.50);
            let angle = v.y.atan2(v.x).to_degrees();
            format!(
                "<path d='{path}' stroke-width='9' opacity='.15'/><path d='{path}' stroke-width='2'/><path d='M-5 -4 L0 0 -5 4' transform='translate({}) rotate({angle:.1})' stroke-width='2'/>",
                pt(tip)
            )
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
            Self([a, ab, ab + (bc - ab) * 0.5, mid]).visible(width, pieces);
            Self([mid, cd + (bc - cd) * 0.5, cd, d]).visible(width, pieces);
        } else {
            let (lit, area) = self.svg(true);
            pieces.push((self.svg(false).0, lit, area));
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
    pub fn draw(&self, tracks: &[Track], r: &mut iced::Renderer, b: Rectangle) {
        for bright in [false, true] {
            for t in tracks {
                let k = self
                    .now
                    .zip(self.fades.get(&t.step))
                    .map_or(if t.live { 1. } else { 0. }, |(now, a)| {
                        a.interpolate(0., 1., now)
                    });
                let opacity = if bright { k } else { (1. - k) * 0.47 };
                if opacity < 0.005 {
                    continue;
                }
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
            let (p, size) = if i == root {
                (orbit.center, orbit.size)
            } else if let Some(&(_, y)) = plan.slots.get(&i).and_then(|&s| SLOTS.get(s)) {
                let size =
                    ((h * 0.14).clamp(36., 60.) * scale(a.zoom).min(1.15) * 0.5).floor() * 2.;
                let top = if y < 0.25 {
                    size / 2. + g.caption + 8.
                } else {
                    0.
                };
                (Point::new(node.x, (h * y).round().max(top)), size)
            } else {
                (g.center(node), g.size(node.hub))
            };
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
            let live = a.all_links || step.from == pick || step.to == pick;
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
    fn a_caption_keeps_the_distinctive_title() {
        assert_eq!(short_title("Сага: Путь — сезон 3", "Сага"), "Путь");
        assert_eq!(short_title("Сага: Путь — Фильм", "Сага"), "Путь");
        assert_eq!(
            short_title("Сага: Путь — Эпизод 0. Отражение", "Сага"),
            "Отражение"
        );
        assert_eq!(
            short_title("Сага — Ответвление — бонусы С2", "Сага"),
            "Бонусы С2"
        );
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
            assert_eq!(
                live,
                [if pick == first {
                    (first, special)
                } else {
                    (special, last)
                }]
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
