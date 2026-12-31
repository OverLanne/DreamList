//! Decorative layers only. Animation never sends an application message or triggers layout.
use super::{Message, Style};
use crate::ui::theme::accent;
use iced::{
    Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget,
        image::{self, Renderer as _},
        layout, mouse, renderer,
        svg::{Handle, Renderer as _, Svg},
        widget::{Tree, tree},
    },
};
use std::{
    f32::consts::TAU,
    sync::{LazyLock, OnceLock},
    time::{Duration, Instant},
};

pub(super) fn background(style: Style, light: bool, animate: bool) -> Element<'static, Message> {
    Element::new(Art {
        style,
        light,
        animate,
        backdrop: true,
        cosmos: false,
    })
}

pub(super) fn cosmos(light: bool, animate: bool) -> Element<'static, Message> {
    Element::new(Art {
        style: Style::Orbit,
        light,
        animate,
        backdrop: true,
        cosmos: true,
    })
}

pub(super) fn emblem(style: Style, light: bool, animate: bool) -> Element<'static, Message> {
    Element::new(Art {
        style,
        light,
        animate,
        backdrop: false,
        cosmos: false,
    })
}

struct Art {
    style: Style,
    light: bool,
    animate: bool,
    backdrop: bool,
    cosmos: bool,
}

#[derive(Default)]
struct MotionClock {
    phase: Duration,
    last: Option<Instant>,
}

impl MotionClock {
    fn advance(&mut self, now: Instant) {
        if let Some(last) = self.last.replace(now) {
            // A suspended window may receive no redraw event on focus loss.
            // Never catch up a whole sleep interval in one visible frame.
            self.phase += now
                .saturating_duration_since(last)
                .min(Duration::from_millis(100));
        }
    }
}

impl Widget<Message, Theme, Renderer> for Art {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<MotionClock>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(MotionClock::default())
    }

    fn diff(&self, tree: &mut Tree) {
        if !self.animate {
            tree.state.downcast_mut::<MotionClock>().last = None;
        }
    }

    fn size(&self) -> Size<Length> {
        if self.backdrop {
            Size::new(Length::Fill, Length::Fill)
        } else if self.style == Style::Orbit {
            Size::new(280.into(), 153.into())
        } else {
            Size::new(190.into(), 80.into())
        }
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let size = self.size();
        layout::Node::new(limits.resolve(size.width, size.height, Size::ZERO))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let Event::Window(iced::window::Event::RedrawRequested(now)) = event else {
            return;
        };
        let clock = tree.state.downcast_mut::<MotionClock>();
        if !self.animate || !layout.bounds().intersects(viewport) {
            clock.last = None;
            return;
        }
        clock.advance(*now);
        // Both layers share the event timestamp. Only the background requests frames.
        if self.backdrop {
            shell.request_redraw_at(*now + Duration::from_millis(33));
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let Some(clip) = b.intersection(viewport) else {
            return;
        };
        let t = tree.state.downcast_ref::<MotionClock>().phase.as_secs_f32();
        let palette = Palette::get(self.light);
        let mint = palette.mint;
        r.with_layer(clip, |r| {
            if self.backdrop {
                self.sky(r, b, palette, t);
            } else if self.style == Style::Orbit {
                orbit(r, b.center(), palette, theme.palette().background, t);
            } else {
                let mut center = b.center();
                let width = if self.style == Style::Archive {
                    center.y += 2. * t.sin();
                    let cards = centered(center, 118., 76.);
                    r.draw_svg(Svg::from(&*CARDS).color(mint), cards, cards);
                    center.y += 5.;
                    70.
                } else {
                    167.
                };
                let digits = centered(center, width, width * 0.4);
                r.draw_svg(Svg::from(&*CODE).color(mint), digits, digits);
            }
        });
    }
}

fn centered(center: Point, width: f32, height: f32) -> Rectangle {
    Rectangle {
        x: center.x - width / 2.,
        y: center.y - height / 2.,
        width,
        height,
    }
}

fn disc(r: &mut Renderer, p: Point, radius: f32, color: Color) {
    r.fill_quad(
        renderer::Quad {
            bounds: centered(p, 2. * radius, 2. * radius),
            border: iced::Border::default().rounded(radius),
            snap: false,
            ..Default::default()
        },
        color,
    );
}

