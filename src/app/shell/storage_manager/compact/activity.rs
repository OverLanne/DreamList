//! Redraw only the loader. It never publishes Tick messages or rebuilds the wizard.
use super::*;
use iced::{
    Color, Length, Rectangle,
    advanced::{Clipboard, Layout, Renderer as _, Widget, layout, mouse, renderer, widget::Tree},
};
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Ring,
    Connector,
    Review(ReviewStyle),
}
pub(super) struct Activity {
    pub kind: Kind,
    pub started: Instant,
    pub animate: bool,
    pub color: Color,
}
impl Kind {
    // Rotate long waits in the renderer, without rebuilding the wizard or
    // scheduling extra ticks. Keep the initial style for reduced motion.
    pub(super) fn phase(self, t: f32) -> (Self, f32) {
        let Self::Review(initial) = self else {
            return (self, 1.);
        };
        const PERIOD: f32 = 5.;
        let cycle = (t / PERIOD) as usize;
        let offset = STYLES.iter().position(|s| *s == initial).unwrap();
        let elapsed = t % PERIOD;
        let fade = if cycle == 0 {
            PERIOD - elapsed
        } else {
            elapsed.min(PERIOD - elapsed)
        };
        (
            Self::Review(STYLES[(offset + cycle) % STYLES.len()]),
            (fade / 0.18).min(1.),
        )
    }
}
impl Activity {
    pub fn element(self) -> Element<'static, Message> {
        Element::new(self)
    }
}
impl Widget<Message, iced::Theme, iced::Renderer> for Activity {
    fn size(&self) -> Size<Length> {
        match self.kind {
            Kind::Ring => Size::new(30.into(), 30.into()),
            Kind::Connector => Size::new(Fill, 4.into()),
            Kind::Review(_) => Size::new(230.into(), 100.into()),
        }
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = self.size();
        layout::atomic(limits, size.width, size.height)
    }
    fn update(
        &mut self,
        _: &mut Tree,
        event: &iced::Event,
        l: Layout<'_>,
        _: mouse::Cursor,
        _: &iced::Renderer,
        _: &mut dyn Clipboard,
        sh: &mut iced::advanced::Shell<'_, Message>,
        v: &Rectangle,
    ) {
        if self.animate
            && l.bounds().intersects(v)
            && let iced::Event::Window(iced::window::Event::RedrawRequested(now)) = event
        {
            sh.request_redraw_at(*now + crate::ui::effects::FRAME_INTERVAL);
        }
    }
    fn draw(
        &self,
        _: &Tree,
        r: &mut iced::Renderer,
        _: &iced::Theme,
        _: &renderer::Style,
        l: Layout<'_>,
        _: mouse::Cursor,
        v: &Rectangle,
    ) {
        let b = l.bounds();
        let Some(clip) = b.intersection(v) else {
            return;
        };
        let t = if self.animate {
            self.started.elapsed().as_secs_f32()
        } else {
            0.75
        };
        let (kind, opacity) = self.kind.phase(t);
        let c = self.color.scale_alpha(opacity);
        let pulse = |x: f32| 0.5 - 0.5 * (TAU * x).cos();
        r.with_layer(clip, |r| {
            let mut tile = |x: f32, y: f32, w: f32, h: f32, a: f32| {
                r.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: b.center_x() + x - w / 2.,
                            y: b.center_y() + y - h / 2.,
                            width: w,
                            height: h,
                        },
                        border: iced::border::rounded(0.5 * w.min(h).min(14.)),
                        ..Default::default()
                    },
                    c.scale_alpha(a.clamp(0., 1.)),
                );
            };
            match kind {
                Kind::Ring => {
                    for i in 0..32 {
                        let k = i as f32 / 32.;
                        let angle = TAU * (t * 1.15 + k);
                        tile(
                            11. * angle.cos(),
                            11. * angle.sin(),
                            3.2,
                            3.2,
                            0.1 + 0.9 * k,
                        );
                    }
                }
                Kind::Connector => {
                    let p = pulse(t / 1.25);
                    tile(0., 0., b.width, 2., 0.2 + p * 0.42);
                    let x = (t / 1.25).fract();
                    for i in 0..16 {
                        let k = i as f32 / 16.;
                        let pos = x * 1.25 - 0.25 * (1. - k);
                        tile((pos - 0.5) * b.width, 0., b.width / 58., 2. + k, k * 0.9);
                    }
                }
                Kind::Review(ReviewStyle::Cascade) => {
                    for i in 0..4 {
                        let u = i as f32;
                        let phase = (t * 0.63 - u * 0.105).rem_euclid(1.);
                        let k = (phase * 5.).min(1.) * ((1. - phase) * 4.).min(1.);
                        let y = u * 21. - 31.5 + 8. * (1. - k);
                        tile(-60., y, 13., 13., k);
                        tile(10., y, 112., 7., 0.16);
                        tile(10. - 56. * (1. - k), y, 112. * k, 7., k * 0.85);
                    }
                }
                Kind::Review(ReviewStyle::Scan) => {
                    let y = 70. * pulse(t * 0.55) - 35.;
                    for i in 0..5 {
                        let line = i as f32 * 15. - 30.;
                        let k = 1. - ((line - y).abs() / 26.).min(1.);
                        tile(-57., line, 9., 9., 0.25 + k * 0.75);
                        tile(9., line, 104., 6., 0.15 + k * 0.6);
                    }
                    tile(0., y, 148., 2., 1.);
                }
                Kind::Review(ReviewStyle::Assemble) => {
                    for i in 0..12 {
                        let x = i % 4;
                        let y = i / 4;
                        let k = pulse(t * 0.56 - i as f32 * 0.046);
                        let offset = 1. - k;
                        let size = 12. + k * 7.;
                        tile(
                            (x as f32 - 1.5) * (23. + 24. * offset),
                            (y as f32 - 1.) * (23. + 15. * offset),
                            size,
                            size,
                            0.15 + k * 0.85,
                        );
                    }
                }
            }
        })
    }
}
