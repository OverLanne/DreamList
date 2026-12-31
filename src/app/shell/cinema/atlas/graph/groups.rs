//! Grouped story overview. Coordinates stay independent of the viewport pan.
use super::*;
use focus::Curve;

#[derive(Clone, Copy, Default)]
struct Slot {
    y: f32,
    group: usize,
    major: bool,
    paired: bool,
}

pub(super) struct Groups {
    slots: Vec<Slot>,
    pub center: usize,
}

// Two unequal wavelengths give a repeatable path without alternating
// between two fixed rows. Leave room for a badge at minimum window height.
fn free_height(index: usize, branch: usize) -> f32 {
    let t = index as f32;
    let phase = branch as f32 * 0.91;
    0.5 + 0.221 * (t * 1.34 + phase).sin() + 0.067 * (t * 0.73 - phase).cos()
}

impl Groups {
    pub fn arrange(
        nodes: &mut [Node],
        u: &Universe,
        indices: &HashMap<Uuid, usize>,
        collapsed: &HashMap<Uuid, usize>,
        ends: &mut HashMap<Uuid, usize>,
        width: f32,
        zoom: i8,
    ) -> Option<Self> {
        // Shared titles stay with their native work. Extra appearances
        // still participate in the original chronological edges.
        let mut owner = vec![None; nodes.len()];
        for ch in &u.chapters {
            if collapsed.contains_key(&ch.id) {
                continue;
            }
            for id in ch.works.iter().flat_map(|work| &work.2) {
                if let Some(&n) = indices.get(id) {
                    owner[n] = Some(ch.id);
                }
            }
        }
        let mut seen = vec![false; nodes.len()];
        let mut groups = Vec::new();
        let mut anchors = Vec::new();
        for ch in &u.chapters {
            let mut members = Vec::new();
            if let Some(&n) = collapsed.get(&ch.id) {
                members.push(n);
                seen[n] = true;
            } else if ends.contains_key(&ch.id) {
                let mut frequency = HashMap::new();
                for id in &ch.ids {
                    if let Some(&n) = indices.get(id) {
                        if owner[n].is_some_and(|key| key != ch.id) {
                            continue;
                        }
                        *frequency.entry(n).or_insert(0usize) += 1;
                        if !seen[n] {
                            seen[n] = true;
                            members.push(n);
                        }
                    }
                }
                // Anchor a crossover at the series, even if a special comes first.
                if let Some((pos, _)) = members
                    .iter()
                    .enumerate()
                    .take(2)
                    .max_by_key(|(i, n)| (frequency[*n], std::cmp::Reverse(*i)))
                {
                    members[..=pos].rotate_right(1);
                }
            }
            if let Some(&root) = members.first() {
                anchors.push((ch, root));
                groups.push(members);
            }
        }
        if groups.is_empty() || seen.contains(&false) {
            return None;
        }
        // In a single series, the specials between two seasons form a small
        // satellite group. Do not turn unrelated linear film series into hubs.
        if let &[(chapter, root)] = anchors.as_slice() {
            let mut runs = Vec::new();
            let mut current = Vec::new();
            let mut visited = HashSet::new();
            for id in &chapter.ids {
                if let Some(&n) = indices.get(id) {
                    if n == root {
                        if !current.is_empty() {
                            runs.push(std::mem::take(&mut current));
                        }
                    } else if visited.insert(n) {
                        current.push(n);
                    }
                }
            }
            if !current.is_empty() {
                runs.push(current);
            }
            if runs.len() < 2 || visited.len() + 1 != nodes.len() {
                return None;
            }
            groups[0].truncate(1);
            groups.extend(runs);
        }
        // Commit crossover endpoints only when this layout actually applies.
        ends.extend(anchors.into_iter().map(|(ch, root)| (ch.id, root)));
        // The index orders chapters by degree. Keep the central spine short;
        // a longer main chronology continues in its own pair of rows.
        let mut slots = vec![Slot::default(); nodes.len()];
        let center = groups[0][0];
        let spine = groups[0].len().min(3);
        for (i, &n) in groups[0][..spine].iter().enumerate() {
            nodes[n].x = 0.;
            slots[n] = Slot {
                y: match spine {
                    1 => 0.5,
                    2 => [0.39, 0.705][i],
                    _ => [0.49, 0.155, 0.835][i],
                },
                group: 0,
                major: i == 0,
                paired: false,
            };
        }
        let scale = scale(zoom);
        let gap = (width.clamp(900., 1350.) * 0.178 * scale).max(LABEL_WIDTH + 23.);
        let mut reach = [gap * 1.11; 4];
        let mut arms = Vec::new();
        for (k, members) in groups
            .iter()
            .enumerate()
            .map(|(k, v)| (k, if k == 0 { &v[spine..] } else { v.as_slice() }))
        {
            if members.is_empty() {
                continue;
            }
            // Fill four quadrants before extending the shortest arm.
            let arm = (0..4)
                .min_by(|&i, &j| reach[i].total_cmp(&reach[j]))
                .unwrap();
            arms.push((arm, k, members));
            reach[arm] += gap * ((members.len() / 2) as f32 + 1.27);
        }
        // Plan both halves before placing anything. Past the last opposing
        // cluster the branch can use the whole height, even after a long pan.
        let opposite_end = reach.map(|end| end - gap * 1.27);
        reach.fill(gap * 1.11);
        for (arm, k, members) in arms {
            let side = if arm % 2 == 0 { -1. } else { 1. };
            let base = if arm < 2 { 0.25 } else { 0.75 };
            let mut x = reach[arm];
            let mut j = 0;
            while j < members.len() {
                // Keep compact clusters intact, spread only longer sequences.
                let free = members.len() > 3 && x - opposite_end[arm ^ 2] >= LABEL_WIDTH + 16.;
                let pair = !free && j > 0 && j + 1 < members.len();
                let phase = j as f32 * 1.61 + (k + arm) as f32 * 0.91;
                for lane in 0..=usize::from(pair) {
                    let n = members[j + lane];
                    let y = if free {
                        free_height(j, k + arm)
                    } else if pair {
                        base + if lane == 0 { -0.125 } else { 0.125 }
                    } else {
                        base + if arm < 2 { -0.018 } else { 0.018 }
                    };
                    let stagger = if pair {
                        (lane as f32 - 0.5) * gap * 0.08
                    } else {
                        0.
                    };
                    nodes[n].x = side * (x + stagger).round();
                    slots[n] = Slot {
                        y,
                        group: k,
                        major: j + lane == 0 && k != 0,
                        paired: pair,
                    };
                }
                j += 1 + usize::from(pair);
                if j < members.len() {
                    x += if free {
                        (gap * (0.88 + 0.1 * phase.cos())).max(LABEL_WIDTH + 18.)
                    } else {
                        gap
                    };
                }
            }
            reach[arm] = x + gap * 1.27;
        }
        let left = nodes.iter().map(|n| -n.x).fold(0., f32::max) + 111.;
        for node in nodes {
            node.x += left;
        }
        Some(Self { slots, center })
    }

