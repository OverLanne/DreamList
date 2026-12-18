//! Local, redraw-only motion. Layout, focus, hit testing and overlays belong to the child.
use iced::{
    Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Transformation, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, overlay, renderer,
        widget::{Operation, Tree, tree},
    },
};
use std::{cell::Cell, time::Instant};
thread_local! {static REDUCED:Cell<bool>=const{Cell::new(false)};}
pub fn scoped<T>(reduce: bool, build: impl FnOnce() -> T) -> T {
    let prev = REDUCED.replace(reduce);
    let view = build();
    REDUCED.set(prev);
    view
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewStyle {
    #[default]
    Cascade,
    Scan,
    Assemble,
}

pub enum Effect {
    Panel,
    Notice(Instant),
    Slide(String),
    WizardRow(Option<Instant>, usize),
    WizardLine(bool, Color),
    Review(ReviewStyle),
    Cascade(f32, usize),
    SectionMarker(f32, f32, u8, u8),
    Hover,
    Episode(bool, bool),
    Timeline {
        base: usize,
        skip: usize,
        x: f32,
        colors: Vec<Color>,
    },
}
use Effect::*;
pub fn motion<'a, M: 'a>(effect: Effect, child: impl Into<Element<'a, M>>) -> Element<'a, M> {
    Element::new(Motion {
        effect,
        content: child.into(),
        reduce: REDUCED.get(),
    })
}
struct Motion<'a, M> {
    effect: Effect,
    content: Element<'a, M>,
    reduce: bool,
}
#[derive(Default)]
struct State {
    key: Option<String>,
    notice_end: Option<Instant>,
    at: Option<Instant>,
    from: f32,
    to: f32,
    value: f32,
    color: Option<Color>,
    source: Option<Color>,
    start: f32,
    index: Option<usize>,
    origin: f32,
    tip_at: Option<Instant>,
}
impl State {
    fn target(&mut self, v: f32, now: Instant, snap: bool) {
        if snap {
            self.value = v;
            self.at = None
        } else if self.to != v {
            self.from = self.value;
            self.at = Some(now)
        }
        self.to = v;
    }
    fn tick(&mut self, now: Instant, ms: f32) {
        if let Some(at) = self.at {
            let u = (now.saturating_duration_since(at).as_secs_f32() * 1000. / ms).min(1.);
            self.value = self.to + (self.from - self.to) * (1. - u).powi(3);
            if u >= 1. {
                self.at = None
            }
        }
    }
    fn select(&mut self, index: usize, y: f32, color: Color, now: Instant, reduce: bool) {
        if self.index != Some(index) {
            self.source = self.color;
            self.start = self.value;
            self.target(y, now, reduce || self.color.is_none());
            self.color = Some(color);
            self.index = Some(index)
        } else if self.to != y || reduce {
            self.target(y, now, true)
        }
        self.color = Some(color);
    }
}
impl Effect {
    // Scrollable moves the viewport in content coordinates. Virtual rows also
    // need their absolute index when the leading spacer changes height.
    fn closest(
        &self,
        l: Layout<'_>,
        v: &Rectangle,
        c: mouse::Cursor,
        s: &State,
    ) -> Option<(usize, f32, Color)> {
        let Timeline {
            base, skip, colors, ..
        } = self
        else {
            return None;
        };
        let b = l.bounds();
        let view = b.intersection(v)?;
        let pointer = c.position_over(view);
        let aim = pointer.map_or(view.center_y(), |p| p.y);
        let preserve = pointer.is_none() && s.origin == v.y - b.y;
        let mut chosen = None;
        let mut distance = f32::MAX;
        for (offset, (row, &color)) in l.children().skip(*skip).zip(colors).enumerate() {
            let y = row.bounds().center_y();
            if y < view.y + 12. {
                continue;
            }
            if y > view.y + view.height - 12. {
                break;
            }
            let i = base + offset;
            let candidate = (i, y - b.y, color);
            if preserve && s.index == Some(i) {
                return Some(candidate);
            }
            let d = (y - aim).abs();
            if d < distance {
                chosen = Some(candidate);
                distance = d;
            }
            if !preserve && y >= aim {
                break;
            }
        }
        chosen
    }
}
impl<M> Widget<M, Theme, Renderer> for Motion<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, t: &mut Tree) {
        t.diff_children(std::slice::from_ref(&self.content))
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn layout(&mut self, t: &mut Tree, r: &Renderer, l: &layout::Limits) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut t.children[0], r, l)
    }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &Renderer, o: &mut dyn Operation) {
        self.content
            .as_widget_mut()
            .operate(&mut t.children[0], l, r, o)
    }
    fn update(
        &mut self,
        t: &mut Tree,
        e: &Event,
        l: Layout<'_>,
        c: mouse::Cursor,
        r: &Renderer,
        cb: &mut dyn Clipboard,
        sh: &mut Shell<'_, M>,
        v: &Rectangle,
    ) {
        self.content
            .as_widget_mut()
            .update(&mut t.children[0], e, l, c, r, cb, sh, v);
        let b = l.bounds();
        let s = t.state.downcast_mut::<State>();
        if matches!(e, Event::Mouse(iced::mouse::Event::CursorMoved { .. }))
            && matches!(self.effect, Timeline { .. })
            && c.is_over(b)
            && c.is_over(*v)
            && self
                .effect
                .closest(l, v, c, s)
                .is_some_and(|(i, _, _)| s.index != Some(i))
        {
            sh.request_redraw()
        }
        let Event::Window(iced::window::Event::RedrawRequested(now)) = e else {
            return;
        };
        let now = *now;
        let ms = match &self.effect {
            Cascade(..) | SectionMarker(..) => return,
            WizardRow(start, row) => {
                // Use one frame timestamp for every group, even when drawing
                // the large image between rows takes a few milliseconds.
                s.at = *start;
                s.index = Some(*row);
                s.value = if let Some(start) = start
                    && !self.reduce
                    && b.intersects(v)
                {
                    wizard_progress(now.saturating_duration_since(*start), *row)
                } else {
                    1.
                };
                if s.value < 1. {
                    sh.request_redraw();
                }
                return;
            }
            WizardLine(filled, _) => {
                s.target(
                    if *filled { 1. } else { 0. },
                    now,
                    self.reduce || s.index.is_none(),
                );
                s.index = Some(usize::from(*filled));
                305.
            }
            Timeline { .. } => {
                let chosen = self.effect.closest(l, v, c, s);
                s.origin = v.y - b.y;
                if let Some((i, y, color)) = chosen {
                    let offscreen = s.value < s.origin + 12. || s.value > s.origin + v.height - 12.;
                    s.select(i, y, color, now, self.reduce || offscreen)
                } else {
                    s.color = None;
                    s.index = None;
                    s.at = None
                }
                340.
            }
            Hover => {
                s.target(
                    if c.is_over(b) && c.is_over(*v) {
                        1.
                    } else {
                        0.
                    },
                    now,
                    self.reduce,
                );
                165.
            }
            _ => {
                let key = match &self.effect {
                    Panel => "panel",
                    Notice(_) => "notice",
                    Slide(k) => k.as_str(),
                    Review(style) => match style {
                        ReviewStyle::Cascade => "cascade",
                        ReviewStyle::Scan => "scan",
                        ReviewStyle::Assemble => "assemble",
                    },
                    Episode(a, b) => match (a, b) {
                        (true, true) => "repeat",
                        (true, false) => "done",
                        (false, true) => "partial",
                        _ => "pending",
                    },
                    _ => unreachable!(),
                };
                let end = match self.effect {
                    Notice(end) => Some(end),
                    _ => None,
                };
                if s.key.as_deref() != Some(key) || s.notice_end != end {
                    s.notice_end = end;
                    let skip = s.key.is_none() && matches!(self.effect, Slide(_) | Episode(..));
                    s.key = Some(key.to_owned());
                    s.target(0., now, true);
                    s.target(1., now, self.reduce || skip);
                } else if self.reduce {
                    s.target(1., now, true)
                }
                if let Notice(end) = self.effect
                    && !self.reduce
                {
                    let leave = end - std::time::Duration::from_millis(200);
                    if now < leave {
                        sh.request_redraw_at(leave)
                    } else if now < end {
                        s.target(0., now, false)
                    } else {
                        s.target(0., now, true)
                    }
                }
                match self.effect {
                    Notice(..) if s.to == 0. => 200.,
                    Slide(_) => 290.,
                    Review(_) => 420.,
                    Episode(..) => 330.,
                    _ => 340.,
                }
            }
        };
        s.tick(now, ms);
        if s.at.is_some() {
            sh.request_redraw()
        }
    }
    fn mouse_interaction(
        &self,
        t: &Tree,
        l: Layout<'_>,
        c: mouse::Cursor,
        v: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        self.content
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
        let child = self
            .content
            .as_widget_mut()
            .overlay(&mut t.children[0], l, r, v, tr);
        if self.reduce || !matches!(self.effect, Hover | Episode(..)) {
            return child;
        }
        let s = t.state.downcast_mut::<State>();
        let Some(child) = child else {
            s.tip_at = None;
            return None;
        };
        let start = *s.tip_at.get_or_insert_with(Instant::now);
        Some(overlay::Element::new(Box::new(Pop { child, start })))
    }
    fn draw(
        &self,
        t: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        l: Layout<'_>,
        c: mouse::Cursor,
        v: &Rectangle,
    ) {
        let b = l.bounds();
        let s = t.state.downcast_ref::<State>();
        let draw = |r: &mut Renderer| {
            self.content
                .as_widget()
                .draw(&t.children[0], r, theme, style, l, c, v)
        };
        if let WizardRow(start, row) = self.effect {
            let Some(start) = start.filter(|_| !self.reduce) else {
                draw(r);
                return;
            };
            let Some(clip) = b.intersection(v) else {
                return;
            };
            let progress = if s.at == Some(start) && s.index == Some(row) {
                s.value
            } else {
                wizard_progress(start.elapsed(), row)
            };
            if progress >= 1. {
                draw(r);
                return;
            }
            if progress > 0. {
                let dx = wizard_offset(row, progress);
                r.with_layer(clip, |r| r.with_translation(Vector::new(dx, 0.), draw));
                let surface = if theme.palette().background.r < 0.5 {
                    Color::from_rgb8(16, 16, 18)
                } else {
                    crate::ui::theme::surface(theme)
                };
                r.fill_quad(
                    renderer::Quad {
                        bounds: clip,
                        ..Default::default()
                    },
                    surface.scale_alpha(1. - progress),
                );
            }
            return;
        }
        if let SectionMarker(ms, from, i, to) = self.effect {
            draw(r);
            if i == to {
                let y = b.y + 6. + (marker_position(from, to, ms) - to as f32) * (b.height + 8.);
                r.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: b.x,
                            y,
                            width: 3.,
                            height: b.height - 12.,
                        },
                        border: iced::Border::default().rounded(2),
                        ..Default::default()
                    },
                    theme.palette().primary,
                );
            }
            return;
        }
        if let WizardLine(filled, color) = self.effect {
            draw(r);
            let progress = if self.reduce || s.index.is_none() {
                if filled { 1. } else { 0. }
            } else {
                s.value
            };
            if progress > 0.
                && let Some(bounds) = (Rectangle {
                    width: b.width * progress,
                    ..b
                })
                .intersection(v)
            {
                r.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: iced::border::rounded(1.),
                        ..Default::default()
                    },
                    color,
                )
            }
            return;
        }
        if let Cascade(ms, index) = self.effect {
            if self.reduce || ms >= 400. {
                draw(r);
                return;
            }
            let progress = cascade_progress(ms, index);
            if progress <= 0. {
                return;
            }
            let q = 1. - progress;
            if let Some(clip) = b.intersection(v) {
                r.with_layer(clip, |r| r.with_translation(Vector::new(12. * q, 0.), draw));
                if q > 0.001 {
                    r.fill_quad(
                        renderer::Quad {
                            bounds: clip,
                            ..Default::default()
                        },
                        crate::ui::theme::surface(theme).scale_alpha(q),
                    );
                }
            }
            return;
        }
        if let Timeline { x, .. } = &self.effect {
            draw(r);
            let Some(color) = s.color else { return };
            let x = b.x + x;
            let y = b.y + s.value;
            if y < v.y + 12. || y > v.y + v.height - 12. {
                return;
            }
            let mut shape = |w: f32, h: f32, cy: f32, col: Color| {
                r.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: x - w / 2.,
                            y: cy - h / 2.,
                            width: w,
                            height: h,
                        },
                        border: iced::border::rounded(w / 2.),
                        ..Default::default()
                    },
                    col,
                )
            };
            if let Some(source) = s.source.filter(|_| s.at.is_some()) {
                let d = (s.to - s.start).abs().max(1.);
                let alpha = ((s.to - s.value).abs() / d).sqrt();
                shape(
                    2.,
                    (s.start - s.value).abs(),
                    b.y + (s.start + s.value) / 2.,
                    source.scale_alpha(alpha),
                );
            }
            let tone = if s.at.is_some() {
                s.source.unwrap_or(color)
            } else {
                color
            };
            shape(24., 24., y, tone.scale_alpha(0.14));
            shape(16., 16., y, tone);
            shape(12., 12., y, theme.palette().background);
            shape(6., 6., y, tone);
            return;
        }
        if matches!(self.effect, Notice(..)) && s.at.is_none() && s.key.is_some() && s.value == 0. {
            return;
        }
        if self.reduce || s.at.is_none() && (!matches!(self.effect, Hover) || s.value == 0.) {
            draw(r);
            return;
        }
        let q = 1. - s.value;
        match self.effect {
            Panel | Notice(..) => r.with_translation(Vector::new(0., 12. * q), draw),
            Slide(_) => {
                if let Some(clip) = b.intersection(v) {
                    r.with_layer(clip, |r| r.with_translation(Vector::new(18. * q, 0.), draw))
                }
            }
            Review(style) => {
                let Some(clip) = b.intersection(v) else {
                    return;
                };
                let progress = s.value;
                let remaining = 1. - progress;
                r.with_layer(clip, |r| match style {
                    ReviewStyle::Cascade => {
                        r.with_translation(Vector::new(0., 28. * remaining), draw)
                    }
                    ReviewStyle::Scan => {
                        if let Some(sweep) = (Rectangle {
                            height: b.height * progress,
                            ..b
                        })
                        .intersection(&clip)
                        {
                            r.with_layer(sweep, draw)
                        }
                    }
                    ReviewStyle::Assemble => zoom(r, b, 1. + 0.13 * remaining, draw),
                });
                r.fill_quad(
                    renderer::Quad {
                        bounds: clip,
                        ..Default::default()
                    },
                    crate::ui::theme::surface(theme).scale_alpha(remaining),
                );
            }
            Hover | Episode(..) => {
                let k = if matches!(self.effect, Hover) {
                    1. + 0.045_f32.min(2. / b.width.max(1.)) * s.value
                } else {
                    1. - 0.1 * q
                };
                zoom(r, b, k, draw)
            }
            _ => draw(r),
        }
    }
}

