//! A divider that follows a left-to-right wave into the actual episode marks.
//! Each draw measures both endpoints before the last layer paints the bridge.
//! Outside a mode change the native widgets handle drawing and input directly.
use super::{Message, State, Title, episodes, tokens};
use iced::{
    Color, Element, Length, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{Layout, Renderer as _, Widget, layout, mouse, renderer, widget::Tree},
    widget::{Space, rule},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

// Record what was actually visible without sending scroll messages for
// non-virtualized seasons. Zero is a valid destination after a manual rewind.
#[derive(Clone, Default)]
pub(super) struct StripPosition(Rc<Cell<Option<f32>>>);

impl StripPosition {
    pub(super) fn remember(
        &self,
        items: impl Into<Element<'static, Message>>,
    ) -> Element<'static, Message> {
        iced::widget::Stack::new()
            .push(items)
            .push(Element::new(self.clone()))
            .into()
    }

    pub(super) fn target(&self, episode: f32) -> ScrollTarget {
        self.0
            .get()
            .map_or(ScrollTarget::Episode(episode), ScrollTarget::Absolute)
    }
}

impl Widget<Message, Theme, Renderer> for StripPosition {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }
    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.0.set(Some((viewport.x - layout.bounds().x).max(0.)));
    }
}

#[derive(Clone, Copy)]
pub(super) enum ScrollTarget {
    Episode(f32),
    Absolute(f32),
}

impl ScrollTarget {
    pub(super) fn offset(self, width: f32) -> f32 {
        match self {
            Self::Episode(x) => (x - width * 0.42).max(0.),
            Self::Absolute(x) => x,
        }
    }
}

#[derive(Default)]
struct Anchors {
    divider: Cell<Option<Rectangle>>,
    viewport: Cell<Rectangle>,
    marks: RefCell<Vec<(Rectangle, bool)>>,
}

#[derive(Clone)]
pub(super) struct Wave {
    p: f32,
    anchors: Option<Rc<Anchors>>,
}

#[derive(Clone, Copy)]
enum Part {
    Divider,
    Grade(usize),
    Caption,
    Strip(Option<ScrollTarget>),
    Segment(bool),
    Overlay,
}

impl Wave {
    pub(super) fn new(p: f32, t: &Title, enabled: bool) -> Self {
        Self {
            p,
            anchors: (p > 0. && p < 1. && enabled && !t.film).then(Rc::default),
        }
    }

    fn wrap<'a>(
        &self,
        part: Part,
        content: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let child = content.into();
        if self.p <= 0. || self.p >= 1. && !matches!(part, Part::Strip(Some(_))) {
            child
        } else {
            Element::new(Piece {
                wave: self.clone(),
                part,
                child,
            })
        }
    }

    pub(super) fn divider(&self) -> Element<'static, Message> {
        self.wrap(Part::Divider, rule::horizontal(1))
    }
    pub(super) fn grade(
        &self,
        index: usize,
        content: impl Into<Element<'static, Message>>,
    ) -> Element<'static, Message> {
        self.wrap(Part::Grade(index), content)
    }
    pub(super) fn caption<'a>(
        &self,
        content: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        self.wrap(Part::Caption, content)
    }
    pub(super) fn strip(
        &self,
        c: &State,
        t: &Title,
        total: u32,
        seen: u32,
        light: bool,
    ) -> Element<'static, Message> {
        // The very first reverse frame still has p == 1 but its scrollable
        // already lives in the inert transition tree and cannot auto-reveal.
        let wave = (self.anchors.is_some() || (self.p == 1. && c.draft.is_none())).then_some(self);
        let strip = episodes::strip_inner(c, t, total, Some(seen), light, 410., wave).0;
        if wave.is_some() {
            strip
        } else {
            self.frame(strip, None)
        }
    }

    pub(super) fn frame(
        &self,
        strip: Element<'static, Message>,
        offset: Option<ScrollTarget>,
    ) -> Element<'static, Message> {
        self.wrap(Part::Strip(offset), strip)
    }
    pub(super) fn segment(
        &self,
        content: impl Into<Element<'static, Message>>,
        watched: bool,
    ) -> Element<'static, Message> {
        self.wrap(Part::Segment(watched), content)
    }
    pub(super) fn overlay(&self) -> Element<'static, Message> {
        self.wrap(
            Part::Overlay,
            Space::new().width(Length::Fill).height(Length::Fill),
        )
    }
}