    pub fn scene(
        &self,
        nodes: &[Node],
        h: f32,
        zoom: i8,
        pick: Option<Uuid>,
        series: &HashMap<Uuid, Vec<Uuid>>,
    ) -> Scene {
        let mut positions = Vec::with_capacity(nodes.len());
        let mut sizes = Vec::with_capacity(nodes.len());
        let mut bounds = Vec::with_capacity(nodes.len());
        let compact = h < 458.;
        let caption = if compact { 16. } else { 30. };
        let mut selected = None;
        for (i, node) in nodes.iter().enumerate() {
            let slot = self.slots[i];
            let active = pick.is_some_and(|id| {
                node.id == id
                    || series
                        .get(&node.id)
                        .is_some_and(|parts| parts.contains(&id))
            });
            if active {
                selected = Some(slot.group)
            }
            let major = active || slot.major;
            let ideal = if i == self.center {
                86.
            } else if major {
                67.
            } else {
                50.
            };
            let room = if slot.paired {
                h * 0.25
            } else if slot.group == 0 {
                h * 0.30
            } else {
                h * 0.4
            };
            let size = ((ideal * scale(zoom).min(1.2))
                .min(room - caption - 31.)
                .max(28.)
                / 2.)
                .floor()
                * 2.;
            let y = (h * slot.y - (caption + 10.) * 0.5).round();
            let p = Point::new(node.x, y);
            positions.push(p);
            sizes.push(size);
            bounds.push(Rectangle {
                x: p.x - LABEL_WIDTH / 2.,
                y: p.y - size / 2. - 12.,
                width: LABEL_WIDTH,
                height: size + caption + 31.,
            });
        }
        Scene {
            positions,
            sizes,
            bounds,
            compact,
            selected,
        }
    }
}