// Five groups start 24 ms apart. Each moves for 304 ms (400 ms overall).
fn wizard_progress(elapsed: std::time::Duration, row: usize) -> f32 {
    let x = (elapsed.as_secs_f64() * 1000. - 24. * row as f64) / 304.;
    if x <= 0. {
        return 0.;
    }
    if x >= 1. {
        return 1.;
    }
    // Invert the time coordinate of the mockup's cubic-bezier(.2,.72,.22,1).
    let bezier = |t: f64, a: f64, b: f64| 3. * (1. - t) * t * ((1. - t) * a + t * b) + t * t * t;
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..14 {
        let t = (lo + hi) * 0.5;
        if bezier(t, 0.2, 0.22) < x {
            lo = t;
        } else {
            hi = t;
        }
    }
    bezier((lo + hi) * 0.5, 0.72, 1.) as f32
}
fn wizard_offset(row: usize, progress: f32) -> f32 {
    (if row.is_multiple_of(2) { 54. } else { -54. }) * (1. - progress)
}

fn zoom(r: &mut Renderer, b: Rectangle, k: f32, draw: impl FnOnce(&mut Renderer)) {
    r.with_transformation(
        Transformation::translate(b.center_x(), b.center_y())
            * Transformation::scale(k)
            * Transformation::translate(-b.center_x(), -b.center_y()),
        draw,
    )
}
// The tooltip itself opens after the native widget's delay. Animate only its visible lifetime.
struct Pop<'a, M> {
    child: overlay::Element<'a, M, Theme, Renderer>,
    start: Instant,
}
impl<M> overlay::Overlay<M, Theme, Renderer> for Pop<'_, M> {
    fn layout(&mut self, r: &Renderer, b: Size) -> layout::Node {
        self.child.as_overlay_mut().layout(r, b)
    }
    fn draw(
        &self,
        r: &mut Renderer,
        t: &Theme,
        s: &renderer::Style,
        l: Layout<'_>,
        c: mouse::Cursor,
    ) {
        let b = l.children().next().unwrap_or(l).bounds();
        let q = (1. - self.start.elapsed().as_secs_f32() / 0.19).max(0.);
        zoom(r, b, 1. - 0.06 * q.powi(3), |r| {
            self.child.as_overlay().draw(r, t, s, l, c)
        })
    }
    fn update(
        &mut self,
        e: &Event,
        l: Layout<'_>,
        c: mouse::Cursor,
        r: &Renderer,
        cb: &mut dyn Clipboard,
        sh: &mut Shell<'_, M>,
    ) {
        self.child.as_overlay_mut().update(e, l, c, r, cb, sh);
        if self.start.elapsed().as_millis() < 190 {
            sh.request_redraw()
        }
    }
    fn operate(&mut self, l: Layout<'_>, r: &Renderer, o: &mut dyn Operation) {
        self.child.as_overlay_mut().operate(l, r, o)
    }
    fn mouse_interaction(
        &self,
        l: Layout<'_>,
        c: mouse::Cursor,
        r: &Renderer,
    ) -> mouse::Interaction {
        self.child.as_overlay().mouse_interaction(l, c, r)
    }
    fn overlay<'b>(
        &'b mut self,
        l: Layout<'b>,
        r: &Renderer,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.child.as_overlay_mut().overlay(l, r)
    }
    fn index(&self) -> f32 {
        self.child.as_overlay().index()
    }
}
pub fn marker_position(from: f32, to: u8, ms: f32) -> f32 {
    from + (to as f32 - from) * cascade_ease(ms / 400.)
}

