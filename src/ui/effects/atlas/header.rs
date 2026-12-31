//! The two pages keep their own widget trees and scroll positions. Only the
//! paint pass shares a clock, including on the outgoing (input-frozen) page.
use super::smooth;
use crate::ui::{icons::Icon, theme};
use iced::{
    Color, Rectangle, Renderer, Theme, Vector,
    advanced::{
        Renderer as _, renderer,
        svg::{Renderer as _, Svg},
    },
};
use std::cell::Cell;

#[derive(Clone, Copy)]
pub enum Piece {
    List,
    Title,
    Arrow(Vector),
    Tabs,
    Tab { selected: bool },
    Tool(Icon),
    Search,
}

#[derive(Clone, Copy)]
pub(in crate::ui::effects) struct Frame {
    pub p: f32,
    pub directory: bool,
    pub page: Rectangle,
    pub tabs: Rectangle,
}

thread_local! {
    static CURRENT: Cell<Option<Frame>> = const {Cell::new(None)};
}

pub(in crate::ui::effects) fn scoped(frame: Frame, draw: impl FnOnce()) {
    let old = CURRENT.replace(Some(frame));
    draw();
    CURRENT.set(old);
}
pub(in crate::ui::effects) fn current() -> Option<Frame> {
    CURRENT.get()
}

pub(in crate::ui::effects) fn ease(p: f32, start: f32, end: f32) -> f32 {
    smooth((p - start) / (end - start))
}

impl Frame {
    fn tab(self, right: f32) -> f32 {
        // Stagger only the visible strip, even halfway through a long scroller.
        let distance = (self.tabs.x + self.tabs.width - right).max(0.);
        let delay = 0.275 * (distance / self.tabs.width.max(500.)).min(1.);
        ease(self.p, 0.03 + delay, 0.34 + delay)
    }
    fn travel(self) -> Vector {
        let x = if self.directory { 1. } else { 0. } - ease(self.p, 0.04, 0.99);
        Vector::new((x * self.page.width * 1.11).round(), 0.)
    }