pub(super) struct Scene {
    pub positions: Vec<Point>,
    pub sizes: Vec<f32>,
    bounds: Vec<Rectangle>,
    pub compact: bool,
    selected: Option<usize>,
}
impl Scene {
    pub fn dim(&self, groups: &Groups, i: usize) -> bool {
        self.selected
            .is_some_and(|g| groups.slots[i].group != g && i != groups.center)
    }
}

impl Groups {
    pub fn branch(&self, i: usize) -> usize {
        self.slots[i].group
    }
}

// Ease into a shared crest. The handles on either side of each join
// are collinear and equal, even when the route runs from right to left.
// Leave a little slope on the long middle span so it never meets a flat rail.
fn bridge(a: Point, b: Point, y: f32, span: f32) -> Vec<Curve> {
    let dx = b.x - a.x;
    let reach = (dx.abs() * span).min(320.) * dx.signum();
    let rest = dx - 2. * reach;
    let handle = iced::Vector::new(reach * 0.36, 0.);
    let start = |p: Point, x: f32| Point::new(p.x + x * 0.34, p.y + (y - p.y) * 0.16);
    if rest.abs() < reach.abs() * 0.4 {
        let mid = Point::new((a.x + b.x) * 0.5, y);
        return vec![
            Curve([a, start(a, dx * 0.5), mid - handle, mid]),
            Curve([mid, mid + handle, start(b, -dx * 0.5), b]),
        ];
    }
    let shoulder = |p: Point, x: f32| {
        let lift = ((p.y - y) * 0.13).clamp(-11., 11.);
        let joint = Point::new(p.x + x, y + lift);
        let tangent =
            iced::Vector::new(x.signum() * (x.abs() * 0.36).min(rest.abs() * 0.32), -lift);
        (joint, tangent)
    };
    let (l, u) = shoulder(a, reach);
    let (r, v) = shoulder(b, -reach);
    vec![
        Curve([a, start(a, reach), l - u, l]),
        Curve([l, l + u, r + v, r]),
        Curve([r, r - v, start(b, -reach), b]),
    ]
}

impl Scene {
    fn route(&self, (i, j): (usize, usize), h: f32) -> Vec<Curve> {
        let a = self.positions[i];
        let b = self.positions[j];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let vector = iced::Vector::new;
        // Test the actual cubic hulls, including both endpoints' label space.
        let clear = |curve: Curve| {
            curve.0.iter().all(|p| p.y >= 3. && p.y <= h - 3.)
                && self.bounds.iter().enumerate().all(|(k, area)| {
                    let mut area = *area;
                    if k == i || k == j {
                        let top = self.positions[k].y + self.sizes[k] * 0.5 + 6.;
                        area.height -= top - area.y;
                        area.y = top;
                    }
                    !curve.crosses(area, 5)
                })
        };
        let arc = |x, y| Curve([a, a + vector(x, y), b + vector(-x, y), b]);
        let loop_side = |x| Curve([a, a + vector(x, dy * 0.08), b + vector(x, -dy * 0.08), b]);
        let outward = if dx * dy < 0. || (dx == 0. && dy < 0.) {
            -1.
        } else {
            1.
        };
        let mut options = Vec::with_capacity(4);
        if dx.abs() < 105. {
            options.push(loop_side(125. * outward));
            options.push(loop_side(-125. * outward));
        } else {
            if dy.abs() < 38. {
                options.push(arc(dx * 0.33, -34.));
            }
            if dy.abs() >= 38. {
                // Exit sideways before turning down, clear of the caption.
                let bend = (dy.abs() * 0.27).min(61.);
                options.push(arc(dx * 0.48, -bend));
            }
            options.push(arc(dx * 0.48, 0.));
            options.push(arc(dx * 0.38, -56.));
            options.push(arc(dx * 0.38, 58.));
        }
        if let Some(curve) = options.iter().find(|c| clear(**c)) {
            return vec![*curve];
        }
        if dx.abs() < 160. {
            return vec![options[0]];
        }
        let mut channels = [0.5, 0.25, 0.75, 0.018, 0.982].map(|f| (f * h).round());
        channels.sort_by(|x, y| {
            (x - (a.y + b.y) * 0.5)
                .abs()
                .total_cmp(&(y - (a.y + b.y) * 0.5).abs())
        });
        for y in channels {
            for span in [0.5, 0.38, 0.29, 0.22] {
                let curves = bridge(a, b, y, span);
                if curves.iter().copied().all(clear) {
                    return curves;
                }
            }
        }
        if dx.abs() > 330. {
            let row = if a.y.max(b.y) < h * 0.4 {
                0.018
            } else if a.y.min(b.y) > h * 0.6 {
                0.982
            } else {
                0.5
            };
            return bridge(a, b, (row * h).round(), 0.32);
        }
        vec![options[0]]
    }