// A small immutable falloff texture scales smoothly even on large Retina windows.
// Keep it independent of the window size to avoid multi-megapixel SVG cache entries.
fn falloff(color: Color) -> image::Handle {
    const N: u32 = 128;
    let mut pixels = Vec::with_capacity((N * N * 4) as usize);
    let coord = |v: u32| 2. * v as f32 / (N - 1) as f32 - 1.;
    for y in 0..N {
        for x in 0..N {
            let f = (1. - coord(x).powi(2) - coord(y).powi(2)).max(0.);
            pixels.extend(color.scale_alpha(f * f * f).into_rgba8());
        }
    }
    image::Handle::from_rgba(N, N, pixels)
}

// The three orbits never change shape. A bounded texture avoids a fresh
// window-sized SVG raster and GPU upload on every resize of the atlas.
fn rings(light: bool) -> &'static image::Handle {
    use resvg::{tiny_skia, usvg};
    static RINGS: [OnceLock<image::Handle>; 2] = [const { OnceLock::new() }; 2];
    RINGS[usize::from(light)].get_or_init(|| {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="760">
              <g fill="none" stroke="white" stroke-width="1" transform="translate(600 380)">
              <ellipse rx="572" ry="201" transform="rotate(-24)"/>
              <ellipse rx="465" ry="158" transform="rotate(-17)"/>
              <ellipse rx="353" ry="120" stroke-dasharray="2 4" transform="rotate(-5)"/>
              </g></svg>"#;
        let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("orbit template");
        let mut pixmap = tiny_skia::Pixmap::new(1500, 950).expect("fixed orbit texture");
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(1.25, 1.25),
            &mut pixmap.as_mut(),
        );
        let mut pixels = pixmap.take();
        // Only coverage comes from the SVG. Image handles expect straight alpha.
        let ink = if light {
            [60, 101, 136]
        } else {
            [205, 248, 255]
        };
        for pixel in pixels.chunks_exact_mut(4) {
            pixel[..3].copy_from_slice(&ink);
        }
        image::Handle::from_rgba(1500, 950, pixels)
    })
}

struct Palette {
    mint: Color,
    blue: Color,
    halo: image::Handle,
    sky: image::Handle,
    violet: image::Handle,
    gas: image::Handle,
}

impl Palette {
    fn get(light: bool) -> &'static Self {
        static THEMES: [OnceLock<Palette>; 2] = [const { OnceLock::new() }; 2];
        THEMES[usize::from(light)].get_or_init(|| {
            let mint = accent(light);
            let blue = if light {
                Color::from_rgb8(71, 104, 184)
            } else {
                Color::from_rgb8(147, 146, 255)
            };
            Palette {
                mint,
                blue,
                halo: falloff(mint),
                sky: falloff(blue),
                violet: falloff(Color::from_rgb8(131, 84, 209)),
                gas: falloff(Color::from_rgb8(48, 154, 191)),
            }
        })
    }
}

fn glow(r: &mut Renderer, center: Point, diameter: f32, texture: &image::Handle, opacity: f32) {
    let b = centered(center, diameter, diameter);
    r.draw_image(image::Image::new(texture).opacity(opacity), b, b);
}

