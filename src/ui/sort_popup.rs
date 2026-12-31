//! A local, lazily built popover. Only the trigger participates in list layout.
use super::{effects, motion::Transition};
use iced::{
    Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, overlay, renderer,
        widget::{Operation, Tree, tree},
    },
};
use std::time::Instant;

pub(crate) type Content<'a, M> = Box<dyn Fn() -> Element<'a, M> + 'a>;

/// Removing the builder (e.g. for a modal) immediately removes any outgoing overlay.
pub fn anchored<'a, M: Clone + 'a>(
    trigger: Element<'a, M>,
    panel: Option<Content<'a, M>>,
    open: bool,
    dismiss: M,
    reduce: bool,
) -> Element<'a, M> {
    anchored_with_header(trigger, panel, open, dismiss, reduce, 0.)
}

/// Keep a persistent navigation bar clickable while dismissing this popover.
pub(crate) fn anchored_with_header<'a, M: Clone + 'a>(
    trigger: Element<'a, M>,
    panel: Option<Content<'a, M>>,
    open: bool,
    dismiss: M,
    reduce: bool,
    header_height: f32,
) -> Element<'a, M> {
    Element::new(Anchor {
        trigger,
        open: open && panel.is_some(),
        reduce,
        builder: panel,
        panel: None,
        dismiss,
        header_height,
    })
}

struct Anchor<'a, M> {
    trigger: Element<'a, M>,
    builder: Option<Content<'a, M>>,
    panel: Option<Element<'a, M>>,
    open: bool,
    dismiss: M,
    reduce: bool,
    header_height: f32,
}

#[derive(Default)]
struct Reveal {
    open: bool,
    progress: Transition,
    last: Option<Instant>,
    dismissed: bool,
    base_pressed: bool,
}

impl Reveal {
    fn target(&mut self, open: bool, reduce: bool) {
        if self.open != open || reduce && self.progress.active() {
            self.open = open;
            self.dismissed = false;
            if open {
                self.progress.target(1., 0.205, reduce);
            } else {
                self.progress.target_symmetric(0., 0.148, reduce);
            }
            self.last = self.progress.active().then(Instant::now);
        }
    }

    fn tick(&mut self, now: Instant) {
        if let Some(last) = self.last {
            self.progress
                .tick(now.saturating_duration_since(last).as_secs_f32());
            self.last = self.progress.active().then_some(now);
        }
    }

    fn visible(&self) -> bool {
        self.open || self.progress.active()
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Anchor<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Reveal>()
    }
    fn state(&self) -> tree::State {
        let mut reveal = Reveal::default();
        reveal.target(self.open, self.reduce);
        tree::State::new(reveal)
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.trigger), Tree::empty()]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.children[0].diff(&self.trigger);
        let reveal = tree.state.downcast_mut::<Reveal>();
        if reveal.open != self.open || self.builder.is_none() {
            // Do not carry a pressed menu item over to the next opening.
            tree.children[1] = Tree::empty();
        }
        reveal.target(self.open, self.reduce || self.builder.is_none());
    }
    fn size(&self) -> Size<Length> {
        self.trigger.as_widget().size()
    }
    fn layout(&mut self, t: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.trigger
            .as_widget_mut()
            .layout(&mut t.children[0], r, limits)
    }
    fn update(
        &mut self,
        t: &mut Tree,
        event: &Event,
        l: Layout<'_>,
        cursor: mouse::Cursor,
        r: &Renderer,
        cb: &mut dyn Clipboard,
        sh: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.trigger.as_widget_mut().update(
            &mut t.children[0],
            event,
            l,
            cursor,
            r,
            cb,
            sh,
            viewport,
        );
    }
    fn draw(
        &self,
        t: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        l: Layout<'_>,
        c: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.trigger
            .as_widget()
            .draw(&t.children[0], r, theme, style, l, c, viewport);
    }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        self.trigger
            .as_widget_mut()
            .operate(&mut t.children[0], l, r, op);
    }
    fn mouse_interaction(
        &self,
        t: &Tree,
        l: Layout<'_>,
        c: mouse::Cursor,
        v: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        self.trigger
            .as_widget()
            .mouse_interaction(&t.children[0], l, c, v, r)
    }
    fn overlay<'b>(
        &'b mut self,
        t: &'b mut Tree,
        l: Layout<'b>,
        r: &Renderer,
        v: &Rectangle,
        tr: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let reveal = t.state.downcast_mut::<Reveal>();
        if !reveal.visible() {
            return self
                .trigger
                .as_widget_mut()
                .overlay(&mut t.children[0], l, r, v, tr);
        }
        let build = self.builder.as_ref()?;
        let tree = &mut t.children[1];
        let panel = self.panel.get_or_insert_with(|| {
            // The overlay is built after Shell::view has left its motion scope.
            let panel = effects::scoped(self.reduce, build);
            tree.diff(&panel);
            panel
        });
        Some(overlay::Element::new(Box::new(Panel {
            trigger: l.bounds() + tr,
            content: panel.as_widget_mut(),
            tree,
            reveal,
            dismiss: &self.dismiss,
            header_height: self.header_height,
        })))
    }
}