    pub fn connect(
        &self,
        lines: &mut Vec<(Svg, Rectangle)>,
        pair: (usize, usize),
        ink: Color,
        kind: EdgeKind,
        w: f32,
        h: f32,
    ) {
        let mut visible = Vec::new();
        let route = self.route(pair, h);
        let mut arrow = None;
        for (i, &curve) in route.iter().enumerate() {
            let t = if route.len() == 2 { 0.16 } else { 0.52 };
            let mark = (kind == EdgeKind::Forward && i == route.len() / 2).then_some(t);
            curve.visit(w, mark, &mut |piece, t| {
                if let Some(t) = t {
                    arrow = Some((visible.len(), t));
                }
                visible.push(piece);
            });
        }
        // Paint contiguous spans in a single path to avoid double caps at joins.
        let mut first = 0;
        while first < visible.len() {
            let mut end = first + 1;
            let x = visible[first].0[0].x;
            while end < visible.len()
                && (visible[end].0[3].x - x).abs() <= 900.
                && visible[end - 1].0[3] == visible[end].0[0]
            {
                end += 1;
            }
            let (svg, area) = Curve::path(
                &visible[first..end],
                kind != EdgeKind::Secondary,
                arrow.and_then(|(i, t)| Some((i.checked_sub(first)?, t))),
            );
            lines.push((svg.color(Color { a: 1., ..ink }).opacity(ink.a), area));
            first = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_first_chapter_keeps_the_visible_series_and_its_two_way_specials() {
        let mut c = State::demo();
        let mut u = model::index(&c.data).remove(0);
        let [a, b, d] = [u.ids[0], u.ids[1], u.ids[2]];
        let [hidden, first, second] = [101, 102, 103].map(Uuid::from_u128);
        u.ids = vec![hidden, a, first, b, second, d];
        u.chapters[0].ids = u.ids[1..].to_vec();
        u.chapters.insert(
            0,
            model::Chapter {
                id: Uuid::from_u128(9001),
                name: String::new(),
                ids: vec![hidden],
                works: vec![],
            },
        );
        let branch = u.branches.len();
        u.branches.push(Branch {
            titles: BTreeSet::from([hidden]),
            ..Branch::default()
        });
        u.memberships.insert(hidden, vec![branch]);
        c.atlas.hidden.insert(branch);
        let layout = Layout::new(&c, &u, 900.);
        let groups = layout.groups.as_ref().unwrap();
        assert_eq!(layout.nodes[groups.center].id, a);
        assert_ne!(groups.branch(1), groups.branch(2));
        assert_eq!(layout.edges.len(), 2);
        assert!(layout.edges.iter().all(|e| e.2 == EdgeKind::Both));
    }

    #[test]
    fn chronological_direction_overrides_an_earlier_secondary_edge() {
        let mut c = State::demo();
        let mut u = model::index(&c.data).remove(0);
        let [a, b] = [u.ids[0], u.ids[1]];
        c.data.titles.get_mut(&a).unwrap().film = true;
        // An extra breaks chronological adjacency, leaving a dashed a → b
        // in the first chapter. The second chapter has a solid b → a.
        let extra = Uuid::from_u128(101);
        u.ids.push(extra);
        u.chapters[0].ids.insert(1, extra);
        u.chapters.push(model::Chapter {
            id: Uuid::from_u128(9002),
            name: String::new(),
            ids: vec![b, a],
            works: vec![],
        });
        let layout = Layout::new(&c, &u, 900.);
        assert!(layout.edges.contains(&(1, 0, EdgeKind::Forward)));
    }

    #[test]
    fn bridge_has_matching_tangents_and_a_single_stable_direction_marker() {
        for x in [170., 360., 700., 3200., -170., -560., -6000.] {
            for y in [10., 590.] {
                let a = Point::new(70., 120.);
                let b = Point::new(70. + x, 320.);
                let path = bridge(a, b, y, 0.32);
                assert_eq!(path.first().unwrap().0[0], a);
                assert_eq!(path.last().unwrap().0[3], b);
                for pair in path.windows(2) {
                    let [_, _, before, end] = pair[0].0;
                    let [start, after, _, _] = pair[1].0;
                    assert_eq!(end, start);
                    assert!((end + (end - before)).distance(after) < 0.002);
                }
                for curve in path {
                    let mut marks = 0;
                    let shifted = Curve(curve.0.map(|p| p + iced::Vector::new(6100., 0.)));
                    shifted.visit(11000., Some(0.52), &mut |piece, t| {
                        marks += usize::from(t.is_some());
                        assert!((piece.0[3].x - piece.0[0].x).abs() <= 900.);
                    });
                    assert_eq!(marks, 1);
                    assert!(curve.0.windows(2).all(|p| (p[1].x - p[0].x) * x > 0.));
                }
            }
        }
    }

    #[test]
    fn long_free_branch_uses_both_halves_without_repeating_a_pair() {
        for branch in 0..12 {
            let levels: Vec<_> = (0..12).map(|i| free_height(i, branch)).collect();
            assert!(levels.iter().any(|&y| y < 0.36));
            assert!(levels.iter().any(|&y| y > 0.64));
            assert!(levels.iter().all(|&y| (0.21..0.79).contains(&y)));
            assert!(
                levels
                    .windows(4)
                    .all(|v| (v[0] - v[2]).abs() + (v[1] - v[3]).abs() > 0.05)
            );
        }
    }

    #[test]
    fn distinct_groups_fit_at_all_scales_and_stay_stable_on_pan() {
        let mut c = State::demo();
        let [a, b, d, e] = [101, 102, 103, 104].map(Uuid::from_u128);
        c.data.join(a, b);
        c.data.join(d, e);
        let keys: Vec<_> = c.data.links().chronologies.iter().map(|ch| ch.id).collect();
        for &key in &keys[1..] {
            c.data.catalog.links.set_crossover(keys[0], key, true);
        }
        let u = &model::index(&c.data)[0];
        for zoom in -1..=3 {
            c.atlas.zoom = zoom;
            let l = Layout::new(&c, u, 900.);
            let g = l.groups.as_ref().unwrap();
            assert_eq!(
                g.slots
                    .iter()
                    .map(|s| s.group)
                    .collect::<HashSet<_>>()
                    .len(),
                3
            );
            for height in [304., 398., 458., 608.] {
                let scene = g.scene(&l.nodes, height, zoom, None, &l.series);
                for (i, b) in scene.bounds.iter().enumerate() {
                    assert!(b.y >= 0. && b.y + b.height <= height, "{b:?}");
                    assert!(!scene.bounds[..i].iter().any(|other| b.intersects(other)));
                }
            }
            c.atlas.offset = Some(l.max);
            let end = Layout::new(&c, u, 900.);
            for (a, b) in l.nodes.iter().zip(&end.nodes) {
                assert!((a.x + l.offset - b.x - end.offset).abs() < 0.01);
            }
        }
        for order in [Order::Manual, Order::Release] {
            c.atlas.order = order;
            assert!(Layout::new(&c, u, 900.).groups.is_none());
        }
    }
}