fn part(p: f32, a: f32, b: f32) -> f32 {
    let x = ((p - a) / (b - a)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn travel(p: f32, x: f32) -> f32 {
    part(p, 0.08 + 0.35 * x, 0.54 + 0.35 * x)
}

struct Piece<'a> {
    wave: Wave,
    part: Part,
    child: Element<'a, Message>,
}

impl Widget<Message, Theme, Renderer> for Piece<'_> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child))
    }
    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, l: &layout::Limits) -> layout::Node {
        let child = self.child.as_widget_mut();
        let node = child.layout(&mut tree.children[0], r, l);
        if let Part::Strip(Some(offset)) = self.part {
            use iced::advanced::widget::operation::scrollable::{AbsoluteOffset, scroll_to};
            let width = (node.size().width - 48.).max(0.);
            let mut center = scroll_to(
                iced::widget::Id::new(episodes::STRIP),
                AbsoluteOffset {
                    x: Some(offset.offset(width)),
                    y: None,
                },
            );
            child.operate(&mut tree.children[0], Layout::new(&node), r, &mut center);
        }
        node
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let p = self.wave.p;
        let draw = |r: &mut Renderer| {
            self.child.as_widget().draw(
                &tree.children[0],
                r,
                theme,
                style,
                layout,
                mouse::Cursor::Unavailable,
                viewport,
            )
        };
        let fade = |r: &mut Renderer, area: Rectangle, alpha: f32, dy: f32| {
            if alpha <= 0. {
                return;
            }
            // Clip in the translated coordinates too, otherwise the original
            // progress mark or the previous row leaks in above a moving label.
            let shift = Vector::new(0., dy * (1. - alpha));
            let Some(clip) = (area + shift).intersection(viewport) else {
                return;
            };
            r.with_layer(clip, |r| r.with_translation(shift, draw));
            if alpha < 1. {
                r.with_layer(clip, |r| {
                    r.fill_quad(
                        renderer::Quad {
                            bounds: clip,
                            ..Default::default()
                        },
                        tokens::surface(theme).scale_alpha(1. - alpha),
                    );
                });
            }
        };
        match (self.part, self.wave.anchors.as_deref()) {
            (Part::Divider, Some(a)) => a.divider.set(Some(b)),
            (Part::Divider, None) => fade(r, b, 1. - part(p, 0., 0.44), 0.),
            (Part::Grade(i), _) => {
                // Each criterion owns its clip. Drawing the entire grid once per
                // quadrant both repeated the stars and split wrapped captions.
                let delay = 0.14 * (i % 2) as f32 + 0.04 * (i / 2) as f32;
                fade(r, b, 1. - part(p, delay, delay + 0.33), 13.);
            }
            (Part::Caption, _) => fade(r, b, part(p, 0.49, 0.88), 10.),
            (Part::Strip(_), None) => fade(r, b, part(p, 0.56, 0.94), 6.),
            (Part::Strip(scroll), Some(a)) => {
                let inset = if scroll.is_some() { 24. } else { 0. };
                a.viewport.set(Rectangle {
                    x: b.x + inset,
                    width: (b.width - 2. * inset).max(0.),
                    ..b
                });
                a.marks.borrow_mut().clear();
                if scroll.is_some() && p <= 0.6 {
                    r.with_layer(a.viewport.get(), draw);
                    return;
                }
                draw(r);
                if scroll.is_some() && p < 0.95 {
                    r.with_layer(b, |r| {
                        let veil = tokens::surface(theme).scale_alpha(1. - part(p, 0.6, 0.95));
                        for x in [b.x, b.x + b.width - inset] {
                            r.fill_quad(
                                renderer::Quad {
                                    bounds: Rectangle {
                                        x,
                                        width: inset,
                                        ..b
                                    },
                                    ..Default::default()
                                },
                                veil,
                            );
                        }
                    })
                }
            }
            (Part::Segment(watched), Some(a)) => {
                let track = a.viewport.get();
                // The horizontal scrollable translates both its renderer and viewport.
                let x = b.x - (viewport.x - track.x).max(0.);
                let Some(mark) = (Rectangle { x, height: 4., ..b }).intersection(&track) else {
                    return;
                };
                a.marks.borrow_mut().push((mark, watched));
                let u = (mark.center_x() - track.x) / track.width;
                let alpha = part(p, 0.5 + 0.18 * u, 0.8 + 0.18 * u) * part(travel(p, u), 0.68, 1.);
                fade(
                    r,
                    Rectangle {
                        y: b.y + 5.,
                        height: (b.height - 5.).max(0.),
                        ..b
                    },
                    alpha,
                    6.,
                );
            }
            (Part::Overlay, Some(a)) => a.paint(r, theme, p),
            _ => draw(r),
        }
    }
}

