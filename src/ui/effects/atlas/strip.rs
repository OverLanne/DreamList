//! Keep the native scrollable's hit testing, clipping and tooltip coordinates.
//! Season motion updates the local scroll position without rebuilding the map.
use super::super::*;
use iced::advanced::widget::{
    Id,
    operation::{Scrollable, scrollable::AbsoluteOffset},
};

pub(crate) const SEASONS: &str = "atlas-seasons";
pub(crate) const EPISODES: &str = "atlas-episodes";

// The direct child is the native scrollable. Do not visit every button and
// tooltip below it just to adjust its offset during a frame.
struct Position(AbsoluteOffset<Option<f32>>);

impl Operation for Position {
    fn traverse(&mut self, _: &mut dyn FnMut(&mut dyn Operation)) {}

    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: Rectangle,
        _: Rectangle,
        _: Vector,
        state: &mut dyn Scrollable,
    ) {
        state.scroll_to(self.0);
    }
}

fn position<M>(
    content: &mut Element<'_, M>,
    tree: &mut Tree,
    l: Layout<'_>,
    r: &Renderer,
    offset: AbsoluteOffset<Option<f32>>,
) {
    content
        .as_widget_mut()
        .operate(tree, l, r, &mut Position(offset));
}

impl State {
    pub(in crate::ui::effects) fn advance_season<M>(
        &mut self,
        now: Instant,
        sh: &mut Shell<'_, M>,
    ) {
        if let Some(at) = self.at {
            let p = now.saturating_duration_since(at).as_secs_f32() / 0.26;
            self.value = self.to + (self.from - self.to) * (1. - ease_motion(p, 0.2, 0.78, 0.25));
            if p < 1. {
                sh.request_redraw();
            } else {
                self.at = None;
            }
        }
    }
}