impl Art {
    fn sky(&self, r: &mut Renderer, b: Rectangle, palette: &Palette, t: f32) {
        let mint = palette.mint;
        let blue = palette.blue;
        let drift = (0.31 * t).sin();
        let at = |x: f32, y: f32| Point::new(b.x + x * b.width, b.y + y * b.height);
        if self.cosmos {
            let strength = if self.light { 0.45 } else { 1. };
            if !self.light {
                r.fill_quad(
                    renderer::Quad {
                        bounds: b,
                        ..Default::default()
                    },
                    Color::from_rgb8(7, 11, 18),
                );
            }
            for (x, y, w, h, handle, alpha) in [
                (0.34 + drift * 0.05, 0.48, 1.24, 0.87, &palette.violet, 0.36),
                (0.93, 0.23 + drift * 0.05, 1.02, 1.36, &palette.gas, 0.31),
                (0.48, 0.56 - drift * 0.07, 1.36, 0.52, &palette.gas, 0.18),
            ] {
                let rect = centered(at(x, y), b.width * w, b.height * h);
                r.draw_image(
                    image::Image::new(handle).opacity(alpha * strength),
                    rect,
                    rect,
                );
            }
            let scale = (b.width / 1200.).min(b.height / 610.);
            let center = at(0.495, 0.465);
            let area = centered(center, 1200. * scale, 760. * scale);
            r.draw_image(
                image::Image::new(rings(self.light)).opacity(0.105),
                area,
                area,
            );
            let (sin, cos) = (TAU * t / 38. + 0.87).sin_cos();
            let (s, c) = (-17_f32).to_radians().sin_cos();
            let pos = center
                + iced::Vector::new(
                    (465. * cos * c - 158. * sin * s) * scale,
                    (465. * cos * s + 158. * sin * c) * scale,
                );
            glow(r, pos, 20., &palette.halo, 0.55);
            disc(r, pos, 1.9, mint);
        } else if self.style == Style::Aurora {
            for (angle, color, mid) in [
                (2.51, mint, 0.36 + 0.08 * drift),
                (2.83, blue, 0.62 - 0.05 * drift),
            ] {
                let gradient = iced::gradient::Linear::new(angle)
                    .add_stop(mid - 0.24, color.scale_alpha(0.))
                    .add_stop(mid - 0.09, color.scale_alpha(0.08))
                    .add_stop(mid, color.scale_alpha(0.16))
                    .add_stop(mid + 0.08, color.scale_alpha(0.08))
                    .add_stop(mid + 0.22, color.scale_alpha(0.));
                r.fill_quad(
                    renderer::Quad {
                        bounds: b,
                        ..Default::default()
                    },
                    gradient,
                );
            }
        } else {
            let size = b.height.min(b.width).min(900.);
            glow(
                r,
                at(0.5 + 0.05 * drift, 0.33),
                size * 1.4,
                &palette.halo,
                0.14 + 0.016 * drift,
            );
            glow(r, at(0.16, 0.92 + 0.08 * drift), size, &palette.sky, 0.10);
        }
        match self.style {
            Style::Map => {
                r.draw_svg(Svg::from(&*MAP).color(blue).opacity(0.38), b, b);
            }
            Style::Lighthouse => {
                let side = b.height.min(b.width * 0.55);
                let land = centered(
                    at(1., 1.) - iced::Vector::new(side / 2., side / 2.),
                    side,
                    side,
                );
                let light = Point::new(land.x + side * 276. / 450., land.y + side * 152. / 450.);
                let ray = centered(light, side * 1.2, side * 1.2);
                r.draw_svg(
                    Svg::from(&*BEAM)
                        .color(mint)
                        .rotation(0.29 * (t * 0.53).sin()),
                    ray,
                    ray,
                );
                r.draw_svg(Svg::from(&*LAND).color(mint), land, land);
            }
            Style::Archive => {
                for vertical in [true, false] {
                    let dimension = if vertical { b.width } else { b.height };
                    for n in 1..(dimension / 42.) as usize {
                        let f = n as f32 * 42. / dimension;
                        let bounds = if vertical {
                            centered(at(f, 0.5), 1., b.height)
                        } else {
                            centered(at(0.5, f), b.width, 1.)
                        };
                        r.fill_quad(
                            renderer::Quad {
                                bounds,
                                ..Default::default()
                            },
                            blue.scale_alpha(0.09),
                        );
                    }
                }
            }
            _ => {}
        }
        // Keep the drifting stars away from the actual text columns. The
        // alternate layouts shift their text to the left of the illustration.
        let clear = match self.style {
            Style::Aurora => centered(at(0.5, 0.5) - iced::Vector::new(198., 0.), 400., 210.),
            Style::Lighthouse => centered(at(0.07, 0.5) + iced::Vector::new(228., 0.), 450., 376.),
            _ => centered(b.center(), 550., 420.),
        };
        for i in 1..=if self.cosmos { 294 } else { 57 } {
            let x = (i * 47 % 101) as f32 / 101.;
            let y = (i * i * 7 % 113) as f32 / 113.;
            let mut p = if self.cosmos {
                let hash = (i as u32).wrapping_mul(2654435761).rotate_left(7);
                at((hash % 977) as f32 / 977., (hash % 1033) as f32 / 1033.)
            } else {
                at(x, y)
            };
            if !self.cosmos && clear.contains(p) {
                continue;
            }
            let wave = (0.67 * t + i as f32 * 2.4).sin();
            p.y += 5. * wave;
            if self.cosmos {
                let opacity = if self.light { 0.21 } else { 0.39 };
                let ink = if self.light {
                    blue
                } else {
                    Color::from_rgb8(184, 226, 250)
                };
                if i % 21 == 0 {
                    static STAR: LazyLock<Handle> = LazyLock::new(|| {
                        Handle::from_memory(br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><path fill="white" d="M0 5 Q5 5 5 0 Q5 5 10 5 Q5 5 5 10 Q5 5 0 5"/></svg>"#.as_slice())
                    });
                    let rect = centered(p, 9., 9.);
                    r.draw_svg(
                        Svg::from(&*STAR).color(ink).opacity(opacity + 0.18 * wave),
                        rect,
                        rect,
                    );
                }
                if i % 13 == 0 {
                    glow(r, p, 15., &palette.sky, 0.22 + 0.07 * wave);
                }
                disc(
                    r,
                    p,
                    0.5 + 0.22 * (i % 4) as f32,
                    ink.scale_alpha(opacity * (1. + 0.53 * wave)),
                );
                continue;
            }
            disc(
                r,
                p,
                0.7 + 0.3 * (i % 3) as f32,
                if i % 4 == 0 { blue } else { mint }.scale_alpha(0.39 + 0.25 * wave),
            );
        }
    }
}

fn orbit(r: &mut Renderer, p: Point, palette: &Palette, base: Color, t: f32) {
    let mint = palette.mint;
    let b = centered(p, 280., 152.);
    glow(r, p, 150., &palette.halo, 0.24);
    r.draw_svg(Svg::from(&*ORBIT).color(mint), b, b);
    disc(r, p, 42., base);
    disc(r, p, 42., mint.scale_alpha(0.12));
    let folder = centered(Point::new(p.x, p.y - 2.7 * (0.8 * t).sin()), 40., 40.);
    r.draw_svg(Svg::from(&*FOLDER).color(mint), folder, folder);
    for (radius, period, angle, size) in [(59., 13., -0.86, 3.5), (71., -20., 2.12, 2.6)] {
        let (sin, cos) = (angle + TAU * t / period).sin_cos();
        let pos = Point::new(p.x + radius * cos, p.y + radius * sin);
        glow(r, pos, 19., &palette.halo, 0.6);
        disc(r, pos, size, mint);
    }
}

const FOUR: &str =
    r#"<path fill-rule="evenodd" d="M0 50L36 0H53V49H63V62H53V78H37V62H0ZM15 49H37V17Z"/>"#;
static ORBIT: LazyLock<Handle> = LazyLock::new(|| {
    Handle::from_memory(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 280 152">
<g transform="translate(2 37)">{FOUR}</g><g transform="translate(215 37)">{FOUR}</g>
<g fill="none" stroke="white"><circle cx="140" cy="76" r="43" stroke-width="2"/>
<circle cx="140" cy="76" r="59" opacity=".34"/><circle cx="140" cy="76" r="71" opacity=".17"/></g></svg>"#).into_bytes())
});
static CODE: LazyLock<Handle> = LazyLock::new(|| {
    Handle::from_memory(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 80">
{FOUR}<ellipse cx="100" cy="39.5" rx="22" ry="32" stroke="white" stroke-width="15" fill="none"/><g transform="translate(137 0)">{FOUR}</g></svg>"#).into_bytes())
});
static FOLDER: LazyLock<Handle> = LazyLock::new(|| {
    Handle::from_memory(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="white" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none">
<path d="M10 20H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2v3M19 19l3 3"/><circle cx="16.4" cy="16.4" r="3.7"/></svg>"#.as_bytes())
});
static CARDS: LazyLock<Handle> = LazyLock::new(|| {
    Handle::from_memory(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 118 76">
<rect x="7" y="11" width="91" height="54" transform="rotate(-10 52 38)" rx="8" opacity=".22"/>
<rect x="20" y="10" width="91" height="54" transform="rotate(9 65 37)" rx="8" opacity=".30"/>
<rect x="12" y="14" width="94" height="58" rx="8" fill="none" stroke="white" stroke-width="2"/></svg>"#.as_bytes())
});
static MAP: LazyLock<Handle> = LazyLock::new(|| {
    Handle::from_memory(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 900 500" preserveAspectRatio="none" fill="none" stroke="white">
<path stroke-dasharray="5 9" d="M-20 364Q120 322 94 180T343 36T752 76T808 284T932 329M60 0Q15 125 54 304T300 445T740 454T930 422"/>
<circle cx="94" cy="180" r="9"/><circle cx="752" cy="76" r="9"/><circle cx="808" cy="284" r="9"/><circle cx="300" cy="445" r="9"/><circle cx="54" cy="304" r="9"/></svg>"#.as_bytes())
});
static BEAM: LazyLock<Handle> = LazyLock::new(|| {
    Handle::from_memory(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 540 540">
<defs><linearGradient id="ray"><stop stop-color="white" stop-opacity="0"/><stop offset="1" stop-color="white" stop-opacity=".52"/></linearGradient></defs>
<path d="M270 270L15 202V338Z" fill="url(#ray)"/></svg>"##.as_bytes())
});
static LAND: LazyLock<Handle> = LazyLock::new(|| {
    Handle::from_memory(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 450 450">
<circle cx="276" cy="152" r="124" opacity=".05"/><circle cx="276" cy="152" r="92" opacity=".07"/>
<path d="M265 147l11-10 11 10zM268 149h16v10h-16zM262 161h28v4h-28zM269 167h14l2 19h-18zM265 202h22l2 20h-26zM262 238h28l2 15h-32z"/>
<path d="M18 361l110-74 61 6 63-47 60-2 62 36 76-33v203H18Z" opacity=".14"/>
<path d="M0 380L115 343l54 6 111-84 72 18 98-34v201H0Z" opacity=".24"/>
<path d="M89 92q12-1 15 6 5-8 14-9m5 22q9 0 13 6 3-8 11-8" fill="none" stroke="white" stroke-width="2"/></svg>"#.as_bytes())
});

#[cfg(test)]
mod tests {
    use super::*;
    use iced::window::RedrawRequest;

    #[test]
    fn pause_preserves_the_phase_even_without_a_redraw_before_resume() {
        let start = Instant::now();
        for art in [background, emblem] {
            let running = art(Style::Orbit, false, true);
            let paused = art(Style::Orbit, false, false);
            let mut tree = Tree::new(running.as_widget());
            let clock = tree.state.downcast_mut::<MotionClock>();
            clock.advance(start);
            clock.advance(start + Duration::from_millis(33));
            tree.diff(paused.as_widget());
            assert_eq!(
                tree.state.downcast_ref::<MotionClock>().phase,
                Duration::from_millis(33)
            );
            tree.diff(running.as_widget());
            let clock = tree.state.downcast_mut::<MotionClock>();
            let resume = start + Duration::from_secs(60);
            clock.advance(resume);
            assert_eq!(clock.phase, Duration::from_millis(33));
            clock.advance(resume + Duration::from_millis(33));
            assert_eq!(clock.phase, Duration::from_millis(66));
        }
    }

    #[test]
    fn only_visible_animated_backdrop_schedules_a_frame() {
        let renderer = Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let screen = Rectangle::with_size(Size::new(900., 540.));
        let now = Instant::now();
        for (mut art, visible, frame) in [
            (background(Style::Orbit, false, true), true, true),
            (background(Style::Orbit, false, true), false, false),
            (background(Style::Orbit, true, false), true, false),
            (emblem(Style::Orbit, false, true), true, false),
        ] {
            let mut tree = Tree::new(art.as_widget());
            let node = art.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, screen.size()),
            );
            let mut messages = Vec::new();
            let mut shell = Shell::new(&mut messages);
            let viewport = if visible {
                screen
            } else {
                Rectangle::default()
            };
            art.as_widget_mut().update(
                &mut tree,
                &Event::Window(iced::window::Event::RedrawRequested(now)),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut shell,
                &viewport,
            );
            assert_eq!(
                shell.redraw_request(),
                if frame {
                    RedrawRequest::At(now + Duration::from_millis(33))
                } else {
                    RedrawRequest::Wait
                }
            );
            assert!(messages.is_empty());
        }
    }
}