impl Anchors {
    fn paint(&self, r: &mut Renderer, theme: &Theme, p: f32) {
        let Some(origin) = self.divider.get() else {
            return;
        };
        let marks = self.marks.borrow();
        let start = rule::default(theme).color;
        let end = tokens::panel(theme).border.color;
        let grow = part(p, 0.29, 0.77);
        let mix = |a: f32, b: f32| a + (b - a) * grow;
        let base = Color::from_rgb(
            mix(start.r, end.r),
            mix(start.g, end.g),
            mix(start.b, end.b),
        );
        let h = 1. + 3. * grow;
        let n = marks.len() as f32;
        if marks.is_empty() {
            r.fill_quad(
                renderer::Quad {
                    bounds: origin,
                    ..Default::default()
                },
                base.scale_alpha(1. - part(p, 0., 0.5)),
            );
            return;
        }
        let y = |u: f32| {
            origin.y.round() + 0.5 + (marks[0].0.center_y() - origin.y.round() - 0.5) * travel(p, u)
        };
        for (i, &(target, watched)) in marks.iter().enumerate() {
            let u = (i as f32 + 0.5) / n;
            let cut = part(p, 0.34 + 0.32 * u, 0.59 + 0.32 * u);
            let x0 = origin.x + origin.width * i as f32 / n;
            let x1 = origin.x + origin.width * (i + 1) as f32 / n;
            let left = x0 + cut * (target.x - x0);
            let right = x1 + cut * (target.x + target.width - x1);
            let fill = if watched {
                part(
                    part(p, 0.21, 0.79),
                    0.6 * i as f32 / n,
                    0.6 * i as f32 / n + 0.4,
                )
            } else {
                0.
            };
            let accent = theme.palette().primary;
            // Subdivide only while the mark is curved.
            let from = i as f32 / n;
            let to = (i + 1) as f32 / n;
            let count = if (y(from) - y(to)).abs() < 0.1 {
                1
            } else {
                ((right - left) / 2.).ceil() as usize
            };
            for j in 0..count {
                let f = j as f32 / count as f32;
                // Adjacent samples share a pixel boundary. Fractional edges
                // would otherwise leave anti-aliased seams through the wave.
                let boundary = |k: usize| match k {
                    0 => left,
                    k if k == count => right,
                    k => (left + (right - left) * k as f32 / count as f32).round(),
                };
                let x = boundary(j);
                let width = boundary(j + 1) - x;
                let top = y(from + (f + 0.5 / count as f32) / n) - h * 0.5;
                let quad = renderer::Quad {
                    bounds: Rectangle {
                        x,
                        y: top,
                        width,
                        height: h,
                    },
                    border: iced::Border::default().rounded(if count == 1 { cut * 2. } else { 0. }),
                    snap: false,
                    ..Default::default()
                };
                let lit = (fill * count as f32 - j as f32).clamp(0., 1.);
                if lit < 1. {
                    r.fill_quad(quad, base)
                }
                if lit > 0. {
                    r.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                width: width * lit,
                                ..quad.bounds
                            },
                            ..quad
                        },
                        accent,
                    )
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_wave_remembers_manual_scroll_including_zero_until_next_edit() {
        use iced::advanced::widget::operation::scrollable::{AbsoluteOffset, scroll_to};
        let mut renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let mut title = Title::new("Series".into());
        title.film = false;
        let mut state = State::default();
        let bounds = Rectangle::with_size(Size::new(414., 100.));
        let limits = layout::Limits::new(Size::ZERO, bounds.size());
        for (total, seen, x) in [(15, 14, 0.), (72, 55, 124.), (130, 87, 0.), (130, 87, 160.)] {
            title.set_series_progress(seen, Some(total));
            state.edit(title.clone());
            assert_eq!(state.editor_strip.0.get(), None);
            state.tick(1.);
            let mut strip = Wave::new(1., &title, true).strip(&state, &title, total, seen, false);
            let mut tree = Tree::new(&strip);
            let node = strip.as_widget_mut().layout(&mut tree, &renderer, &limits);
            let mut scroll = scroll_to(
                iced::widget::Id::new(episodes::STRIP),
                AbsoluteOffset {
                    x: Some(x),
                    y: None,
                },
            );
            strip
                .as_widget_mut()
                .operate(&mut tree, Layout::new(&node), &renderer, &mut scroll);
            strip.as_widget().draw(
                &tree,
                &mut renderer,
                &tokens::theme(),
                &renderer::Style::default(),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &bounds,
            );
            assert_eq!(state.editor_strip.0.get(), Some(x));
            // Save and cancel both clear the draft before drawing the reverse wave.
            state.clear_editor();
            let wave = Wave::new(0.93, &title, true);
            let mut ghost = wave.strip(&state, &title, total, seen, false);
            let mut tree = Tree::new(&ghost);
            let node = ghost.as_widget_mut().layout(&mut tree, &renderer, &limits);
            ghost.as_widget().draw(
                &tree,
                &mut renderer,
                &tokens::theme(),
                &renderer::Style::default(),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &bounds,
            );
            let anchors = wave.anchors.unwrap();
            let marks = anchors.marks.borrow();
            assert!(
                marks.iter().all(|(_, watched)| *watched),
                "{total}: {marks:?}"
            );
            assert!(marks.len() >= 10);
            state.tick(1.);
        }
    }
    #[test]
    fn wave_advances_from_left_and_reverses_on_the_same_curve() {
        for i in 0..=100 {
            let p = i as f32 / 100.;
            assert!(travel(p, 0.) >= travel(p, 0.5) && travel(p, 0.5) >= travel(p, 1.));
            assert!((travel(p, 0.) + travel(0.97 - p, 1.) - 1.).abs() < 1e-5);
        }
        assert_eq!(travel(0., 0.), 0.);
        assert_eq!(travel(1., 1.), 1.);
    }

    #[test]
    fn wave_lands_on_visible_marks_after_virtual_scroll() {
        let mut renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let mut title = Title::new("Series".into());
        title.film = false;
        let state = State::default();
        for (total, seen) in [(12, 7), (130, 87), (20000, 18263), (130, 500)] {
            title.set_series_progress(seen, Some(total));
            let wave = Wave::new(0.93, &title, true);
            let mut strip = wave.strip(&state, &title, total, seen, false);
            let mut tree = Tree::new(&strip);
            let bounds = Rectangle {
                x: 0.,
                y: 0.,
                width: 414.,
                height: 100.,
            };
            let node = strip.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, bounds.size()),
            );
            strip.as_widget().draw(
                &tree,
                &mut renderer,
                &tokens::theme(),
                &renderer::Style::default(),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &bounds,
            );
            let anchors = wave.anchors.unwrap();
            let marks = anchors.marks.borrow();
            assert!(marks.len() <= 16);
            assert!(marks.iter().any(|(_, on)| *on), "{total}: {marks:?}");
            if seen < total {
                assert!(marks.iter().any(|(_, on)| !*on), "{total}: {marks:?}");
            } else {
                assert!(marks.iter().all(|(_, on)| *on));
            }
            assert!(marks.windows(2).all(|pair| pair[0].0.x < pair[1].0.x));
        }
    }
}
