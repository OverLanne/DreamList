//! Episode feedback belongs to the current season. The outer ring still
//! represents the complete work, including titles with no episode counts.
use super::*;
use iced::widget::{column, image};
use std::fmt::Write;

const STRIDE: f32 = 36.;
const GAP: f32 = 6.;

#[derive(Clone, Copy, Debug)]
pub struct Position {
    pub offset: f32,
    pub columns: u32,
    pub rows: u32,
    pub(super) anchor: u32,
}

impl Position {
    fn scrolled(self, offset: f32, total: u32, next: u32) -> Self {
        // Iced also reports programmatic positioning on redraw. Only a real
        // scroll should replace the episode tracked across repeated resizes.
        if offset == self.offset {
            return self;
        }
        let top = (offset / STRIDE).floor() as u32;
        let max = total.div_ceil(self.columns).saturating_sub(self.rows) as f32 * STRIDE;
        let anchor = if offset <= 0. {
            1
        } else if offset >= max {
            total
        } else if (top..top + self.rows).contains(&(next.saturating_sub(1) / self.columns)) {
            next
        } else {
            (top + self.rows / 2)
                .saturating_mul(self.columns)
                .saturating_add(self.columns / 2 + 1)
                .min(total)
        };
        Self {
            offset,
            anchor,
            ..self
        }
    }
}