impl<M> Motion<'_, M> {
    pub(in crate::ui::effects) fn place_strip(
        &mut self,
        t: &mut Tree,
        l: Layout<'_>,
        r: &Renderer,
    ) {
        let s = t.state.downcast_mut::<State>();
        match &self.effect {
            EpisodeScroll(key, y) if s.key.as_ref() != Some(key) => {
                s.key = Some(key.clone());
                position(
                    &mut self.content,
                    &mut t.children[0],
                    l,
                    r,
                    AbsoluteOffset {
                        x: None,
                        y: Some(*y),
                    },
                );
            }
            SeasonScroll {
                work,
                selected,
                pitch,
                start,
            } => {
                // SeasonScroll -> native scrollable -> SeasonRail -> row.
                let rail = t.children[0].children[0].state.downcast_mut::<State>();
                let row = l.child(0);
                let snap = s.key.as_ref() != Some(work)
                    || s.width != *pitch
                    || s.initial_width != row.bounds().width
                    || rail.index.is_none();
                if snap
                    || s.index != Some(*selected)
                    || self.reduce && (s.at.is_some() || rail.at.is_some())
                {
                    let now = Instant::now();
                    let Some(tab) = row.children().nth(*selected).map(|tab| tab.bounds()) else {
                        return;
                    };
                    rail.index = Some(*selected);
                    rail.width = tab.width;
                    rail.initial_width = tab.width;
                    rail.target(tab.x - row.bounds().x, now, snap || self.reduce);
                    s.key = Some(work.clone());
                    s.index = Some(*selected);
                    s.width = *pitch;
                    s.initial_width = row.bounds().width;
                    s.pressed = None;
                    s.tip_at = None;
                    // A pending wheel snap may already target the same slot.
                    // Restart from the visible offset when selecting a new tab.
                    s.target(s.value, now, true);
                    s.target(*start as f32 * pitch, now, snap || self.reduce);
                    position(
                        &mut self.content,
                        &mut t.children[0],
                        l,
                        r,
                        AbsoluteOffset {
                            x: Some(s.value),
                            y: None,
                        },
                    );
                }
            }
            _ => {}
        }
    }

    pub(in crate::ui::effects) fn season_input(
        &mut self,
        t: &mut Tree,
        e: &Event,
        l: Layout<'_>,
        c: mouse::Cursor,
        r: &Renderer,
        sh: &mut Shell<'_, M>,
    ) -> mouse::Cursor {
        let s = t.state.downcast_mut::<State>();
        let max = (l.child(0).bounds().width - l.bounds().width).max(0.);
        let apply = |this: &mut Self, child: &mut Tree, offset: f32| {
            position(
                &mut this.content,
                child,
                l,
                r,
                AbsoluteOffset {
                    x: Some(offset),
                    y: None,
                },
            );
        };
        match e {
            Event::Window(iced::window::Event::RedrawRequested(now)) => {
                if let Some(at) = s.tip_at {
                    let deadline = at + std::time::Duration::from_millis(110);
                    if *now < deadline {
                        sh.request_redraw_at(deadline);
                    } else {
                        s.tip_at = None;
                        s.target(
                            ((s.value / s.width).round() * s.width).clamp(0., max),
                            *now,
                            self.reduce,
                        );
                        apply(self, &mut t.children[0], s.value);
                    }
                }
                if s.at.is_some() {
                    s.advance_season(*now, sh);
                    apply(self, &mut t.children[0], s.value);
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta })
                if max > 0. && c.is_over(l.bounds()) =>
            {
                let axis = |x: f32, y: f32| if x.abs() > y.abs() { x } else { y };
                if s.pressed.is_some() {
                    sh.capture_event();
                    return c;
                }
                let now = Instant::now();
                match *delta {
                    mouse::ScrollDelta::Pixels { x, y } => {
                        s.target((s.value - axis(x, y)).clamp(0., max), now, true);
                        s.tip_at = Some(now);
                    }
                    mouse::ScrollDelta::Lines { x, y } => {
                        s.tip_at = None;
                        s.target(
                            ((s.to / s.width - axis(x, y)).round() * s.width).clamp(0., max),
                            now,
                            self.reduce,
                        );
                    }
                }
                apply(self, &mut t.children[0], s.value);
                sh.capture_event();
                sh.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if max > 0. && c.is_over(l.bounds()) =>
            {
                s.pressed = Some(Instant::now());
                s.origin = c.position().unwrap().x;
                s.start = s.value;
                s.failed = false;
                // Keep the exact hit target under the pointer until release,
                // even when a previous wheel gesture is still settling.
                s.at = None;
                if s.tip_at.take().is_some() {
                    s.to = ((s.value / s.width).round() * s.width).clamp(0., max);
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if s.pressed.is_some() => {
                let dx = s.origin - position.x;
                if s.failed || dx.abs() >= 4. {
                    s.failed = true;
                    s.tip_at = None;
                    s.target((s.start + dx).clamp(0., max), Instant::now(), true);
                    apply(self, &mut t.children[0], s.value);
                    sh.request_redraw();
                    sh.capture_event();
                    return mouse::Cursor::Unavailable;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Window(iced::window::Event::Unfocused)
                if s.pressed.take().is_some() =>
            {
                let dragged = std::mem::take(&mut s.failed);
                let target = if dragged {
                    ((s.value / s.width).round() * s.width).clamp(0., max)
                } else {
                    s.to
                };
                if s.value != target {
                    let now = Instant::now();
                    s.target(s.value, now, true);
                    s.target(target, now, self.reduce);
                    apply(self, &mut t.children[0], s.value);
                    sh.request_redraw();
                }
                if dragged {
                    return mouse::Cursor::Unavailable;
                }
            }
            _ => {}
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::{
        Point,
        advanced::clipboard::Null,
        widget::{Row, Space, scrollable},
        window::Event::RedrawRequested,
    };
    use std::time::Duration;

    #[test]
    fn centered_season_keeps_its_place_and_press_stops_inertia() {
        let r = Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let mut tree = Tree::empty();
        for (selected, pitch) in [(2, 60.), (3, 60.), (3, 55.)] {
            let size = Size::new(5. * pitch, 32.);
            let mut row = Row::new();
            for _ in 0..8 {
                row = row.push(Space::new().width(pitch).height(32));
            }
            let mut strip: Element<'_, ()> = motion(
                SeasonScroll {
                    work: "series".into(),
                    selected,
                    pitch,
                    start: selected - 2,
                },
                scrollable(motion(SeasonRail(selected), row))
                    .direction(scrollable::Direction::Horizontal(
                        scrollable::Scrollbar::new(),
                    ))
                    .width(size.width)
                    .height(size.height),
            );
            tree.diff(strip.as_widget());
            let node =
                strip
                    .as_widget_mut()
                    .layout(&mut tree, &r, &layout::Limits::new(Size::ZERO, size));
            let scroll = tree.state.downcast_ref::<State>();
            let rail = tree.children[0].children[0].state.downcast_ref::<State>();
            assert_eq!(rail.at, scroll.at);
            if selected == 2 || pitch == 55. {
                assert_eq!(scroll.at, None);
                assert_eq!(rail.value - scroll.value, 2. * pitch);
                continue;
            }
            let at = scroll.at.unwrap();
            let mut event = |e: Event| {
                strip.as_widget_mut().update(
                    &mut tree,
                    &e,
                    Layout::new(&node),
                    mouse::Cursor::Available(Point::new(30., 16.)),
                    &r,
                    &mut Null,
                    &mut Shell::new(&mut Vec::new()),
                    &Rectangle::with_size(size),
                );
                let scroll = tree.state.downcast_ref::<State>();
                let rail = tree.children[0].children[0].state.downcast_ref::<State>();
                (scroll.value, rail.value)
            };
            let frame = |ms| Event::Window(RedrawRequested(at + Duration::from_millis(ms)));
            let (x, tab) = event(frame(32));
            assert!(x > 0. && x < pitch);
            assert!((tab - x - 2. * pitch).abs() < 0.001);
            event(Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left,
            )));
            assert_eq!(event(frame(300)).0, x);
            event(Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Left,
            )));
            assert_eq!(event(frame(600)).0, pitch);
        }
    }
}
