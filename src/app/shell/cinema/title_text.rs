//! Interpolate the two text runs between their measured read and edit layouts.
//! Both scrollables clip their own children, so a single front layer paints the
//! travelling text. Only the real controls exist outside the transition.
use super::{Message, labels, part, tokens};
use iced::{
    Color, Element, Length, Rectangle, Renderer, Size, Theme,
    advanced::{
        Layout, Renderer as _, Widget, layout, mouse, renderer,
        text::{self, Renderer as _},
        widget::Tree,
    },
};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy)]
struct Slot {
    bounds: Rectangle,
    viewport: Rectangle,
    input: Option<Rectangle>,
}

#[derive(Clone, Default)]
pub(super) struct Anchors(Rc<[[Cell<Option<Slot>>; 2]; 2]>);

impl Anchors {
    pub(super) fn wrap<'a>(
        &self,
        p: f32,
        editing: bool,
        description: bool,
        child: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        if p <= 0. || p >= 1. {
            return child.into();
        }
        Element::new(Measure {
            anchors: self.clone(),
            editing,
            description,
            child: child.into(),
        })
    }

    pub(super) fn overlay<'a>(
        &self,
        p: f32,
        name: &'a str,
        description: &'a str,
    ) -> Element<'a, Message> {
        Element::new(Travel {
            anchors: self.clone(),
            p,
            content: [name, description],
        })
    }
}

struct Measure<'a> {
    anchors: Anchors,
    editing: bool,
    description: bool,
    child: Element<'a, Message>,
}

impl Widget<Message, Theme, Renderer> for Measure<'_> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child));
    }
    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.child
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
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
        self.anchors.0[self.description as usize][self.editing as usize].set(Some(Slot {
            bounds: layout.bounds(),
            viewport: *viewport,
            input: layout.children().nth(1).map(|child| child.bounds()),
        }));
    }
}

struct Travel<'a> {
    anchors: Anchors,
    p: f32,
    content: [&'a str; 2],
}

fn tween(from: Rectangle, to: Rectangle, t: f32) -> Rectangle {
    let mix = |a: f32, b: f32| a + (b - a) * t;
    Rectangle {
        x: mix(from.x, to.x),
        y: mix(from.y, to.y),
        width: mix(from.width, to.width),
        height: mix(from.height, to.height),
    }
}

impl Widget<Message, Theme, Renderer> for Travel<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let ink = theme.palette().text;
        let normal = renderer.default_size().0;
        for (i, [view, edit]) in self.anchors.0.iter().enumerate() {
            // Consume measurements: a row culled by a scrollable on the next
            // draw must never inherit the previous frame's position.
            let (from, to) = (view.take(), edit.take());
            let title = i == 0;
            let s = if title {
                part(self.p, 0.045, 0.75)
            } else {
                part(self.p, 0.15, 0.87)
            };
            let frame = part(s, 0.60, 1.);
            let start = from.map(|row| row.bounds);
            let end = to.and_then(|row| row.input).map(|input| input.shrink(7.));
            let (bounds, opacity, clip) = match (from, to, start, end) {
                (Some(a), Some(b), Some(x), Some(y)) => {
                    (tween(x, y, s), 1., tween(a.viewport, b.viewport, s))
                }
                (None, Some(b), _, Some(y)) => (y, frame, b.viewport),
                // Secondary editor tabs have no destination field. Finish
                // fading the two read-only lines before those tabs arrive.
                (Some(a), _, Some(x), _) => (x, 1. - part(self.p, 0., 0.30), a.viewport),
                _ => continue,
            };
            let Some(clip) = clip.intersection(viewport) else {
                continue;
            };
            renderer.with_layer(clip, |renderer| {
                if frame > 0.
                    && let Some(row) = to
                    && let Some(input) = row.input
                {
                    let style = tokens::input(theme, iced::widget::text_input::Status::Active);
                    let shift = bounds.position() - input.shrink(7.).position();
                    let label = if title {
                        labels::NAZVANIE
                    } else {
                        labels::OPISANIE
                    };
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: input + shift,
                            border: iced::Border {
                                color: style.border.color.scale_alpha(frame),
                                ..style.border
                            },
                            ..Default::default()
                        },
                        style.background.scale_alpha(frame),
                    );
                    // Avoid crossing the tab strip above the title as the
                    // input rises. Reveal its caption once there is room.
                    let label_alpha = if title { part(s, 0.88, 1.) } else { frame };
                    if label_alpha > 0. {
                        paint(
                            renderer,
                            label,
                            row.bounds + shift,
                            clip,
                            ink.scale_alpha(label_alpha),
                            12.,
                            false,
                            1.3,
                        );
                    }
                }
                if opacity > 0. && !self.content[i].is_empty() {
                    let size = if title { 30. } else { 15. };
                    let line = if title { 1.3 } else { 1.55 - 0.25 * s };
                    paint(
                        renderer,
                        self.content[i],
                        bounds,
                        clip,
                        ink.scale_alpha(opacity),
                        size + (normal - size) * s,
                        title && s < 0.72,
                        line,
                    );
                }
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint(
    renderer: &mut Renderer,
    value: &str,
    bounds: Rectangle,
    clip: Rectangle,
    color: Color,
    size: f32,
    bold: bool,
    line: f32,
) {
    let Some(clip) = bounds.intersection(&clip) else {
        return;
    };
    renderer.fill_text(
        text::Text {
            // Only a few lines fit in the panel. Avoid reshaping an entire
            // imported synopsis on every frame of the transition.
            content: value[..value.floor_char_boundary(8192)].to_owned(),
            bounds: bounds.size(),
            size: size.into(),
            line_height: line.into(),
            font: iced::Font {
                weight: if bold {
                    iced::font::Weight::Bold
                } else {
                    iced::font::Weight::Normal
                },
                ..crate::ui::fonts::FAMILY
            },
            align_x: Default::default(),
            align_y: iced::alignment::Vertical::Top,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::Word,
        },
        bounds.position(),
        color,
        clip,
    );
}
