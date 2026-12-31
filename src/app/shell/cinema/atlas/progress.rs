//! Episode feedback belongs to the current season. The outer ring still
//! represents the complete work, including titles with no episode counts.
use super::*;
use iced::widget::{column, image};
use std::fmt::Write;

pub(super) struct Progress<'a> {
    t: &'a Title,
    total: u32,
    replay: Option<&'a BTreeSet<u32>>,
}

impl<'a> Progress<'a> {
    pub fn new(c: &'a State, t: &'a Title) -> Option<Self> {
        let total = t.strip_total(t.seen, t.episodes)?;
        let replay = if c
            .data
            .journal
            .get(&t.id)
            .is_some_and(|entry| entry.replay_active)
            && t.replay_ready()
        {
            c.atlas
                .replay_cache
                .get_or_init(|| {
                    c.data
                        .journal
                        .iter()
                        .filter_map(|(id, entry)| {
                            let title = c.data.titles.get(id)?;
                            (entry.replay_active && title.replay_ready())
                                .then(|| (*id, entry.replay_marks_through(title.seen)))
                        })
                        .collect()
                })
                .get(&t.id)
        } else {
            None
        };
        Some(Self { t, total, replay })
    }
    pub fn is_replay(&self) -> bool {
        self.replay.is_some()
    }
    fn seen(&self) -> u32 {
        self.replay.map_or(self.t.seen, |r| r.len() as u32)
    }
    fn marked(&self, n: u32) -> bool {
        self.replay
            .map_or_else(|| self.t.watched_episode(n), |r| r.contains(&n))
    }
    pub fn next(&self) -> Option<u32> {
        if let Some(r) = self.replay {
            r.iter()
                .copied()
                .zip(1..)
                .find_map(|(actual, n)| (actual != n).then_some(n))
                .or_else(|| self.seen().checked_add(1).filter(|&n| n <= self.total))
        } else {
            self.t.next_episode()
        }
    }
    pub fn summary(&self) -> String {
        format_progress(self.seen(), self.t.episodes)
    }
    pub fn counter(&self, light: bool, compact: bool) -> Element<'static, Message> {
        let ink = if self.is_replay() {
            episodes::purple(light)
        } else {
            tokens::accent(light)
        };
        let total = match self.t.episodes {
            Some(n) if compact => n.to_string(),
            Some(_) => seasons::episode_count(self.t),
            None => "?".to_string(),
        };
        row![
            text(self.seen().to_string()).size(19).color(ink),
            text(format!("/ {total}"))
                .size(13)
                .color(tokens::muted(light))
        ]
        .align_y(Center)
        .spacing(5)
        .into()
    }
    fn capacity(&self, width: f32) -> u32 {
        let step = if self.total < 100 {
            29.
        } else {
            16. + 8. * (1 + self.total.ilog10()) as f32
        };
        // Balance the pages so the last one isn't a single giant target.
        let limit = ((width - 104.) / step).floor().clamp(1., 32.) as u32;
        self.total.div_ceil(self.total.div_ceil(limit))
    }
    pub fn window(&self, width: f32, start: Option<u32>) -> (u32, u32) {
        let count = self.capacity(width);
        let first = if self.total <= count {
            1
        } else if let Some(pos) = start {
            ((pos.clamp(1, self.total) - 1) / count) * count + 1
        } else {
            let next = self.next().unwrap_or(self.total);
            ((next.clamp(1, self.total) - 1) / count) * count + 1
        };
        (first, first.saturating_add(count - 1).min(self.total))
    }
    // Preserve individual gaps while they fit. At higher densities each
    // marker represents a fraction of the full count, never an unbounded row.
    fn marks(&self, limit: u32) -> impl Iterator<Item = bool> + '_ {
        (1..=self.total.min(limit)).map(move |i| {
            if self.total <= limit {
                self.marked(i)
            } else {
                u64::from(i) * u64::from(self.total) <= u64::from(self.seen()) * u64::from(limit)
            }
        })
    }
    pub fn notches(&self, size: f32) -> Element<'static, Message> {
        // The geometry depends only on the visible markers and replay tint.
        // Keep the cache bounded even for a very large catalog.
        type Key = (u32, u32, bool);
        thread_local! {
            static RINGS: std::cell::RefCell<HashMap<Key, image::Handle>> = Default::default();
        }
        let count = self.total.min((size * 0.54).clamp(12., 32.) as u32);
        let bits = self
            .marks(count)
            .fold(0u32, |bits, on| (bits << 1) | u32::from(on));
        let key = (count, bits, self.is_replay());
        let handle = RINGS.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() >= 96 && !cache.contains_key(&key) {
                cache.clear();
            }
            cache
                .entry(key)
                .or_insert_with(|| self.ring_texture(count))
                .clone()
        });
        image(handle).width(size).height(size).into()
    }

    fn ring_texture(&self, cap: u32) -> image::Handle {
        let mut image = String::from(
            "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100' fill='none'><circle cx='50' cy='50' r='44' stroke='#040a17' stroke-width='11' opacity='.84'/>",
        );
        let stride = std::f32::consts::TAU / self.total.min(cap) as f32;
        let mint = if self.is_replay() {
            "#dfb6ff"
        } else {
            "#49f2bb"
        };
        for (i, on) in self.marks(cap).enumerate() {
            let (ink, width) = if on { (mint, 5.) } else { ("#a4a8be", 2.6) };
            let angle = (i as f32 + 0.5) * stride;
            let half = (stride * if on { 0.23 } else { 0.13 }).min(0.43);
            let point = |v: f32| (50. + 44. * v.sin(), 50. - 44. * v.cos());
            let (x, y) = point(angle - half);
            let (u, v) = point(angle + half);
            let _ = write!(
                image,
                "<path d='M{x:.2} {y:.2} A44 44 0 0 1 {u:.2} {v:.2}' stroke='{ink}' stroke-width='{width}' stroke-linecap='round'/>"
            );
        }
        image.push_str("</svg>");
        planets::texture(&image, 192)
    }
    pub fn dots(&self, light: bool, size: f32) -> Element<'static, Message> {
        let ink = if self.is_replay() {
            episodes::purple(light)
        } else {
            tokens::accent(light)
        };
        if self.total > 32 {
            return graph::orbit::counter(self.seen() as usize, self.total as usize, false);
        }
        let pitch = ((size + 16.).max(66.) / self.total as f32).clamp(3., 6.);
        let diameter = (pitch - 1.).min(4.);
        let mut dots = row![].spacing(pitch - diameter);
        for on in self.marks(32) {
            dots = dots.push(
                container(Space::new())
                    .width(diameter)
                    .height(diameter)
                    .style(move |_| container::Style {
                        background: Some(
                            if on {
                                ink
                            } else {
                                tokens::muted(light).scale_alpha(0.48)
                            }
                            .into(),
                        ),
                        border: iced::Border::default().rounded(4.),
                        ..Default::default()
                    }),
            );
        }
        container(container(dots).padding([4, 6]).style(move |t| {
            container::Style {
                background: Some(tokens::surface(t).into()),
                border: iced::Border::default()
                    .rounded(9.)
                    .width(1.)
                    .color(ink.scale_alpha(0.7)),
                ..Default::default()
            }
        }))
        .center_x(graph::LABEL_WIDTH)
        .into()
    }
    pub fn strip(&self, shell: &Shell, page: Option<u32>) -> Element<'static, Message> {
        let id = self.t.id;
        let width = Inspector::width(shell.size.width);
        let (first, last) = self.window(width, page);
        let ink = if self.is_replay() {
            episodes::purple(shell.light_theme)
        } else {
            tokens::accent(shell.light_theme)
        };
        let mut items = row![].width(Fill).align_y(Center);
        if first > 1 {
            items = items.push(view::tool(
                Icon::Earlier,
                "Предыдущие серии",
                Command::EpisodePage(id, first.saturating_sub(self.capacity(width)).max(1)),
            ));
        }
        let mut stars = row![].width(Fill);
        for n in first..=last {
            let watched = self.marked(n);
            let label = container(text(n.to_string()).size(12)).center_x(Fill);
            #[cfg(test)]
            let label = if n == 5 {
                label.id("atlas-star-five")
            } else {
                label
            };
            // The orbit supplies the feedback. A second press spring would move the number.
            let star =
                iced::widget::button(column![Space::new().height(22), label].align_x(Center))
                    .width(Fill)
                    .height(40)
                    .padding(0)
                    .style(move |theme, status| {
                        let mut st = button::text(theme, status);
                        st.text_color = if watched
                            || matches!(status, button::Status::Hovered | button::Status::Pressed)
                        {
                            ink
                        } else {
                            tokens::muted(tokens::light(theme))
                        };
                        st.background = None;
                        st
                    })
                    .on_press(send(Command::Mark(id, n)));
            stars = stars.push(motion(
                MotionFx::EpisodeStar {
                    left: (n > first).then(|| watched && self.marked(n - 1)),
                    right: (n < last).then(|| watched && self.marked(n + 1)),
                    watched,
                    ink,
                },
                star,
            ));
        }
        items = items.push(stars);
        if last < self.total {
            items = items.push(view::tool(
                Icon::Next,
                "Следующие серии",
                Command::EpisodePage(id, last + 1),
            ));
        }
        items.height(40).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_preserve_gaps_and_stay_bounded_for_long_seasons() {
        let c = State::demo();
        let mut t = c.data.titles[&Uuid::from_u128(100)].clone();
        t.set_series_progress(8, Some(12));
        assert!(t.toggle_episode(6));
        let p = Progress::new(&c, &t).unwrap();
        assert_eq!(
            p.marks(16).collect::<Vec<_>>(),
            (1..=12).map(|n| n <= 8 && n != 6).collect::<Vec<_>>()
        );
        assert_eq!(p.window(900., None), (1, 12));
        assert_eq!(p.next(), Some(6));
        assert_eq!(p.summary(), "7 / 12");
        for total in [22, 26, 49, 100, 1350, u32::MAX] {
            t.set_series_progress(total - 1, Some(total));
            let p = Progress::new(&c, &t).unwrap();
            for width in [284., 346., 352., 900., 1280., 1920.] {
                let (first, last) = p.window(width, None);
                assert_eq!(last, total);
                assert!(last - first < 32);
                if total == 22 && width >= 900. {
                    assert_eq!(first, 1);
                }
                if first > 1 {
                    assert_eq!(p.window(width, Some(first - 1)).1, first - 1);
                }
                assert!(p.marks(32).count() <= 32);
            }
        }
    }
}