struct Panel<'a, M> {
    trigger: Rectangle,
    content: &'a mut dyn Widget<M, Theme, Renderer>,
    tree: &'a mut Tree,
    reveal: &'a mut Reveal,
    dismiss: &'a M,
    header_height: f32,
}

fn position(anchor: Rectangle, size: Size, window: Size) -> Point {
    let below = anchor.y + anchor.height + 6.;
    let above = anchor.y - size.height - 6.;
    let y = if below + size.height > window.height && above >= 0. {
        above
    } else {
        below
    };
    Point::new(
        anchor.x.clamp(0., (window.width - size.width).max(0.)),
        y.clamp(0., (window.height - size.height).max(0.)),
    )
}

impl<M> Panel<'_, M> {
    fn clip(&self, bounds: Rectangle) -> Rectangle {
        let height = bounds.height * self.reveal.progress.value();
        let y = if bounds.y < self.trigger.y {
            bounds.y + bounds.height - height
        } else {
            bounds.y
        };
        Rectangle {
            y,
            height,
            ..bounds
        }
    }
}

impl<M: Clone> overlay::Overlay<M, Theme, Renderer> for Panel<'_, M> {
    fn layout(&mut self, r: &Renderer, window: Size) -> layout::Node {
        let node = self
            .content
            .layout(self.tree, r, &layout::Limits::new(Size::ZERO, window));
        let origin = position(self.trigger, node.size(), window);
        node.move_to(origin)
    }
    fn draw(
        &self,
        r: &mut Renderer,
        t: &Theme,
        s: &renderer::Style,
        l: Layout<'_>,
        c: mouse::Cursor,
    ) {
        let clip = self.clip(l.bounds());
        if clip.height > 0. {
            r.with_layer(clip, |r| self.content.draw(self.tree, r, t, s, l, c, &clip));
        }
    }
    fn operate(&mut self, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        if self.reveal.open {
            self.content.operate(self.tree, l, r, op);
        }
    }
    fn update(
        &mut self,
        e: &Event,
        l: Layout<'_>,
        cursor: mouse::Cursor,
        r: &Renderer,
        cb: &mut dyn Clipboard,
        sh: &mut Shell<'_, M>,
    ) {
        if let Event::Window(iced::window::Event::RedrawRequested(now)) = e {
            self.reveal.tick(*now);
            if !self.reveal.visible() {
                // The trigger may have its own tooltip. Discard the old overlay layout.
                sh.invalidate_layout();
                return;
            }
            if self.reveal.progress.active() {
                sh.request_redraw();
            }
        }
        let wheel = matches!(e, Event::Mouse(mouse::Event::WheelScrolled { .. }));
        let press = matches!(
            e,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(iced::touch::Event::FingerPressed { .. })
        );
        let clip = self.clip(l.bounds());
        let inside = cursor.is_over(clip);
        let header = cursor
            .position()
            .is_some_and(|p| (0.0..self.header_height).contains(&p.y));
        // The trigger and navigation live in the base tree. Let them finish their gesture
        // even when a drag ends over the menu, where iced hides the base cursor.
        match e {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(iced::touch::Event::FingerPressed { .. }) => {
                self.reveal.base_pressed = !inside && (header || cursor.is_over(self.trigger));
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(
                iced::touch::Event::FingerLifted { .. } | iced::touch::Event::FingerLost { .. },
            ) if std::mem::take(&mut self.reveal.base_pressed) => return,
            _ => {}
        }
        if self.reveal.open && (wheel || (press && !inside && !cursor.is_over(self.trigger))) {
            if !self.reveal.dismissed {
                sh.publish(self.dismiss.clone());
                self.reveal.dismissed = true;
            }
            // A navigation click should both dismiss the menu and reach its
            // button. Continue consuming wheel events and clicks on the map.
            if wheel || !header {
                sh.capture_event();
            }
            return;
        }
        if self.reveal.open && !self.reveal.dismissed {
            let c = if inside {
                cursor
            } else {
                mouse::Cursor::Unavailable
            };
            self.content.update(self.tree, e, l, c, r, cb, sh, &clip);
        }
        if inside
            && matches!(
                e,
                Event::Mouse(
                    mouse::Event::ButtonPressed(_)
                        | mouse::Event::ButtonReleased(_)
                        | mouse::Event::WheelScrolled { .. }
                ) | Event::Touch(_)
            )
        {
            sh.capture_event();
        }
        effects::pace(e, sh);
    }
    fn mouse_interaction(
        &self,
        l: Layout<'_>,
        c: mouse::Cursor,
        r: &Renderer,
    ) -> mouse::Interaction {
        let clip = self.clip(l.bounds());
        if !c.is_over(clip) {
            return mouse::Interaction::None;
        }
        if !self.reveal.open {
            return mouse::Interaction::Idle;
        }
        self.content
            .mouse_interaction(self.tree, l, c, &clip, r)
            .max(mouse::Interaction::Idle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::{advanced::clipboard::Null, widget::Space};
    use std::{cell::Cell, time::Duration};

    #[test]
    fn interruptible_reveal_stops_requesting_frames() {
        let mut state = Reveal::default();
        state.target(true, false);
        state.tick(state.last.unwrap() + Duration::from_millis(50));
        let partial = state.progress.value();
        assert!(partial > 0. && partial < 1.);
        state.target(false, false);
        assert_eq!(state.progress.value(), partial);
        state.tick(state.last.unwrap() + Duration::from_millis(64));
        assert!(state.progress.value() < partial);
        state.target(true, false);
        state.tick(state.last.unwrap() + Duration::from_millis(210));
        assert!(state.visible() && state.last.is_none());
        state.target(false, false);
        state.tick(state.last.unwrap() + Duration::from_millis(160));
        assert!(!state.visible() && state.last.is_none());
        state.target(true, true);
        assert!(state.visible() && state.last.is_none());
        state.target(false, false);
        state.target(false, true);
        assert!(!state.visible() && state.last.is_none());
    }

    #[test]
    fn header_press_dismisses_the_menu_and_activates_navigation_in_one_click() {
        let renderer = Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let window = Rectangle::with_size(Size::new(340., 240.));
        let limits = layout::Limits::new(Size::ZERO, window.size());
        let mut button: Element<'_, u8> = iced::widget::button(Space::new())
            .width(100)
            .height(44)
            .on_press(2)
            .into();
        let mut button_tree = Tree::new(&button);
        let button_node = button
            .as_widget_mut()
            .layout(&mut button_tree, &renderer, &limits);
        for (point, event, captured) in [
            (
                Point::new(20., 22.),
                mouse::Event::ButtonPressed(mouse::Button::Left),
                false,
            ),
            (
                Point::new(20., 22.),
                mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Lines { x: 0., y: 1. },
                },
                true,
            ),
            (
                Point::new(20., 64.),
                mouse::Event::ButtonPressed(mouse::Button::Left),
                true,
            ),
        ] {
            let mut popup = anchored_with_header(
                Space::new().width(40).height(40).into(),
                Some(Box::new(|| Space::new().width(100).height(90).into())),
                true,
                1u8,
                true,
                64.,
            );
            let mut tree = Tree::new(&popup);
            let node = popup
                .as_widget_mut()
                .layout(&mut tree, &renderer, &limits)
                .move_to(Point::new(120., 75.));
            let mut overlay = popup
                .as_widget_mut()
                .overlay(
                    &mut tree,
                    Layout::new(&node),
                    &renderer,
                    &window,
                    Vector::ZERO,
                )
                .unwrap();
            let layer = overlay.as_overlay_mut();
            let panel = layer.layout(&renderer, window.size());
            let mut messages = Vec::new();
            let cursor = mouse::Cursor::Available(point);
            let mut shell = Shell::new(&mut messages);
            let event = Event::Mouse(event);
            layer.update(
                &event,
                Layout::new(&panel),
                cursor,
                &renderer,
                &mut Null,
                &mut shell,
            );
            assert_eq!(shell.is_event_captured(), captured);
            if captured {
                assert_eq!(messages, [1]);
                continue;
            }
            for e in [
                event,
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            ] {
                button.as_widget_mut().update(
                    &mut button_tree,
                    &e,
                    Layout::new(&button_node),
                    cursor,
                    &renderer,
                    &mut Null,
                    &mut Shell::new(&mut messages),
                    &window,
                );
            }
            assert_eq!(messages, [1, 2]);
        }
    }

    #[test]
    fn anchored_panel_is_lazy_translated_and_consumes_pointer_input() {
        let renderer = Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let window = Rectangle::with_size(Size::new(340., 240.));
        let builds = Cell::new(0);
        let make = |open| {
            anchored(
                Space::new().width(40).height(40).into(),
                Some(Box::new(|| {
                    builds.set(builds.get() + 1);
                    crate::ui::control::button(Space::new())
                        .width(190)
                        .height(90)
                        .on_press(7u8)
                        .into()
                })),
                open,
                9u8,
                true,
            )
        };
        let mut popup = make(false);
        let mut tree = Tree::new(&popup);
        let node = popup
            .as_widget_mut()
            .layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, window.size()),
            )
            .move_to(Point::new(50., 100.));
        let layout = Layout::new(&node);
        let tr = Vector::new(0., -60.);
        assert!(
            popup
                .as_widget_mut()
                .overlay(&mut tree, layout, &renderer, &window, tr)
                .is_none()
        );
        assert_eq!(builds.get(), 0);
        popup = make(true);
        tree.diff(&popup);
        let mut messages = vec![];
        let _ = effects::take_press();
        for (point, event, expected) in [
            (
                Point::new(55., 45.),
                mouse::Event::ButtonPressed(mouse::Button::Left),
                false,
            ),
            // Release over the first option after a drag from the trigger.
            // The base must receive this release without activating the option.
            (
                Point::new(55., 95.),
                mouse::Event::ButtonReleased(mouse::Button::Left),
                false,
            ),
            (
                Point::new(55., 95.),
                mouse::Event::ButtonPressed(mouse::Button::Left),
                true,
            ),
            (
                Point::new(55., 95.),
                mouse::Event::ButtonReleased(mouse::Button::Left),
                true,
            ),
            (
                Point::new(4., 10.),
                mouse::Event::ButtonPressed(mouse::Button::Left),
                true,
            ),
        ] {
            let mut overlay = popup
                .as_widget_mut()
                .overlay(&mut tree, layout, &renderer, &window, tr)
                .unwrap();
            let layer = overlay.as_overlay_mut();
            let panel = layer.layout(&renderer, window.size());
            assert_eq!(panel.bounds().position(), Point::new(50., 86.));
            let mut shell = Shell::new(&mut messages);
            layer.update(
                &Event::Mouse(event),
                Layout::new(&panel),
                mouse::Cursor::Available(point),
                &renderer,
                &mut Null,
                &mut shell,
            );
            assert_eq!(shell.is_event_captured(), expected);
        }
        assert_eq!(messages, [7, 9]);
        assert!(
            effects::take_press().is_none(),
            "reduced motion skips the press spring"
        );
        assert_eq!(builds.get(), 1);
        assert_eq!(
            position(
                Rectangle::new(Point::new(300., 210.), Size::new(40., 30.)),
                Size::new(190., 90.),
                window.size()
            ),
            Point::new(150., 114.)
        );
    }
}