pub(super) struct Progress<'a> {
    t: &'a Title,
    total: u32,
    max_rows: u32,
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
        Some(Self {
            t,
            total,
            replay,
            max_rows: 2,
        })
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
    fn columns(&self, width: f32) -> u32 {
        // A typical 13-episode season still fits two rows at the minimum width.
        if (13..=14).contains(&self.total) && width >= 284. {
            return 7;
        }
        let digits = (self.total.ilog10() + 1) as f32;
        ((width - 30. + 6.) / (27. + digits * 7.))
            .floor()
            .clamp(1., 6.) as u32
    }
    pub fn in_panel(mut self, window: Size) -> Self {
        // Reserve room for the panorama, tabs, manual order and both actions.
        // An extra row needs a 30px target and a 6px gutter. Keep the same
        // capacity when switching order so the current row stays put.
        let available = graph::map_height(window.height) - 16.;
        self.max_rows = 2 + ((available - 424.) / 36.).floor().clamp(0., 6.) as u32;
        self
    }
    pub fn contains(&self, n: u32) -> bool {
        (1..=self.total).contains(&n)
    }
    fn rows(&self, width: f32) -> u32 {
        self.total.div_ceil(self.columns(width))
    }
    pub fn height(&self, width: f32) -> f32 {
        let header = if self.t.episodes.is_some() { 44. } else { 33. };
        header + STRIDE * self.rows(width).min(self.max_rows) as f32 - GAP
    }
    fn position(&self, width: f32, previous: Option<Position>) -> Position {
        let columns = self.columns(width);
        let rows = self.max_rows.min(self.rows(width));
        let max = (self.rows(width) - rows) as f32 * STRIDE;
        let anchor = previous
            .map_or_else(|| self.next().unwrap_or(self.total), |p| p.anchor)
            .clamp(1, self.total);
        let offset = match previous {
            Some(p) if p.columns == columns && p.rows == rows => p.offset,
            _ => ((anchor - 1) / columns).saturating_sub(rows / 2) as f32 * STRIDE,
        };
        Position {
            offset: offset.clamp(0., max),
            columns,
            rows,
            anchor,
        }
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
    pub fn grid(
        &self,
        width: f32,
        light: bool,
        previous: Option<Position>,
        closing: bool,
    ) -> Element<'static, Message> {
        let id = self.t.id;
        let position = self.position(width, previous);
        let height = position.rows as f32 * STRIDE - GAP;
        let rows = crate::ui::virtual_rows::visible(
            self.rows(width) as usize,
            0.,
            position.offset,
            height,
            STRIDE,
        );
        let ink = if self.is_replay() {
            episodes::purple(light)
        } else {
            tokens::accent(light)
        };
        let muted = tokens::muted(light);
        let total = self
            .t
            .episodes
            .map_or_else(|| "?".into(), |n| n.to_string());
        let caption = if self.is_replay() {
            "Пересмотрено"
        } else {
            "Просмотрено"
        };
        let mut header = row![text(caption).size(13).color(muted)]
            .align_y(Center)
            .height(26);
        let count = row![
            text(self.seen().to_string()).size(15).color(ink),
            text(format!("/ {total}")).size(13).color(muted)
        ]
        .spacing(5)
        .align_y(Center);
        header = header.push(Space::new().width(Fill)).push(link_hint(
            count,
            format!("{caption} · {} / {total}", self.seen()),
        ));
        let mut grid = column![].spacing(6);
        let cols = self.columns(width);
        let next = self.next();
        for row in rows.start..rows.end {
            let start = row as u32 * cols + 1;
            let mut cells = row![].spacing(6).width(Fill);
            for offset in 0..cols {
                let Some(n) = start.checked_add(offset).filter(|&n| n <= self.total) else {
                    cells = cells.push(Space::new().width(Fill));
                    continue;
                };
                let watched = self.marked(n);
                let label = container(text(n.to_string()).size(13))
                    .center_x(Fill)
                    .center_y(30);
                #[cfg(test)]
                let label = if n == 5 {
                    label.id("atlas-episode-five")
                } else {
                    label
                };
                let cell = iced::widget::button(label)
                    .width(Fill)
                    .padding(0)
                    .style(move |theme, status| {
                        let hover =
                            matches!(status, button::Status::Hovered | button::Status::Pressed);
                        let mut st = button::text(theme, status);
                        st.text_color = if watched || hover {
                            ink
                        } else {
                            theme.palette().text
                        };
                        st.background = Some(
                            if watched || hover {
                                ink.scale_alpha(if hover { 0.22 } else { 0.14 })
                            } else {
                                muted.scale_alpha(0.11)
                            }
                            .into(),
                        );
                        st.border = iced::border::rounded(8);
                        st
                    })
                    .on_press(send(Command::Mark(id, n)));
                cells = cells.push(motion(
                    MotionFx::EpisodeCell {
                        watched,
                        next: next == Some(n),
                        ink,
                    },
                    cell,
                ));
            }
            grid = grid.push(cells);
        }
        let mut body = column![header].spacing(7);
        if let Some(count) = self.t.episodes.filter(|&n| n > 0) {
            let bar = iced::widget::progress_bar(0.0..=1., self.seen() as f32 / count as f32)
                .girth(4)
                .style(move |_| iced::widget::progress_bar::Style {
                    background: muted.scale_alpha(0.20).into(),
                    bar: ink.into(),
                    border: iced::border::rounded(2),
                });
            body = body.push(bar);
        }
        let grid = rows.column(grid, 0.);
        let total = self.total;
        let list = scrollable(grid)
            .id(crate::ui::effects::atlas::strip::EPISODES)
            .direction(iced::widget::scrollable::Direction::Vertical(
                scrollbar().width(0).scroller_width(0),
            ))
            .height(height)
            .width(Fill)
            .on_scroll(move |viewport| {
                send(Command::EpisodeScroll(
                    id,
                    position.scrolled(viewport.absolute_offset().y, total, next.unwrap_or(total)),
                ))
            });
        // Reopening the same title before its exit animation ends reuses the
        // native scrollable, but virtualization starts at the next episode.
        let key = format!("{id}-{}-{}-{closing}", position.columns, position.rows);
        let grid = motion(MotionFx::EpisodeScroll(key, position.offset), list);
        body.push(grid)
            .height(self.height(width))
            .width(Fill)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_seasons_scroll_continuously_and_keep_their_anchor() {
        let c = State::demo();
        let mut t = c.data.titles[&Uuid::from_u128(100)].clone();
        t.set_series_progress(73, Some(120));
        let mut previous = None;
        for (height, width) in [(640., 284.), (850., 346.), (1200., 352.), (640., 284.)] {
            let p = Progress::new(&c, &t)
                .unwrap()
                .in_panel(Size::new(1280., height));
            let pos = p.position(width, previous);
            let first = pos.offset as u32 / 36 * pos.columns + 1;
            assert!((first..first + pos.rows * pos.columns).contains(&74));
            assert_eq!(
                p.position(
                    width,
                    Some(Position {
                        offset: 11.5,
                        ..pos
                    })
                )
                .offset,
                11.5
            );
            previous = Some(pos);
        }
    }
    #[test]
    fn resizing_preserves_the_next_episode_and_manual_scroll_without_drift() {
        let c = State::demo();
        let mut t = c.data.titles[&Uuid::from_u128(100)].clone();
        for seen in [0, 1, 71, 72, 119, 120] {
            t.set_series_progress(seen, Some(120));
            let wide = Progress::new(&c, &t)
                .unwrap()
                .in_panel(Size::new(1280., 850.));
            let narrow = Progress::new(&c, &t)
                .unwrap()
                .in_panel(Size::new(900., 640.));
            let initial = wide.position(346., None);
            let next = (seen + 1).min(120);
            let mut pos = initial.scrolled(initial.offset, 120, next);
            for _ in 0..3 {
                let small = narrow.position(284., Some(pos));
                let first = small.offset as u32 / 36 * small.columns + 1;
                assert!((first..first + small.rows * small.columns).contains(&next));
                pos = wide.position(346., Some(small));
                assert_eq!(pos.offset, initial.offset);
            }
            if seen == 71 {
                for (offset, anchor) in [(0., 1), (72., 34), (504., 120)] {
                    let manual = pos.scrolled(offset, 120, next);
                    assert_eq!(manual.anchor, anchor);
                    let small = narrow.position(284., Some(manual));
                    let first = small.offset as u32 / 36 * small.columns + 1;
                    assert!((first..first + small.rows * small.columns).contains(&anchor));
                    assert_eq!(wide.position(346., Some(small)).offset, offset);
                }
            }
        }
    }
    #[test]
    fn wheel_moves_only_the_episode_viewport() {
        use iced::advanced::{
            Layout, Shell as Events, clipboard::Null, layout::Limits, widget::Tree,
        };
        use iced::{Event, Point, Rectangle, mouse};
        let c = State::demo();
        let mut title = c.data.titles[&Uuid::from_u128(100)].clone();
        title.set_series_progress(73, Some(120));
        let p = Progress::new(&c, &title)
            .unwrap()
            .in_panel(Size::new(1280., 850.));
        let r = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        // A fast reopen can reuse the previous scrollable before it unmounts.
        let previous = p.position(346., None).scrolled(36., 120, 74);
        let mut closing = p.grid(346., false, Some(previous), true);
        let size = Size::new(316., p.height(346.));
        let mut tree = Tree::new(closing.as_widget());
        let _ = closing
            .as_widget_mut()
            .layout(&mut tree, &r, &Limits::new(Size::ZERO, size));
        let mut el = p.grid(346., false, None, false);
        tree.diff(el.as_widget());
        let node = el
            .as_widget_mut()
            .layout(&mut tree, &r, &Limits::new(Size::ZERO, size));
        let mut messages = Vec::new();
        let mut events = Events::new(&mut messages);
        el.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Pixels { x: 0., y: -36. },
            }),
            Layout::new(&node),
            mouse::Cursor::Available(Point::new(14., 70.)),
            &r,
            &mut Null,
            &mut events,
            &Rectangle::with_size(size),
        );
        assert!(events.is_event_captured());
        assert!(
            matches!(messages.as_slice(),[Message::Cinema(Action::Atlas(Command::EpisodeScroll(_,pos)))] if pos.offset==360.),
            "{messages:?}"
        );
    }
    #[test]
    fn marks_preserve_gaps_and_only_visible_rows_are_needed() {
        let c = State::demo();
        let mut t = c.data.titles[&Uuid::from_u128(100)].clone();
        t.set_series_progress(8, Some(12));
        assert!(t.toggle_episode(6));
        let p = Progress::new(&c, &t).unwrap();
        assert_eq!(p.next(), Some(6));
        assert_eq!(p.summary(), "7 / 12");
        assert_eq!(
            p.marks(16).collect::<Vec<_>>(),
            (1..=12).map(|n| n <= 8 && n != 6).collect::<Vec<_>>()
        );
        for total in [1, 12, 13, 14, 22, 49, 1350, u32::MAX] {
            t.set_series_progress(total - 1, Some(total));
            let p = Progress::new(&c, &t).unwrap();
            let pos = p.position(284., None);
            assert!(pos.rows <= 2);
            if total <= 14 {
                assert_eq!(pos.offset, 0.);
            }
            assert!(p.contains(total) && !p.contains(0));
            assert!(p.marks(32).count() <= 32);
            let _ = p.grid(284., false, None, false);
        }
    }
}