    pub(in crate::ui::effects) fn draw(
        self,
        part: Piece,
        r: &mut Renderer,
        t: &Theme,
        layout: iced::advanced::Layout<'_>,
        viewport: Rectangle,
        paint: impl FnOnce(&mut Renderer, Option<Color>),
    ) {
        let b = layout.bounds();
        let p = self.p;
        let title = ease(p, 0.12, 0.66);
        let muted = theme::muted(theme::light(t));
        let field = theme::input(t, iced::widget::text_input::Status::Active);
        let pill = |r: &mut Renderer, bounds, radius, color: Color| {
            r.fill_quad(
                renderer::Quad {
                    bounds,
                    border: iced::border::rounded(radius),
                    ..Default::default()
                },
                color,
            )
        };
        match part {
            Piece::List => {
                let shift = self.travel();
                if let Some(clip) = (b + shift).intersection(&viewport) {
                    r.with_layer(clip, |r| r.with_translation(shift, |r| paint(r, None)));
                }
            }
            Piece::Title => {
                let v = title - if self.directory { 1. } else { 0. };
                if v.abs() < 1.
                    && let Some(clip) = b.intersection(&viewport)
                {
                    r.with_layer(clip, |r| {
                        r.with_translation(Vector::new(0., -v * 30.), |r| {
                            paint(r, Some(t.palette().text.scale_alpha(1. - v.abs())))
                        })
                    });
                }
            }
            Piece::Arrow(offset) => {
                // One chevron travels between the two different label widths.
                if self.directory {
                    let rect = b + offset * (1. - title);
                    pill(r, rect, 12., muted.scale_alpha(0.15));
                    // Tiny-skia's SVG pipeline only supports axis-aligned
                    // transforms. Rotate the path inside its viewBox there.
                    let arrow = match r {
                        Renderer::Primary(_) => Svg::new(Icon::ChevronDown.handle())
                            .rotation(std::f32::consts::TAU * title),
                        Renderer::Secondary(_) => software_arrow(title),
                    };
                    r.draw_svg(arrow.color(muted), rect.shrink(4.), rect);
                }
            }
            Piece::Tabs => {
                if !theme::light(t) {
                    pill(
                        r,
                        b.expand(4.),
                        14.,
                        Color::BLACK.scale_alpha(0.32 * (1. - ease(p, 0.03, 0.44))),
                    );
                }
                if let Some(tabs) = b.intersection(&viewport) {
                    scoped(Self { tabs, ..self }, || paint(r, None));
                }
            }
            Piece::Tab { selected } => {
                let k = self.tab(b.x + b.width);
                if k >= 1. {
                    return;
                }
                let alpha = 1. - k;
                let ink = if selected { t.palette().text } else { muted };
                r.with_translation(Vector::new(0., -19. * k), |r| {
                    super::super::zoom(r, b, 1. - 0.12 * k, |r| {
                        if selected {
                            let bg = if theme::light(t) {
                                theme::selected_fill(t, false, 0.)
                            } else {
                                Color::from_rgb8(43, 44, 51)
                            };
                            r.fill_quad(
                                renderer::Quad {
                                    bounds: b,
                                    border: iced::border::rounded(11.),
                                    shadow: iced::Shadow {
                                        color: if theme::light(t) {
                                            Color::TRANSPARENT
                                        } else {
                                            Color::BLACK.scale_alpha(0.25 * alpha)
                                        },
                                        offset: Vector::new(0., 2.),
                                        blur_radius: 6.,
                                    },
                                    ..Default::default()
                                },
                                bg.scale_alpha(alpha),
                            );
                            let marker = Rectangle {
                                x: b.center_x() - 14.,
                                y: b.y + b.height - 4.,
                                width: 28.,
                                height: 3.,
                            };
                            let primary = theme::highlight(t).scale_alpha(alpha);
                            r.fill_quad(
                                renderer::Quad {
                                    bounds: marker,
                                    border: iced::border::rounded(1.5),
                                    shadow: iced::Shadow {
                                        color: primary.scale_alpha(0.5),
                                        offset: Vector::new(0., -2.),
                                        blur_radius: 9.,
                                    },
                                    ..Default::default()
                                },
                                primary,
                            );
                        }
                        paint(r, Some(ink.scale_alpha(alpha)))
                    });
                });
            }
            Piece::Tool(icon) => {
                let bud = ease(p, 0.05, 0.29);
                let merge = ease(p, 0.24, 0.55);
                let alpha = 1. - ease(p, 0.53, 0.64);
                if alpha == 0. {
                    return;
                }
                let target = self.page.x + self.page.width - 42.;
                let center = b.center_x() + (target - b.center_x()) * merge;
                let d = b.height * (1. - 0.52 * bud);
                let circle = Rectangle {
                    x: center - d / 2.,
                    y: b.center_y() + (self.page.y + 42. - b.center_y()) * merge - d / 2.,
                    width: d,
                    height: d,
                };
                let mut border = field.border.rounded(8. + 12. * bud);
                border.color = border.color.scale_alpha(bud * alpha);
                if let iced::Background::Color(bg) = field.background {
                    let base = theme::surface(t);
                    let mix = |a: f32, b: f32| a + (b - a) * bud;
                    r.fill_quad(
                        renderer::Quad {
                            bounds: circle,
                            border,
                            ..Default::default()
                        },
                        Color::from_rgba(
                            mix(base.r, bg.r),
                            mix(base.g, bg.g),
                            mix(base.b, bg.b),
                            alpha,
                        ),
                    );
                }
                let visible = 1. - ease(p, 0.04, 0.21);
                if visible > 0. {
                    r.draw_svg(
                        Svg::new(icon.handle())
                            .color(t.palette().text)
                            .opacity(visible),
                        circle.shrink(d / 4.),
                        circle,
                    );
                }
            }
            Piece::Search => {
                let spread = ease(p, 0.5, 0.84);
                let alpha = ease(p, 0.49, 0.57);
                if alpha == 0. {
                    return;
                }
                let width = 19. + (b.width - 19.) * spread;
                let height = 19. + (b.height - 19.) * spread;
                let bounds = Rectangle {
                    x: b.x + b.width - width - 10.5 * (1. - spread),
                    y: b.center_y() - height / 2.,
                    width,
                    height,
                };
                // Nested input layers own their own clips. Reveal the actual
                // query and scope together only after the field reaches them.
                let ink = ease(p, 0.84, 1.);
                if ink > 0.
                    && let Some(clip) = bounds.intersection(&viewport)
                {
                    r.with_layer(clip, |r| paint(r, None));
                }
                if ink < 1.
                    && let iced::Background::Color(bg) = field.background
                {
                    let mut border = field.border.rounded(12. + 10. * (1. - spread));
                    border.color = border.color.scale_alpha(alpha * (1. - ink));
                    r.with_layer(bounds, |r| {
                        r.fill_quad(
                            renderer::Quad {
                                bounds,
                                border,
                                ..Default::default()
                            },
                            bg.scale_alpha(alpha * (1. - ink)),
                        )
                    });
                }
            }
        }
    }
}

fn software_arrow(title: f32) -> Svg {
    use iced::advanced::svg::Handle;
    use std::sync::OnceLock;
    static ARROWS: [OnceLock<Handle>; 60] = [const { OnceLock::new() }; 60];
    let i = (title * 60.).round() as usize % 60;
    let handle = ARROWS[i].get_or_init(|| Handle::from_memory(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path transform="rotate({} 12 12)" d="m6 9 6 6 6-6" stroke="white" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#,i*6
    ).into_bytes()));
    Svg::new(handle.clone())
}

pub fn scrollbar(
    t: &Theme,
    status: iced::widget::scrollable::Status,
) -> iced::widget::scrollable::Style {
    let mut style = iced::widget::scrollable::default(t, status);
    if current().is_some() {
        for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
            rail.scroller.background = Color::TRANSPARENT.into();
            rail.scroller.border.color = Color::TRANSPARENT;
            rail.background = None;
        }
    }
    style
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_leave_from_the_right_and_lists_do_not_collide() {
        let mut frame = Frame {
            p: 0.,
            directory: false,
            page: Rectangle::with_size(iced::Size::new(900., 640.)),
            tabs: Rectangle {
                x: 1000.,
                y: 0.,
                width: 500.,
                height: 40.,
            },
        };
        assert_eq!(frame.travel().x, 0.);
        for n in 0..=100 {
            frame.p = n as f32 / 100.;
            let directory = Frame {
                directory: true,
                ..frame
            };
            assert!(frame.travel().x + frame.page.width <= directory.travel().x);
            assert!(frame.tab(1500.) >= frame.tab(1400.) && frame.tab(1400.) >= frame.tab(1200.));
            if n == 15 {
                assert!(frame.tab(1500.) > frame.tab(1400.));
                assert_eq!(frame.tab(1200.), 0.);
            }
            if n == 100 {
                assert_eq!(directory.travel().x, 0.);
                assert_eq!(frame.tab(1000.), 1.);
            }
        }
    }
}