pub fn cascade_progress(ms: f32, index: usize) -> f32 {
    // The last group finishes at 400 ms. Keep the delay short on rapid switches.
    cascade_ease((ms - index.min(5) as f32 * 22.) / 290.)
}

// CSS cubic-bezier(.22,.75,.24,1), shared by the section marker and the content.
fn cascade_ease(x: f32) -> f32 {
    if x <= 0. {
        return 0.;
    }
    if x >= 1. {
        return 1.;
    }
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..14 {
        let t = (lo + hi) * 0.5;
        let u = 1. - t;
        if 0.66 * u * u * t + 0.72 * u * t * t + t * t * t < x {
            lo = t
        } else {
            hi = t
        }
    }
    let t = (lo + hi) * 0.5;
    let u = 1. - t;
    2.25 * u * u * t + 3. * u * t * t + t * t * t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wizard_rows_alternate_and_finish_at_400ms() {
        for row in 0..5 {
            let at = |ms| wizard_progress(std::time::Duration::from_millis(ms), row);
            let delay = row as u64 * 24;
            assert_eq!(at(delay), 0.);
            assert_eq!(wizard_offset(row, 0.), [54., -54., 54., -54., 54.][row]);
            assert!(at(delay + 1) > 0. && at(delay + 1) < at(delay + 150));
            assert!(at(delay + 303) < 1.);
            assert_eq!(at(delay + 304), 1.);
            assert_eq!(wizard_offset(row, at(400)), 0.);
        }
    }
    #[test]
    fn trail_uses_departure_even_on_reversal() {
        let mut s = State::default();
        let now = Instant::now();
        let green = Color::from_rgb8(25, 200, 120);
        let purple = Color::from_rgb8(188, 125, 240);
        s.select(0, 30., green, now, false);
        s.select(1, 90., purple, now, false);
        assert_eq!(s.source, Some(green));
        s.tick(now + std::time::Duration::from_millis(100), 340.);
        assert!(s.value > 30. && s.value < 90.);
        s.select(0, 30., green, now, false);
        assert_eq!(s.source, Some(purple));
        s.tick(now + std::time::Duration::from_millis(350), 340.);
        assert_eq!(s.value, 30.);
        assert!(s.at.is_none());
        s.select(1, 90., purple, now, true);
        assert!(s.at.is_none());
        assert_eq!(s.value, 90.);
    }

    #[test]
    fn timeline_tracks_virtual_rows_and_scroll_without_restarting_within_a_row() {
        let node = layout::Node::with_children(
            Size::new(100., 240.),
            (0..4)
                .map(|i| {
                    layout::Node::new(Size::new(100., 60.))
                        .move_to(iced::Point::new(0., i as f32 * 60.))
                })
                .collect(),
        );
        let effect = Timeline {
            base: 20,
            skip: 1,
            x: 14.,
            colors: vec![Color::WHITE; 3],
        };
        let mut s = State::default();
        let now = Instant::now();
        let mut view = Rectangle::with_size(Size::new(100., 180.));
        for y in [140., 168.] {
            let (i, center, color) = effect
                .closest(
                    Layout::new(&node),
                    &view,
                    mouse::Cursor::Available(iced::Point::new(5., y)),
                    &s,
                )
                .unwrap();
            assert_eq!(i, 21);
            s.select(i, center, color, now, false);
            assert!(s.at.is_none());
        }
        let selected = |v: &Rectangle| {
            effect
                .closest(Layout::new(&node), v, mouse::Cursor::Unavailable, &s)
                .unwrap()
                .0
        };
        assert_eq!(selected(&view), 21);
        view.y = 10.;
        assert_eq!(selected(&view), 20);
        view.y = 90.;
        view.height = 60.;
        assert!(
            effect
                .closest(Layout::new(&node), &view, mouse::Cursor::Unavailable, &s)
                .is_none()
        );
    }
}
