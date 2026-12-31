//! Local, redraw-only motion. Layout, focus, hit testing and overlays belong to the child.
pub mod atlas;
use iced::{
    Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Transformation, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, overlay, renderer,
        widget::{Operation, Tree, tree},
    },
};
use std::{cell::Cell, time::Instant};
thread_local! {
    static PRESSED: Cell<Option<Instant>> = const {Cell::new(None)};
    static FAILED: Cell<Option<Instant>> = const {Cell::new(None)};
}
pub fn take_press() -> Option<Instant> {
    PRESSED.take()
}
#[cfg(test)]
pub(crate) fn rejected_press() -> Option<Instant> {
    FAILED.get()
}
pub fn reject_press(at: Instant) {
    FAILED.set(Some(at))
}
type DepthCount = std::rc::Rc<Cell<usize>>;
thread_local! {static DEPTH:std::cell::RefCell<DepthCount>=Default::default();}
// Each rebuilt view owns its layer count. An older tree never sees a later
// frame's modal stack, even when a dialog adds another layer after its parent.
pub fn layers() -> usize {
    DEPTH.with_borrow(|count| count.get())
}
pub fn shade(closing: Option<Instant>, opacity: f32) -> Effect {
    DEPTH.with_borrow(|count| Shade(count.clone(), count.get(), closing, opacity))
}
thread_local! {static TAB:Cell<Option<(bool,usize,Instant)>>=const{Cell::new(None)};}
pub fn with_tab<T>(target: Option<(bool, usize, Instant)>, build: impl FnOnce() -> T) -> T {
    let prev = TAB.replace(target);
    let result = build();
    TAB.set(prev);
    result
}
pub fn selected(vertical: bool, index: usize) -> usize {
    TAB.get().filter(|p| p.0 == vertical).map_or(index, |p| p.1)
}
pub fn switch<'a, M: 'a>(
    vertical: bool,
    index: usize,
    key: String,
    child: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let target = TAB
        .get()
        .filter(|p| p.0 == vertical)
        .map(|(_, i, t)| (i, t));
    if vertical {
        motion(FilterPage(index, target), child)
    } else {
        motion(Outgoing(index, target), motion(Switch(index, key), child))
    }
}
pub fn depth(closing: Option<Instant>) -> Effect {
    DEPTH.with_borrow(|count| {
        let level = count.get();
        count.set(level + 1);
        Depth(count.clone(), level, closing)
    })
}
thread_local! {static REDUCED:Cell<bool>=const{Cell::new(false)};}
pub fn scoped<T>(reduce: bool, build: impl FnOnce() -> T) -> T {
    let prev = REDUCED.replace(reduce);
    let previous = DEPTH.replace(Default::default());
    let view = build();
    DEPTH.replace(previous);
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

pub(crate) const PAGE_EXIT_MS: u64 = 68;
pub(crate) const FRAME_INTERVAL: std::time::Duration =
    std::time::Duration::from_nanos(1_000_000_000 / 120);

// A macOS window can briefly run without vertical sync (notably while
// becoming visible). Limit animation requests relative to frame START so
// paint time is not added to the interval. Input and idle deadlines pass through.
pub(crate) fn pace<M>(event: &Event, sh: &mut Shell<'_, M>) {
    use iced::window::{Event::RedrawRequested, RedrawRequest};
    if let Event::Window(RedrawRequested(now)) = event
        && sh.redraw_request() == RedrawRequest::NextFrame
    {
        Shell::replace_redraw_request(sh, RedrawRequest::At(*now + FRAME_INTERVAL));
    }
}
pub struct MenuIcons {
    pub items: Vec<super::icons::Icon>,
    pub inset: f32,
    pub size: f32,
}

pub enum Effect {
    FramePacer,
    ClipBounds(Option<super::glass::Reveal>),
    ScrollFit,
    MeasureInset(super::glass::Inset),
    Spacer(super::glass::Inset),
    Glass(super::glass::Panels),
    AtlasPlane(atlas::Plane, Option<atlas::Slide>),
    AtlasPiece(atlas::Piece),
    AtlasExpand(atlas::Flight, atlas::Part),
    AtlasPosters(bool),
    AtlasGlass(Option<(atlas::Inspector, Option<atlas::Flight>)>),
    AtlasMoon(Vector, bool),
    AtlasDim(bool),
    VirtualRows(usize, usize),
    HomeValue {
        loading: bool,
        order: usize,
        wide: bool,
    },
    Panel,
    Shade(DepthCount, usize, Option<Instant>, f32),
    Outgoing(usize, Option<(usize, Instant)>),
    FilterPage(usize, Option<(usize, Instant)>),
    Depth(DepthCount, usize, Option<Instant>),
    Page(usize, Option<(usize, Instant)>),
    Press(bool, std::rc::Rc<Cell<Option<f32>>>),
    Check(bool),
    Menu,
    IconMenu(MenuIcons),
    // An outside click also activates the other control in the same card.
    InlineMenu,
    Rail(usize),
    RailVertical(usize),
    Switch(usize, String),
    PanelSwitch(usize, String),
    Invalid(bool),
    Warning,
    Photo(String),
    Item(usize),
    Fill(f32, Color),
    BottomEdge(f32, f32),
    Ring(f32, Color, Color),
    // Collapsing a live notification remounts its ring at the current progress.
    LiveRing(f32, Color, Color),
    Stamp(Instant, Color),
    StampExit(Instant),
    Toast(&'static str),
    Waiting(Color),
    Spinner,
    Notice(Instant, String),
    Slide(String),
    // Numbered rows slide in sequence. Summary labels fade in place.
    WizardRow(Option<Instant>, Option<usize>),
    WizardLine(bool, Color),
    Review(ReviewStyle),
    Cascade(f32, usize),
    FilterRow(Option<Instant>, u64),
    TitleShift(Vector, f32),
    TitleGhost,
    SectionMarker(f32, f32, u8, u8),
    Hover,
    EpisodeStar {
        left: Option<bool>,
        right: Option<bool>,
        watched: bool,
        ink: Color,
    },
    Episode(u32, bool, bool),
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
        wheel_step: None,
        on_fit: None,
        content: child.into(),
        reduce: REDUCED.get(),
    })
}
pub fn icon_menu<'a, M: 'a>(
    icons: MenuIcons,
    child: impl Into<Element<'a, M>>,
    step: impl Fn(f32) -> Option<M> + 'a,
) -> Element<'a, M> {
    Element::new(Motion {
        effect: IconMenu(icons),
        content: child.into(),
        reduce: REDUCED.get(),
        wheel_step: Some(Box::new(step)),
        on_fit: None,
    })
}
/// Iced skips on_scroll when the entire content fits after a resize.
/// Keep the wrapper mounted even when the scroll offset is zero.
pub fn watch_scroll_fit<'a, M: 'a>(
    content: iced::widget::Scrollable<'a, M>,
    on_fit: Option<fn() -> M>,
) -> Element<'a, M> {
    Element::new(Motion {
        effect: ScrollFit,
        wheel_step: None,
        on_fit,
        content: content.into(),
        reduce: true,
    })
}
struct Motion<'a, M> {
    on_fit: Option<fn() -> M>,
    wheel_step: Option<Box<dyn Fn(f32) -> Option<M> + 'a>>,
    effect: Effect,
    content: Element<'a, M>,
    reduce: bool,
}
#[derive(Default)]
struct State {
    kind: Option<std::mem::Discriminant<Effect>>,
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
    pressed: Option<Instant>,
    failed: bool,
    width: f32,
    initial_width: f32,
    phase: f32,
    closing: Option<MenuClose>,
    posters: super::poster::loading::Posters,
    glass: std::cell::RefCell<Option<Box<super::glass::Cache>>>,
}
impl State {
    // Keep position independent of opacity: a reversal may begin anywhere
    // between the entry (+22) and exit (-14) keyframes.
    fn page_frame(
        &mut self,
        index: usize,
        pending: Option<(usize, Instant)>,
        now: Instant,
        reduce: bool,
        child_handles_entry: bool,
    ) {
        let previous = self.index.replace(index);
        if reduce || previous.is_none() {
            self.phase = 0.;
            self.target(1., now, true);
            if reduce {
                return;
            }
        }
        let duration = if let Some((target, start)) = pending {
            let destination = if target < index { 14. } else { -14. };
            if self.to != 0. || self.origin != destination {
                self.start = self.phase;
                self.origin = destination;
                self.from = self.value;
                self.at = Some(start);
                self.to = 0.;
            }
            PAGE_EXIT_MS as f32
        } else {
            let changed = previous.is_some_and(|old| old != index);
            if changed && child_handles_entry {
                self.phase = 0.;
                self.target(1., now, true);
                return;
            }
            if changed {
                self.phase = if previous.is_some_and(|old| old > index) {
                    -22.
                } else {
                    22.
                };
                self.target(0., now, true)
            }
            if self.to != 1. {
                self.start = self.phase;
                self.origin = 0.;
                self.target(1., now, false);
            }
            192.
        };
        if let Some(at) = self.at {
            let t = now.saturating_duration_since(at).as_secs_f32() * 1000. / duration;
            let p = if pending.is_some() {
                1. - (1. - t).max(0.).powi(3)
            } else {
                ease_motion(t, 0.18, 0.72, 0.21)
            };
            self.phase = self.start + (self.origin - self.start) * p;
            self.value = self.from + (self.to - self.from) * p;
            if t >= 1. {
                self.at = None
            }
        }
    }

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
    fn track_row(
        &mut self,
        chosen: Option<(usize, f32, Color)>,
        origin: f32,
        height: f32,
        now: Instant,
        reduce: bool,
    ) {
        self.origin = origin;
        if let Some((i, y, color)) = chosen {
            let offscreen = self.value < origin || self.value > origin + height;
            self.select(i, y, color, now, reduce || offscreen);
        } else {
            self.color = None;
            self.index = None;
            self.at = None;
        }
    }
    fn advance_ring(&mut self, now: Instant) {
        // Reversals and skipped rows must catch up before the next hover.
        let ms = if self.from != self.start || (self.to - self.from).abs() > 100. {
            72.
        } else {
            112.
        };
        self.tick(now, ms);
    }
    fn select(&mut self, index: usize, y: f32, color: Color, now: Instant, reduce: bool) {
        if self.index != Some(index) {
            self.source = self.color;
            // A retarget keeps the ring in flight, but the trail always
            // departs from the previous row's dot, never a fractional position.
            self.start = self.to;
            self.target(y, now, reduce || self.color.is_none());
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
            let bounds = row.bounds();
            let y = bounds.center_y();
            if pointer.is_some_and(|p| p.y >= bounds.y && p.y < bounds.y + bounds.height) {
                return (y > view.y && y < view.y + view.height).then_some((
                    base + offset,
                    y - b.y,
                    color,
                ));
            }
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
// The grid's entrance and slide use the same clip and translation for painting
// and pointer events. A fully obscured row cannot be selected during its delay.
#[derive(Clone, Copy)]
struct GridFrame {
    clip: Rectangle,
    offset: Vector,
    veil: f32,
}
impl GridFrame {
    fn cursor(self, cursor: mouse::Cursor) -> mouse::Cursor {
        if self.veil >= 1. || !cursor.is_over(self.clip) {
            mouse::Cursor::Unavailable
        } else {
            cursor - self.offset
        }
    }
}

impl<M> Motion<'_, M> {
    fn in_flight(&self, s: &State) -> bool {
        !self.reduce
            && match self.effect {
                AtlasPlane(_, Some(slide)) => slide.start.elapsed() < slide.duration(),
                AtlasExpand(
                    _,
                    atlas::Part::Retract(..)
                    | atlas::Part::Depart
                    | atlas::Part::Inspector(atlas::Inspector { closing: true, .. }),
                ) => true,
                AtlasExpand(..) => s.phase < 0.96,
                _ => false,
            }
    }
    fn outgoing_atlas_layer(&self) -> bool {
        matches!(self.effect, AtlasPlane(plane,slide) if plane.outgoing(slide))
    }
    fn leaving_panel(&self) -> bool {
        matches!(&self.effect, Depth(count, level, Some(_)) if count.get() == *level + 1)
    }

    fn grid_frame(
        &self,
        state: &State,
        bounds: Rectangle,
        viewport: &Rectangle,
    ) -> Option<GridFrame> {
        if self.reduce {
            return None;
        }
        if let Page(_, pending) | Outgoing(_, pending) | FilterPage(_, pending) = self.effect {
            return (state.index.is_some() && (state.at.is_some() || pending.is_some())).then(
                || GridFrame {
                    clip: bounds.intersection(viewport).unwrap_or_default(),
                    offset: Vector::new(state.phase, 0.),
                    veil: 1. - state.value,
                },
            );
        }
        state.at?;
        let (clip, travel, veil) = match self.effect {
            Item(index) => {
                // Keep the row inside the viewport even at the outside edges of a grid.
                let travel = if index.is_multiple_of(2) {
                    (viewport.x + viewport.width - bounds.x - bounds.width).clamp(0., 21.)
                } else {
                    -(bounds.x - viewport.x).clamp(0., 21.)
                };
                (
                    bounds.expand(21.),
                    travel,
                    1. - ease_motion(state.phase, 0.2, 0.72, 0.22),
                )
            }
            Switch(..) | PanelSwitch(..) => (bounds, state.origin * 22., 1. - state.value),
            _ => return None,
        };
        Some(GridFrame {
            clip: clip.intersection(viewport).unwrap_or_default(),
            offset: Vector::new(travel * veil, 0.),
            veil,
        })
    }

    fn cursor(
        &self,
        state: &State,
        cursor: mouse::Cursor,
        bounds: Rectangle,
        viewport: &Rectangle,
    ) -> mouse::Cursor {
        if self.in_flight(state) {
            return mouse::Cursor::Unavailable;
        }
        if let ClipBounds(reveal) = self.effect
            && !cursor.is_over(reveal.map_or(bounds, |reveal| reveal.clip(bounds)))
        {
            return mouse::Cursor::Unavailable;
        }
        if let Depth(_, _, None) = self.effect
            && !self.reduce
            && state.at.is_some()
        {
            return cursor - panel_offset(state.value);
        }
        if let Some(frame) = self.grid_frame(state, bounds, viewport) {
            frame.cursor(cursor)
        } else {
            self.row_cursor(state, cursor, bounds)
        }
    }

    // None means the row is still hidden. Hit testing and floating menus
    // must track the same last-painted displacement through a stagger delay.
    fn row_offset(&self, state: &State) -> Option<Vector> {
        if self.reduce {
            return Some(Vector::ZERO);
        }
        if let Cascade(ms, index) = self.effect
            && ms < 400.
        {
            let progress = cascade_progress(ms, index);
            return (progress > 0.).then_some(Vector::new(CASCADE_SHIFT * (1. - progress), 0.));
        }
        if let WizardRow(Some(start), row) = self.effect {
            if state.at != Some(start) || state.index != row || state.value <= 0. {
                return None;
            }
            return Some(Vector::new(
                row.map_or(0., |i| wizard_offset(i, state.value)),
                0.,
            ));
        }
        if let FilterRow(Some(start), delay) = self.effect {
            let at = start + std::time::Duration::from_millis(delay);
            if state.at == Some(at) {
                return (state.value > 0.).then_some(Vector::new((1. - state.value) * 12., 0.));
            }
            if Instant::now() <= at {
                return None;
            }
        }
        Some(Vector::ZERO)
    }

    fn row_cursor(&self, state: &State, cursor: mouse::Cursor, bounds: Rectangle) -> mouse::Cursor {
        // Unlike the note rows, the wizard clips each group at its final bounds.
        if !self.reduce
            && matches!(self.effect, WizardRow(Some(_), _))
            && state.value < 1.
            && !cursor.is_over(bounds)
        {
            return mouse::Cursor::Unavailable;
        }
        self.row_offset(state)
            .map_or(mouse::Cursor::Unavailable, |delta| cursor - delta)
    }
}
impl<M> Widget<M, Theme, Renderer> for Motion<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            kind: Some(std::mem::discriminant(&self.effect)),
            index: match self.effect {
                VirtualRows(start, _) => Some(start),
                _ => None,
            },
            ..State::default()
        })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, t: &mut Tree) {
        // Iced reuses slots by widget type. A timer or queued menu click
        // belongs to its original effect, even if the child remains the same.
        if t.state.downcast_ref::<State>().kind != Some(std::mem::discriminant(&self.effect)) {
            t.state = self.state();
        }
        if let VirtualRows(start, end) = self.effect {
            // Column diffs by position. Align the overlapping row trees first,
            // even when both ends move and the child count stays the same.
            let old = t
                .state
                .downcast_mut::<State>()
                .index
                .replace(start)
                .unwrap();
            let rows = &mut t.children[0].children;
            if start > old {
                rows.drain(..(start - old).min(rows.len()));
            } else if start < old {
                rows.truncate(end.saturating_sub(old));
                let added = (old - start).min(end - start);
                rows.splice(..0, (0..added).map(|_| Tree::empty()));
            }
        }
        t.diff_children(std::slice::from_ref(&self.content))
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        // Column drops zero-sized children. Keep the folded strip mounted.
        if matches!(self.effect, ClipBounds(_)) {
            return Size::new(self.content.as_widget().size().width, iced::Length::Shrink);
        }
        self.content.as_widget().size_hint()
    }
    fn layout(&mut self, t: &mut Tree, r: &Renderer, l: &layout::Limits) -> layout::Node {
        if let ClipBounds(Some(reveal)) = self.effect {
            // Lay out the tabs at full height even while only a sliver is exposed.
            let node = self
                .content
                .as_widget_mut()
                .layout(&mut t.children[0], r, l);
            if reveal.progress < 1. {
                let size = Size::new(node.size().width, node.size().height * reveal.progress);
                return layout::Node::with_children(size, node.children().to_vec());
            }
            return node;
        }
        if let Spacer(inset) = &self.effect {
            return layout::Node::new(Size::new(0., inset.get()));
        }
        if let MeasureInset(inset) = &self.effect {
            // The surrounding stack fills the viewport, but the panels shrink to content.
            let node = self
                .content
                .as_widget_mut()
                .layout(&mut t.children[0], r, &l.loose());
            inset.set(node.size().height);
            return node;
        }
        self.content
            .as_widget_mut()
            .layout(&mut t.children[0], r, l)
    }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &Renderer, o: &mut dyn Operation) {
        if self.outgoing_atlas_layer()
            || matches!(self.effect, ClipBounds(_)) && l.bounds().height <= 0.
        {
            return;
        }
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
        if let AtlasGlass(Some((panel, flight))) = self.effect
            && matches!(e, Event::Mouse(mouse::Event::WheelScrolled { .. }))
        {
            let phase = if flight.is_some() && !self.reduce {
                t.state.downcast_ref::<State>().phase
            } else {
                1.
            };
            if c.land().is_over(panel.bounds(l.bounds(), phase)) {
                sh.capture_event();
                return;
            }
        }
        // Both sliding pages use exactly the same redraw timestamp. A hidden
        // page must never process input or open a popup above the new one.
        let s = t.state.downcast_mut::<State>();
        if let Event::Window(iced::window::Event::RedrawRequested(now)) = e {
            match self.effect {
                AtlasPlane(_, Some(slide)) => s.phase = slide.position(*now),
                AtlasExpand(flight, _) | AtlasGlass(Some((_, Some(flight)))) => {
                    s.phase = flight.fraction(*now)
                }
                _ => {}
            }
        } else if self.in_flight(s) {
            // A moving target is not clickable yet, but pressing it must not
            // count as a background click. Empty space can still reverse a flight.
            if let AtlasExpand(flight, part) = self.effect
                && matches!(
                    e,
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                )
                && let Some(cursor) = c.position()
            {
                let (delta, scale) = part.frame(flight, s.phase);
                let b = l.bounds();
                let hit = match part {
                    atlas::Part::Sphere | atlas::Part::Moon(_) => {
                        cursor.distance(b.center() + delta) <= b.width * scale * 0.5
                    }
                    atlas::Part::Title | atlas::Part::Inspector(_) => (b + delta).contains(cursor),
                    atlas::Part::Label => atlas::plaque(b, delta, scale).1.contains(cursor),
                    _ => false,
                };
                if scale > 0.005 && hit {
                    sh.capture_event();
                }
            }
            return;
        }
        if self.outgoing_atlas_layer()
            || matches!(self.effect, TitleGhost)
            || matches!(self.effect, ClipBounds(_)) && l.bounds().height <= 0.
        {
            return;
        }
        if matches!(self.effect, HomeValue { loading: true, .. })
            && !matches!(e, Event::Window(iced::window::Event::RedrawRequested(_)))
        {
            return;
        }
        if matches!(self.effect, InlineMenu) && menu_press(e) {
            if c.is_over(l.bounds()) && s.closing.is_some() {
                sh.capture_event();
                return;
            }
            // The overlay schedules dismissal. Leave this press for the next
            // control, including its matching release while the list collapses.
            if s.closing.as_ref().is_some_and(|close| !close.inside) {
                return;
            }
            if self.reduce && !c.is_over(l.bounds()) && s.tip_at.take().is_some() {
                let mut messages = Vec::new();
                self.content.as_widget_mut().update(
                    &mut t.children[0],
                    e,
                    l,
                    c,
                    r,
                    cb,
                    &mut Shell::new(&mut messages),
                    v,
                );
                for message in messages {
                    sh.publish(message);
                }
                sh.invalidate_layout();
                sh.request_redraw();
                return;
            }
        }
        // iced sends outside clicks to the field, selections to its overlay.
        // Keep each event with its original owner until the reveal collapses.
        if matches!(self.effect, Menu | IconMenu(_) | InlineMenu)
            && s.closing
                .as_ref()
                .is_some_and(|close| !close.inside && (self.reduce || close.ready(e)))
            && let Some(close) = s.closing.take()
        {
            self.content.as_widget_mut().update(
                &mut t.children[0],
                &close.event,
                l,
                close.cursor,
                r,
                cb,
                sh,
                v,
            );
            sh.invalidate_layout();
            sh.request_redraw();
            return;
        }
        let c = self.cursor(s, c, l.bounds(), v);
        let was_captured = sh.is_event_captured();
        let previous_press = PRESSED.get();
        // The final bounds are no longer hit targets during the exit zoom.
        // Keep advancing the panel itself without forwarding input or
        // scheduling work from controls that are about to disappear.
        if !self.leaving_panel() {
            self.content
                .as_widget_mut()
                .update(&mut t.children[0], e, l, c, r, cb, sh, v);
        }
        // A pick list without its current value captures command-wheel but
        // cannot find the adjacent item. Keep iced's hover and modifier checks.
        if let Some(step) = &self.wheel_step
            && !was_captured
            && sh.is_event_captured()
            && let Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { y, .. },
            }) = e
            && let Some(message) = step(*y)
        {
            sh.publish(message);
        }
        if let Some(on_fit) = self.on_fit
            && matches!(e, Event::Window(iced::window::Event::RedrawRequested(_)))
            && l.children()
                .next()
                .is_some_and(|child| child.bounds().height <= l.bounds().height)
        {
            sh.publish(on_fit());
        }
        if matches!(
            self.effect,
            VirtualRows(..)
                | ClipBounds(_)
                | ScrollFit
                | MeasureInset(_)
                | Spacer(_)
                | Glass(_)
                | AtlasPosters(_)
                | AtlasPiece(_)
                | AtlasGlass(_)
        ) {
            return;
        }
        if matches!(self.effect, FramePacer) {
            pace(e, sh);
            return;
        }
        let b = l.bounds();
        if let Press(enabled, ref hover) = self.effect {
            if !enabled || self.reduce || !b.intersects(v) {
                hover.set(None);
                s.at = None;
                s.pressed = None;
                s.tip_at = None;
                s.value = 0.;
                s.to = 0.;
                return;
            }
            // Hover is independent of the click spring. A reversal starts
            // at the currently visible fill and only the fill is interpolated.
            if let Event::Window(iced::window::Event::RedrawRequested(now)) = e {
                let target = if c.is_over(b) && c.is_over(*v) {
                    1.
                } else {
                    0.
                };
                if target != s.to {
                    s.from = s.value;
                    s.to = target;
                    s.tip_at = Some(*now);
                }
                if let Some(at) = s.tip_at {
                    let t = (now.saturating_duration_since(at).as_secs_f32() / 0.1).min(1.);
                    s.value = s.to + (s.from - s.to) * (1. - t).powi(3);
                    if t < 1. {
                        sh.request_redraw()
                    } else {
                        s.tip_at = None
                    }
                }
                hover.set(s.tip_at.map(|_| s.value));
            }
            if matches!(
                e,
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                    | Event::Touch(iced::touch::Event::FingerLifted { .. })
            ) && !was_captured
                && previous_press == PRESSED.get()
                && sh.is_event_captured()
                && c.is_over(b)
            {
                let now = Instant::now();
                s.pressed = Some(now);
                PRESSED.set(Some(now));
                s.failed = false;
                s.at = Some(now);
                sh.request_redraw()
            }
        }
        if matches!(e, Event::Mouse(iced::mouse::Event::CursorMoved { .. }))
            && matches!(self.effect, Timeline { .. })
            && c.is_over(b)
            && c.is_over(*v)
        {
            let chosen = self.effect.closest(l, v, c, s);
            if chosen.map(|(i, _, _)| i) != s.index {
                let now = Instant::now();
                s.advance_ring(now);
                s.track_row(chosen, v.y - b.y, v.height, now, self.reduce);
                sh.request_redraw();
            }
            return;
        }
        let Event::Window(iced::window::Event::RedrawRequested(now)) = e else {
            return;
        };
        let now = *now;
        let ms = match &self.effect {
            AtlasPlane(_, slide) => {
                if let Some(slide) = slide
                    && !self.reduce
                    && now.saturating_duration_since(slide.start) < slide.duration()
                {
                    sh.request_redraw();
                }
                return;
            }
            BottomEdge(..) | AtlasExpand(..) | TitleShift(..) | TitleGhost | Cascade(..)
            | SectionMarker(..) | Menu | IconMenu(_) | InlineMenu => return,
            HomeValue { loading, order, .. } => {
                let visible = b.intersects(v) && !self.reduce;
                if *loading {
                    let at = *s.at.get_or_insert(now);
                    s.index = Some(0);
                    s.phase = if visible {
                        now.saturating_duration_since(at).as_secs_f32()
                    } else {
                        0.
                    };
                    if visible {
                        sh.request_redraw()
                    }
                    return;
                }
                if s.index.replace(1) == Some(0) && visible {
                    s.target(0., now, true);
                    s.target(
                        1.,
                        now + std::time::Duration::from_millis(*order as u64 * 23),
                        false,
                    );
                } else if !visible || s.at.is_none() {
                    s.target(1., now, true)
                }
                if let Some(at) = s.at
                    && at > now
                {
                    sh.request_redraw_at(at);
                    return;
                }
                285.
            }
            Press(..) | Check(_) | Waiting(_) | Spinner | Item(_) => {
                if let Check(on) = self.effect
                    && s.index
                        .replace(on as usize)
                        .is_some_and(|old| old != on as usize)
                {
                    s.at = Some(now)
                }
                if matches!(self.effect, Press(..))
                    && s.pressed.is_some()
                    && FAILED.get() == s.pressed
                    && !s.failed
                {
                    s.failed = true;
                    s.at = Some(now)
                }
                if let Item(i) = self.effect {
                    match s.index.replace(i) {
                        None if i < 3 => {
                            s.at = Some(now + std::time::Duration::from_millis(i as u64 * 56))
                        }
                        // A virtual slot recycled for another row isn't an entrance.
                        Some(old) if old != i => s.at = None,
                        _ => {}
                    }
                }
                if self.reduce || !b.intersects(v) {
                    s.at = None;
                    s.phase = 0.;
                    return;
                }
                if matches!(self.effect, Spinner) {
                    if s.key.as_deref() != Some("spinner") {
                        s.key = Some("spinner".to_owned());
                        s.at = None;
                    }
                    s.phase = now
                        .saturating_duration_since(*s.at.get_or_insert(now))
                        .as_secs_f32();
                    sh.request_redraw();
                    return;
                }
                if matches!(self.effect, Waiting(_)) {
                    if s.key.as_deref() != Some("waiting") {
                        s.key = Some("waiting".to_owned());
                        s.at = None
                    }
                    let show = *s
                        .at
                        .get_or_insert(now + std::time::Duration::from_millis(150));
                    if now < show {
                        s.phase = -1.;
                        sh.request_redraw_at(show);
                    } else {
                        s.phase = now.saturating_duration_since(show).as_secs_f32();
                        sh.request_redraw();
                    }
                    return;
                }
                if let Some(at) = s.at {
                    let ms = match self.effect {
                        Check(_) => 220.,
                        Item(_) => 270.,
                        _ if s.failed => 180.,
                        _ => 245.,
                    };
                    s.phase =
                        (now.saturating_duration_since(at).as_secs_f32() * 1000. / ms).min(1.);
                    if at > now {
                        sh.request_redraw_at(at)
                    } else if s.phase < 1. {
                        sh.request_redraw()
                    } else {
                        s.at = None
                    }
                }
                return;
            }
            Rail(i) | RailVertical(i) => {
                let Some(tab) = l.children().nth(*i) else {
                    return;
                };
                let rect = tab.bounds();
                let snap = self.reduce || s.index.is_none();
                let x = if matches!(self.effect, RailVertical(_)) {
                    rect.y - b.y
                } else {
                    rect.x - b.x
                };
                if snap || s.index != Some(*i) || s.to != x || s.width != rect.width {
                    s.initial_width = if snap {
                        rect.width
                    } else {
                        s.width + (s.initial_width - s.width) * s.phase
                    };
                    s.width = rect.width;
                    s.target(x, now, snap);
                    s.index = Some(*i);
                }
                if let Some(at) = s.at {
                    let elapsed = now.saturating_duration_since(at).as_secs_f32() / 0.26;
                    s.phase = 1. - ease_motion(elapsed, 0.2, 0.78, 0.25);
                    s.value = s.to + (s.from - s.to) * s.phase;
                    if elapsed < 1. {
                        sh.request_redraw()
                    } else {
                        s.at = None
                    }
                }
                return;
            }
            Depth(count, level, close) | Shade(count, level, close, _) => {
                let above = count.get().saturating_sub(level + 1);
                let leaving = close.is_some() && above == 0;
                // An already mounted parent is stationary under its child.
                if above > 0 {
                    s.index = Some(*level);
                    s.target(1., now, true);
                    return;
                }
                let shade = matches!(self.effect, Shade(..));
                let initial = if shade { 0. } else { 0.91 };
                if s.index.replace(*level).is_none() {
                    s.target(initial, now, true)
                }
                s.target(if leaving { 0. } else { 1. }, now, self.reduce);
                if let Some(start) = close
                    && s.at.is_some()
                {
                    s.at = Some(*start)
                }
                match (*level > 0, leaving) {
                    (true, true) => 194.,
                    (true, false) => 270.,
                    (false, true) => 223.,
                    (false, false) => 310.,
                }
            }
            Page(index, pending) | Outgoing(index, pending) | FilterPage(index, pending) => {
                s.page_frame(
                    *index,
                    *pending,
                    now,
                    self.reduce,
                    matches!(self.effect, Outgoing(..) | FilterPage(..)),
                );
                if s.at.is_some() {
                    sh.request_redraw()
                }
                return;
            }
            Invalid(on) => {
                s.target(if *on { 1. } else { 0. }, now, self.reduce);
                150.
            }
            StampExit(start) => {
                let exit = *start + std::time::Duration::from_millis(1080);
                if self.reduce || !b.intersects(v) {
                    s.phase = 0.;
                } else if now < exit {
                    s.phase = 0.;
                    sh.request_redraw_at(exit);
                } else {
                    s.phase = (now.saturating_duration_since(exit).as_secs_f32() / 0.24).min(1.);
                    if s.phase < 1. {
                        sh.request_redraw()
                    }
                }
                return;
            }
            Stamp(start, _) => {
                s.phase = if self.reduce {
                    1.
                } else {
                    (now.saturating_duration_since(*start).as_secs_f32() / 0.47).min(1.)
                };
                if s.phase < 1. && b.intersects(v) {
                    sh.request_redraw()
                }
                return;
            }
            Fill(p, _) | Ring(p, _, _) | LiveRing(p, _, _) => {
                let p = p.clamp(0., 1.);
                let mounted = matches!(self.effect, LiveRing(..)) && s.index.replace(0).is_none();
                if mounted || self.reduce || !b.intersects(v) {
                    s.target(p, now, true);
                    return;
                }
                // Retarget from the visible fraction, including rapid import updates.
                if let Some(at) = s.at {
                    let u = (now.saturating_duration_since(at).as_secs_f32() / 0.25).min(1.);
                    s.value = s.from + (s.to - s.from) * u;
                    s.phase = u;
                    if u >= 1. {
                        s.at = None
                    }
                }
                if s.to != p {
                    s.phase = 0.;
                    s.target(p, now, false)
                }
                if s.at.is_some() {
                    sh.request_redraw()
                }
                return;
            }

            FilterRow(start, delay) => {
                s.at = None;
                s.value = 1.;
                if let Some(start) = start
                    && !self.reduce
                    && b.intersects(v)
                {
                    let at = *start + std::time::Duration::from_millis(*delay);
                    let duration = 0.220;
                    let t = now.saturating_duration_since(at).as_secs_f32() / duration;
                    if t < 1. {
                        s.at = Some(at);
                        s.value = ease_motion(t, 0.2, 0.74, 0.24);
                        if now < at {
                            sh.request_redraw_at(at)
                        } else {
                            sh.request_redraw()
                        }
                    }
                }
                return;
            }
            WizardRow(start, row) => {
                // Use one frame timestamp for every group, even when drawing
                // the large image between rows takes a few milliseconds.
                s.at = *start;
                s.index = *row;
                s.value = if let Some(start) = start
                    && !self.reduce
                    && b.intersects(v)
                {
                    let at = *start + wizard_delay(row.unwrap_or_default());
                    if now < at {
                        s.value = 0.;
                        sh.request_redraw_at(at);
                        return;
                    }
                    wizard_progress(
                        now.saturating_duration_since(*start),
                        row.unwrap_or_default(),
                    )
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
                s.advance_ring(now);
                let chosen = self.effect.closest(l, v, c, s);
                s.track_row(chosen, v.y - b.y, v.height, now, self.reduce);
                if s.at.is_some() {
                    sh.request_redraw();
                }
                return;
            }
            AtlasMoon(_, on) | AtlasDim(on) => {
                s.target(
                    if *on { 1. } else { 0. },
                    now,
                    self.reduce || s.index.is_none() || !b.intersects(v),
                );
                s.index = Some(1);
                280.
            }
            Hover | EpisodeStar { .. } => {
                s.target(
                    if c.is_over(b) && c.is_over(*v) {
                        1.
                    } else {
                        0.
                    },
                    now,
                    self.reduce || !b.intersects(v),
                );
                165.
            }
            _ => {
                let key = match &self.effect {
                    Panel => "panel",

                    Warning => "warning",
                    Photo(k) => k.as_str(),
                    Notice(_, key) => key.as_str(),
                    Toast(key) => key,
                    Slide(k) | Switch(_, k) | PanelSwitch(_, k) => k.as_str(),
                    Review(style) => match style {
                        ReviewStyle::Cascade => "cascade",
                        ReviewStyle::Scan => "scan",
                        ReviewStyle::Assemble => "assemble",
                    },
                    Episode(_, a, b) => match (a, b) {
                        (true, true) => "repeat",
                        (true, false) => "done",
                        (false, true) => "partial",
                        _ => "pending",
                    },
                    _ => unreachable!(),
                };
                // Settle offscreen content and recycled virtual episode slots.
                // Keep the mark so scrolling it back into view does not animate it.
                let settle = match self.effect {
                    Episode(number, ..) => {
                        s.index.replace(number as usize) != Some(number as usize)
                            || !b.intersects(v)
                    }
                    Photo(_) | Toast(_) => !b.intersects(v),
                    _ => false,
                };
                if settle {
                    if s.key.as_deref() != Some(key) {
                        s.key = Some(key.to_owned());
                    }
                    s.target(1., now, true);
                    return;
                }
                let end = match self.effect {
                    Notice(end, _) => Some(end),
                    _ => None,
                };
                if end.is_some() && s.key.as_deref() == Some(key) && s.notice_end != end {
                    s.notice_end = end;
                    s.target(1., now, self.reduce);
                } else if s.key.as_deref() != Some(key) || s.notice_end != end {
                    s.notice_end = end;
                    let skip = s.key.is_none()
                        && matches!(self.effect, Slide(_) | Switch(..) | PanelSwitch(..));
                    if let Switch(i, _) | PanelSwitch(i, _) = self.effect {
                        s.origin = if s.index.replace(i).is_some_and(|old| old > i) {
                            -1.
                        } else {
                            1.
                        };
                    }
                    s.key = Some(key.to_owned());
                    s.target(0., now, true);
                    s.target(1., now, self.reduce || skip);
                } else if self.reduce {
                    s.target(1., now, true)
                }
                if let Notice(end, _) = self.effect
                    && !self.reduce
                {
                    let leave = end - std::time::Duration::from_millis(169);
                    if now < leave {
                        sh.request_redraw_at(leave)
                    } else if now < end {
                        s.target(0., now, false);
                        if s.at.is_some() {
                            s.at = Some(leave);
                        }
                    } else {
                        s.target(0., now, true)
                    }
                }
                match self.effect {
                    Notice(..) if s.to == 0. => 169.,
                    Notice(..) | Toast(_) => 235.,
                    Warning => 210.,
                    Photo(_) => 320.,
                    Panel => 310.,

                    Slide(_) => 260.,
                    Switch(..) | PanelSwitch(..) => 192.,
                    Review(_) => 420.,
                    Episode(..) => 330.,
                    _ => unreachable!(),
                }
            }
        };
        if let Some(at) = s.at
            && s.to == 0.
            && matches!(self.effect, Depth(..) | Shade(..) | Notice(..))
        {
            let t = now.saturating_duration_since(at).as_secs_f32() * 1000. / ms;
            // Leave room for the native text to fade before the frame moves.
            let t = if matches!(self.effect, Depth(..)) {
                t * t.sqrt()
            } else {
                t
            };
            s.value = s.from * exit_visibility(t);
            if t >= 1. {
                s.at = None;
            }
        } else if let Some(at) = s.at
            && matches!(self.effect, Depth(..) | Shade(..))
        {
            let t = now.saturating_duration_since(at).as_secs_f32() * 1000. / ms;
            s.value = s.to + (s.from - s.to) * exit_visibility(t);
            if t >= 1. {
                s.at = None;
            }
        } else if let Some(at) = s.at
            && matches!(self.effect, Switch(..) | PanelSwitch(..) | Photo(_))
        {
            let elapsed = now.saturating_duration_since(at).as_secs_f32() * 1000. / ms;
            let x = if matches!(self.effect, Switch(..) | PanelSwitch(..)) {
                0.18
            } else {
                0.2
            };
            let k = ease_motion(elapsed, x, 0.72, if x == 0.2 { 0.22 } else { 0.21 });
            s.value = s.from + (s.to - s.from) * k;
            if elapsed >= 1. {
                s.at = None
            }
        } else {
            s.tick(now, ms);
        }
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
        if self.outgoing_atlas_layer()
            || self.in_flight(t.state.downcast_ref::<State>())
            || matches!(self.effect, TitleGhost)
            || self.leaving_panel()
            || matches!(self.effect, ClipBounds(_)) && l.bounds().height <= 0.
        {
            return mouse::Interaction::None;
        }
        let c = self.cursor(t.state.downcast_ref::<State>(), c, l.bounds(), v);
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
        if self.outgoing_atlas_layer()
            || self.in_flight(t.state.downcast_ref::<State>())
            || matches!(self.effect, TitleGhost)
            || self.leaving_panel()
            || matches!(self.effect, ClipBounds(_)) && l.bounds().height <= 0.
        {
            return None;
        }
        // Overlay anchors are in window coordinates. Compose with the
        // parent's translation (including any scroll offset), not the cursor.
        let s = t.state.downcast_ref::<State>();
        let tr = if matches!(self.effect, Depth(_, _, None)) && !self.reduce && s.at.is_some() {
            tr + panel_offset(s.value)
        } else if let Some(frame) = self.grid_frame(s, l.bounds(), v) {
            if frame.veil >= 1. {
                return None;
            }
            tr + frame.offset
        } else {
            tr + self.row_offset(s)?
        };
        let child = self
            .content
            .as_widget_mut()
            .overlay(&mut t.children[0], l, r, v, tr);
        let s = t.state.downcast_mut::<State>();
        if !matches!(
            self.effect,
            Menu | IconMenu(_) | InlineMenu | Hover | Episode(..)
        ) {
            return child;
        }
        let icons = match &self.effect {
            IconMenu(icons) => Some(icons),
            _ => None,
        };
        let instant = self.reduce && s.closing.is_none();
        if instant && matches!(self.effect, Hover | Episode(..)) {
            s.tip_at = None;
            return child;
        }
        let Some(child) = child else {
            s.tip_at = None;
            s.closing = None;
            return None;
        };
        let start = *s.tip_at.get_or_insert_with(Instant::now);
        Some(overlay::Element::new(Box::new(Pop {
            icons,
            instant,
            child,
            start,
            anchor: matches!(self.effect, Menu | IconMenu(_) | InlineMenu)
                .then_some(l.bounds().center_y() + tr.y),
            inline: matches!(self.effect, InlineMenu),
            closing: &mut s.closing,
        })))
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
        if matches!(self.effect, ClipBounds(_)) && l.bounds().height <= 0. {
            return;
        }
        let b = l.bounds();
        let s = t.state.downcast_ref::<State>();
        let grid = self.grid_frame(s, b, v);
        let c = if matches!(self.effect, TitleGhost) || self.leaving_panel() || self.in_flight(s) {
            mouse::Cursor::Unavailable
        } else if matches!(self.effect, Depth(..)) {
            self.cursor(s, c, b, v)
        } else {
            grid.map_or_else(|| self.row_cursor(s, c, b), |frame| frame.cursor(c))
        };
        let draw = |r: &mut Renderer| {
            self.content
                .as_widget()
                .draw(&t.children[0], r, theme, style, l, c, v)
        };
        // Iced batches quads below text, images and child clips within a layer.
        // Put the fade in its own subsequent layer, clipped to the viewport.
        let fade = |r: &mut Renderer, bounds: Rectangle, radius: f32, color: Color| {
            if color.a > 0.
                && let Some(clip) = bounds.intersection(v)
            {
                r.with_layer(clip, |r| {
                    r.fill_quad(
                        renderer::Quad {
                            bounds,
                            border: iced::border::rounded(radius),
                            ..Default::default()
                        },
                        color,
                    );
                });
            }
        };
        if let AtlasExpand(flight, part) = self.effect {
            let (delta, scale) = part.frame(flight, if self.reduce { 1. } else { s.phase });
            if scale <= 0.005 {
                return;
            }
            let paint = |r: &mut Renderer, visible: Rectangle| {
                self.content
                    .as_widget()
                    .draw(&t.children[0], r, theme, style, l, c, &visible)
            };
            if matches!(part, atlas::Part::Label) {
                // Reveal the plaque at its native font size. Zooming text
                // would populate the glyph cache with a new size every frame.
                let (shift, reveal) = atlas::plaque(b, delta, scale);
                if scale == 1. && shift == Vector::ZERO {
                    draw(r);
                } else if let Some(clip) = reveal.intersection(v) {
                    r.with_layer(clip, |r| {
                        r.with_translation(shift, |r| paint(r, *v - shift))
                    });
                }
            } else {
                let visible = atlas::local_viewport(*v, b.center(), delta, scale);
                r.with_translation(delta, |r| zoom(r, b, scale, |r| paint(r, visible)));
            }
            return;
        }
        // The list is already travelling with the page. A frozen entrance
        // animation on the outgoing layer must not hide a newly visible row.
        if matches!(self.effect, Item(_) | Switch(..)) && atlas::header::current().is_some() {
            draw(r);
            return;
        }
        if let AtlasPiece(piece) = self.effect {
            if let Some(frame) = atlas::header::current() {
                frame.draw(piece, r, theme, l, *v, |r, color| {
                    let style = renderer::Style {
                        text_color: color.unwrap_or(style.text_color),
                    };
                    self.content.as_widget().draw(
                        &t.children[0],
                        r,
                        theme,
                        &style,
                        l,
                        mouse::Cursor::Unavailable,
                        v,
                    )
                });
            } else {
                draw(r);
            }
            return;
        }
        if let AtlasPlane(plane, slide) = self.effect {
            if slide.is_none() || self.reduce {
                draw(r);
                return;
            }
            let k = s.phase;
            match plane {
                atlas::Plane::Sky => {
                    let k = if slide.is_some_and(|s| s.split) {
                        atlas::header::ease(k, 0.03, 0.96)
                    } else {
                        k
                    };
                    if k > 0. {
                        draw(r);
                        fade(r, b, 0., theme.palette().background.scale_alpha(1. - k));
                    }
                }
                _ if slide.is_some_and(|s| s.split) => {
                    atlas::header::scoped(
                        atlas::header::Frame {
                            p: k,
                            directory: plane == atlas::Plane::Atlas,
                            page: b,
                            tabs: b,
                        },
                        || draw(r),
                    );
                }
                _ => {
                    let x = if plane == atlas::Plane::Atlas {
                        1. - k
                    } else {
                        -k
                    };
                    let offset = Vector::new((x * b.width).round(), 0.);
                    if let Some(clip) = (b + offset)
                        .intersection(&b)
                        .and_then(|rect| rect.intersection(v))
                    {
                        r.with_layer(clip, |r| r.with_translation(offset, draw));
                    }
                }
            }
            return;
        }
        if let TitleShift(offset, opacity) = self.effect {
            if opacity > 0.
                && let Some(clip) = b.intersection(v)
            {
                // Child layers may establish their own clip, so constrain their viewport too.
                r.with_layer(clip, |r| {
                    r.with_translation(offset, |r| {
                        self.content.as_widget().draw(
                            &t.children[0],
                            r,
                            theme,
                            style,
                            l,
                            c,
                            &(clip - offset),
                        )
                    })
                });
                fade(
                    r,
                    clip,
                    0.,
                    super::theme::surface(theme).scale_alpha(1. - opacity),
                );
            }
            return;
        }
        if let ClipBounds(reveal) = self.effect {
            let mask = reveal.map_or(b, |reveal| reveal.clip(b));
            if let Some(clip) = mask.intersection(v) {
                r.with_layer(clip, |r| {
                    self.content
                        .as_widget()
                        .draw(&t.children[0], r, theme, style, l, c, &clip)
                });
            }
            return;
        }
        if let AtlasMoon(_, on) | AtlasDim(on) = self.effect {
            let k = if s.index.is_none() || self.reduce {
                if on { 1. } else { 0. }
            } else {
                s.value
            };
            if let AtlasMoon(delta, _) = self.effect {
                if k > 0.01 {
                    r.with_translation(delta * ((1. - k) * 0.48), |r| zoom(r, b, k, draw));
                }
            } else {
                draw(r);
                fade(
                    r,
                    b,
                    b.width / 2.,
                    super::theme::surface(theme).scale_alpha(k * 0.64),
                );
            }
            return;
        }
        if let EpisodeStar {
            left,
            right,
            watched,
            ink,
        } = self.effect
        {
            // Only the halo changes radius. Draw each half of the track at
            // the same fixed baseline even during rapid pointer reversals.
            let x = b.center_x();
            let y = b.y + 11.;
            let muted = super::theme::muted(super::theme::light(theme));
            let surface = super::theme::surface(theme);
            for (link, start) in [(left, b.x), (right, x)] {
                if let Some(on) = link {
                    r.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: start,
                                y: y - 1.,
                                width: b.width / 2. + 0.25,
                                height: 2.,
                            },
                            ..Default::default()
                        },
                        if on { ink } else { muted.scale_alpha(0.27) },
                    );
                }
            }
            let circle = |radius: f32| renderer::Quad {
                bounds: Rectangle {
                    x: x - radius,
                    y: y - radius,
                    width: 2. * radius,
                    height: 2. * radius,
                },
                border: iced::Border::default().rounded(radius),
                ..Default::default()
            };
            let k = s.value.clamp(0., 1.);
            r.fill_quad(circle(6.), surface);
            if k > 0. {
                let mut halo = circle(6.5 + 3.5 * k);
                halo.border = halo.border.width(1.4).color(ink.scale_alpha(k * 0.86));
                halo.shadow = iced::Shadow {
                    color: ink.scale_alpha(k * 0.42),
                    blur_radius: 8. * k,
                    ..Default::default()
                };
                r.fill_quad(halo, surface);
            }
            r.fill_quad(
                circle(6.),
                if watched {
                    ink.scale_alpha(0.19)
                } else {
                    muted.scale_alpha(0.12)
                },
            );
            let mut point = circle(if watched { 4. } else { 3.5 });
            if !watched {
                point.border = point
                    .border
                    .width(1.4)
                    .color(if k > 0. { ink } else { muted });
            }
            r.fill_quad(point, if watched { ink } else { surface });
            draw(r);
            return;
        }
        if let AtlasPosters(top) = self.effect {
            s.posters.miniatures(top, || draw(r));
            return;
        }
        if let AtlasGlass(inspector) = self.effect {
            draw(r);
            if let Some((panel, flight)) = inspector {
                let phase = if flight.is_some() && !self.reduce {
                    s.phase
                } else {
                    1.
                };
                let rect = panel.bounds(b, phase);
                if let Some(clip) = rect.intersection(&b).and_then(|c| c.intersection(v)) {
                    // Sample only the patch of sky and map under the moving sheet.
                    super::glass::paint(
                        &s.glass,
                        r,
                        theme.palette().background,
                        super::glass::sample_bounds(rect),
                        &[clip],
                        |sample, strip| {
                            self.content.as_widget().draw(
                                &t.children[0],
                                sample,
                                theme,
                                style,
                                l,
                                mouse::Cursor::Unavailable,
                                &strip,
                            )
                        },
                    );
                }
            }
            return;
        }
        if let Glass(panels) = &self.effect {
            s.posters.frame(panels.at_top, || {
                draw(r);
                panels.paint(&s.glass, r, theme, b, |sample, strip| {
                    self.content.as_widget().draw(
                        &t.children[0],
                        sample,
                        theme,
                        style,
                        l,
                        mouse::Cursor::Unavailable,
                        &strip,
                    )
                });
            });
            return;
        }
        let primary = crate::ui::theme::highlight(theme);
        let dark = theme.palette().background.r < 0.5;
        let quad = |r: &mut Renderer,
                    bounds: Rectangle,
                    radius: f32,
                    color: Color,
                    shadow: iced::Shadow| {
            r.fill_quad(
                renderer::Quad {
                    bounds,
                    border: iced::border::rounded(radius),
                    shadow,
                    ..Default::default()
                },
                color,
            )
        };
        match self.effect {
            HomeValue {
                loading,
                order,
                wide,
            } => {
                if loading {
                    let wave = (s.phase * 4.5 - order as f32 * 0.4).cos();
                    let alpha = if self.reduce {
                        0.10
                    } else {
                        0.095 + 0.04 * wave
                    };
                    let color = theme.palette().text.scale_alpha(alpha);
                    let bar = |x, y, width, height| Rectangle {
                        x: b.x + x,
                        y: b.y + y,
                        width,
                        height,
                    };
                    if wide {
                        let gap = 12.;
                        let first = (b.width - gap) * 5. / 9.;
                        let small = ((b.width - first) * 0.5 - gap).max(0.);
                        for (x, w) in [
                            (0., first),
                            (first + gap, small),
                            (first + small + 2. * gap, small),
                        ] {
                            if w < 32. {
                                continue;
                            }
                            quad(
                                r,
                                bar(x, 0., w, b.height),
                                12.,
                                crate::ui::theme::surface(theme),
                                Default::default(),
                            );
                            quad(
                                r,
                                bar(x + 12., 12., w - 24., b.height * 0.60),
                                8.,
                                color,
                                Default::default(),
                            );
                            quad(
                                r,
                                bar(x + 12., b.height * 0.73, w * 0.59, 13.),
                                6.,
                                color,
                                Default::default(),
                            );
                            quad(
                                r,
                                bar(x + 12., b.height * 0.84, w * 0.37, 9.),
                                4.,
                                color,
                                Default::default(),
                            );
                        }
                    } else if order < 3 {
                        quad(
                            r,
                            bar(0., 6., b.width * 0.47, 21.),
                            7.,
                            color,
                            Default::default(),
                        );
                        quad(
                            r,
                            bar(0., b.height - 13., b.width * 0.72, 10.),
                            4.,
                            color,
                            Default::default(),
                        );
                    } else {
                        quad(
                            r,
                            bar(b.width * 0.16, (b.height - 14.) * 0.5, b.width * 0.68, 14.),
                            6.,
                            color,
                            Default::default(),
                        );
                    }
                } else if self.reduce || s.at.is_none() {
                    draw(r)
                } else if s.value > 0. {
                    let q = 1. - s.value;
                    let delta = Vector::new(0., 8. * q);
                    r.with_translation(delta, draw);
                    let surface = if wide {
                        theme.palette().background
                    } else {
                        crate::ui::theme::surface(theme)
                    };
                    fade(r, b + delta, 8., surface.scale_alpha(q));
                }
                return;
            }
            Rail(i) | RailVertical(i) => {
                if matches!(self.effect, RailVertical(_)) {
                    if let Some(tab) = l.children().nth(i) {
                        let mut rect = tab.bounds();
                        if !self.reduce && s.at.is_some() {
                            rect.y = b.y + s.value;
                        }
                        let (start, end) = if dark {
                            (primary.scale_alpha(0.18), primary.scale_alpha(0.04))
                        } else {
                            (
                                super::theme::selected_fill(theme, false, 0.18),
                                Color::from_rgb8(244, 251, 248),
                            )
                        };
                        r.fill_quad(
                            renderer::Quad {
                                bounds: rect,
                                border: iced::border::rounded(super::theme::FILTER_ITEM_RADIUS),
                                ..Default::default()
                            },
                            iced::gradient::Linear::new(std::f32::consts::FRAC_PI_2)
                                .add_stop(0., start)
                                .add_stop(1., end),
                        );
                        let height = (rect.height - 8.).max(0.);
                        quad(
                            r,
                            Rectangle {
                                x: b.x - super::theme::FILTER_PADDING,
                                y: rect.center_y() - height / 2.,
                                width: 3.,
                                height,
                            },
                            1.5,
                            primary,
                            Default::default(),
                        );
                    }
                    draw(r);
                    return;
                }
                if dark {
                    quad(
                        r,
                        b.expand(4.),
                        14.,
                        Color::BLACK.scale_alpha(0.32),
                        Default::default(),
                    );
                }
                if let Some(tab) = l.children().nth(i) {
                    let mut rect = tab.bounds();
                    if !self.reduce && s.at.is_some() {
                        rect.x = b.x + s.value;
                        rect.width = s.width + (s.initial_width - s.width) * s.phase;
                    }
                    let pill = if dark {
                        Color::from_rgb8(43, 44, 51)
                    } else {
                        super::theme::selected_fill(theme, false, 0.)
                    };
                    quad(
                        r,
                        rect,
                        11.,
                        pill,
                        iced::Shadow {
                            color: if dark {
                                Color::BLACK.scale_alpha(0.25)
                            } else {
                                Color::TRANSPARENT
                            },
                            offset: Vector::new(0., 2.),
                            blur_radius: 6.,
                        },
                    );
                    let indicator = Rectangle {
                        x: rect.center_x() - 14.,
                        y: rect.y + rect.height - 4.,
                        width: 28.,
                        height: 3.,
                    };
                    let offset = Vector::new(0., -2.);
                    quad(
                        r,
                        indicator,
                        1.5,
                        primary,
                        iced::Shadow {
                            color: primary.scale_alpha(0.50),
                            offset,
                            blur_radius: 9.,
                        },
                    );
                }
                draw(r);
                return;
            }
            Invalid(on) => {
                draw(r);
                let alpha = if s.at.is_none() {
                    if on { 1. } else { 0. }
                } else {
                    s.value
                };
                if alpha > 0. {
                    r.fill_quad(
                        renderer::Quad {
                            bounds: b,
                            border: iced::border::rounded(12)
                                .width(if input_focused(&t.children[0]) {
                                    2.
                                } else {
                                    1.
                                })
                                .color(theme.palette().danger.scale_alpha(alpha)),
                            ..Default::default()
                        },
                        Color::TRANSPARENT,
                    )
                }
                return;
            }
            Shade(_, _, _, opacity) => {
                let alpha = if s.index.is_none() || self.reduce {
                    1.
                } else {
                    s.value
                };
                quad(
                    r,
                    b,
                    0.,
                    if dark {
                        Color::BLACK
                    } else {
                        theme.palette().text.scale_alpha(0.42)
                    }
                    .scale_alpha(opacity * alpha),
                    Default::default(),
                );
                draw(r);
                return;
            }
            Depth(ref count, level, closing) => {
                let k = if s.index.is_none() || self.reduce {
                    1.
                } else {
                    s.value
                };
                if k <= 0.001 {
                    return;
                } else if k == 1. {
                    draw(r)
                } else if closing.is_none() {
                    // Keep glyphs and SVGs at their final raster size while entering.
                    r.with_translation(panel_offset(k), draw);
                } else {
                    // A close can interrupt the entrance before the panel settles.
                    // Start at the last painted offset and at full glyph size.
                    let k = (k / s.from.max(f32::EPSILON)).min(1.);
                    let dy = if count.get() > level + 1 {
                        0.
                    } else {
                        panel_offset(s.from).y * k + 100. * (1. - k).min(0.09)
                    };
                    // Soften fine detail as the panel recedes. Avoid rasterizing
                    // tiny glyphs and thumbnails during the last frames.
                    r.with_translation(Vector::new(0., dy), |r| {
                        zoom(r, b, k, |r| {
                            let veil = ((0.94 - k) / 0.64).clamp(0., 1.);
                            if veil < 1. {
                                draw(r);
                            }
                            if veil > 0. {
                                fade(
                                    r,
                                    b,
                                    crate::ui::theme::RADIUS,
                                    crate::ui::theme::surface(theme).scale_alpha(veil),
                                );
                            }
                        })
                    })
                }
                return;
            }
            Page(..) | Outgoing(..) | FilterPage(..) => {
                if let Some(frame) = grid {
                    if frame.clip.width > 0. && frame.clip.height > 0. {
                        if frame.veil < 1. {
                            r.with_layer(frame.clip, |r| r.with_translation(frame.offset, draw));
                        }
                        fade(
                            r,
                            frame.clip,
                            0.,
                            // Filters sit inside a panel, not on the page background.
                            if matches!(self.effect, FilterPage(..)) {
                                crate::ui::theme::surface(theme)
                            } else {
                                theme.palette().background
                            }
                            .scale_alpha(frame.veil),
                        );
                    }
                } else {
                    draw(r);
                }
                return;
            }
            StampExit(_) => {
                let t = if self.reduce { 0. } else { s.phase };
                let k = 1. - t * t * t;
                if k > 0.01 {
                    zoom(r, b, k, draw)
                }
                return;
            }
            Stamp(_, color) => {
                let t = if self.reduce { 1. } else { s.phase };
                draw_ring(r, b, color, 100);
                if t < 1. {
                    let d = b.width * 0.25 * t;
                    let halo = Rectangle {
                        x: b.x - d,
                        y: b.y - d,
                        width: b.width + d * 2.,
                        height: b.height + d * 2.,
                    };
                    r.fill_quad(
                        renderer::Quad {
                            bounds: halo,
                            border: iced::border::rounded(halo.width / 2.)
                                .width(2.)
                                .color(color.scale_alpha(0.68 * (1. - t))),
                            ..Default::default()
                        },
                        Color::TRANSPARENT,
                    );
                }
                let k = if t < 0.48 {
                    1.55 - 0.7 * (t / 0.48)
                } else {
                    0.85 + 0.15 * ((t - 0.48) / 0.28).min(1.)
                };
                zoom(r, b, k, draw);
                return;
            }
            BottomEdge(fraction, radius) => {
                draw(r);
                // Slice the card's rounded silhouette, keeping both lower corners intact.
                let edge = Rectangle {
                    y: b.y + b.height - 4.,
                    height: 4.,
                    ..b
                };
                let light = super::theme::light(theme);
                let track = super::theme::muted(light).scale_alpha(0.22);
                let paint = |r: &mut Renderer, width, color| {
                    if let Some(clip) = (Rectangle { width, ..edge }).intersection(v) {
                        r.with_layer(clip, |r| quad(r, b, radius, color, Default::default()));
                    }
                };
                if fraction < 1. {
                    paint(r, b.width, track);
                }
                if fraction > 0. {
                    let inset = radius * 0.5;
                    let width = if fraction >= 1. {
                        b.width
                    } else {
                        inset + (b.width - 2. * inset) * fraction
                    };
                    paint(r, width, primary);
                }
                return;
            }
            Fill(p, color) | Ring(p, color, _) | LiveRing(p, color, _) => {
                let f = if s.at.is_some() {
                    s.value
                } else {
                    p.clamp(0., 1.)
                };
                let brightness = if s.at.is_some() {
                    1. + 1.4 * s.phase.min(1. - s.phase)
                } else {
                    1.
                };
                let bright = Color::from_rgba(
                    (color.r * brightness).min(1.),
                    (color.g * brightness).min(1.),
                    (color.b * brightness).min(1.),
                    color.a,
                );
                if let Ring(_, _, track) | LiveRing(_, _, track) = self.effect {
                    draw_ring(r, b, track.scale_alpha(0.24), 100);
                    draw_ring(r, b, bright, (100. * f).round() as usize);
                    draw(r);
                } else {
                    quad(r, b, 2., color.scale_alpha(0.16), Default::default());
                    if f > 0. {
                        quad(
                            r,
                            Rectangle {
                                width: b.width * f,
                                ..b
                            },
                            2.,
                            bright,
                            Default::default(),
                        )
                    }
                }
                return;
            }
            Spinner => {
                use iced::advanced::svg::{Renderer as _, Svg};
                if let Some(clip) = b.intersection(v) {
                    let angle = if self.reduce {
                        0.
                    } else {
                        s.phase.fract() * std::f32::consts::TAU
                    };
                    r.draw_svg(
                        Svg::new(super::icons::Icon::Loader.handle())
                            .color(primary)
                            .rotation(angle),
                        b,
                        clip,
                    );
                }
                return;
            }
            Waiting(color) => {
                if !self.reduce && s.phase < 0. {
                    return;
                }
                for i in -1..=1 {
                    let t = if self.reduce {
                        0.
                    } else {
                        (s.phase - (i + 1) as f32 * 0.072).max(0.).rem_euclid(1.25) / 1.25
                    };
                    let rotation = t * t * (3. - 2. * t);
                    let k = (rotation * std::f32::consts::PI).cos().abs();
                    let width = 10. * k;
                    quad(
                        r,
                        Rectangle {
                            x: b.center_x() + 19. * i as f32 - width / 2.,
                            y: b.center_y() - 12.,
                            width,
                            height: 24.,
                        },
                        5.,
                        color.scale_alpha(1. - 1.3 * rotation.min(1. - rotation)),
                        Default::default(),
                    );
                }
                return;
            }
            _ => {}
        }
        if let WizardRow(start, row) = self.effect {
            let Some(start) = start.filter(|_| !self.reduce) else {
                draw(r);
                return;
            };
            let Some(clip) = b.intersection(v) else {
                return;
            };
            let progress = if s.at == Some(start) && s.index == row {
                s.value
            } else {
                wizard_progress(start.elapsed(), row.unwrap_or_default())
            };
            if progress >= 1. {
                draw(r);
                return;
            }
            if progress > 0. {
                let dx = row.map_or(0., |i| wizard_offset(i, progress));
                r.with_layer(clip, |r| r.with_translation(Vector::new(dx, 0.), draw));
                let surface = if theme.palette().background.r < 0.5 {
                    Color::from_rgb8(16, 16, 18)
                } else {
                    crate::ui::theme::surface(theme)
                };
                fade(r, clip, 0., surface.scale_alpha(1. - progress));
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
                    crate::ui::theme::highlight(theme),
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
        if let FilterRow(Some(_), _) = self.effect
            && s.at.is_some()
            && !self.reduce
            && s.value < 1.
        {
            if s.value > 0. {
                let q = 1. - s.value;
                let dx = q * 12.;
                // Reveal within the panel padding without clipping the moving corners.
                let delta = Vector::new(dx, 0.);
                r.with_translation(delta, draw);
                fade(
                    r,
                    b + delta,
                    0.,
                    crate::ui::theme::surface(theme).scale_alpha(q),
                );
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
            // Move the veil with the content. A layer clipped to the final
            // bounds would slice off the moving trailing corners.
            let delta = Vector::new(CASCADE_SHIFT * q, 0.);
            if (b + delta).intersects(v) {
                r.with_translation(delta, draw);
                fade(
                    r,
                    b + delta,
                    0.,
                    crate::ui::theme::surface(theme).scale_alpha(q),
                );
            }
            return;
        }
        if let Timeline { x, .. } = &self.effect {
            draw(r);
            let Some(color) = s.color else { return };
            let x = b.x + x;
            let y = b.y + s.value;
            if y < v.y || y > v.y + v.height {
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
            // On a reversal the previous destination may never have been reached.
            // Do not draw a line from that unvisited dot across other rows.
            if let Some(source) = s.source.filter(|_| s.at.is_some() && s.from == s.start) {
                let d = (s.to - s.start).abs().max(1.);
                let alpha = ((s.to - s.value).abs() / d).min(1.).sqrt();
                shape(
                    2.,
                    (s.start - s.value).abs(),
                    b.y + (s.start + s.value) / 2.,
                    source.scale_alpha(alpha),
                );
            }
            // Draw only the outline over the actual marker. Its center and
            // hover background stay visible, even when repeat colors alternate.
            shape(24., 24., y, color.scale_alpha(0.14));
            r.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: x - 8.,
                        y: y - 8.,
                        width: 16.,
                        height: 16.,
                    },
                    border: iced::border::rounded(8).width(2.).color(color),
                    ..Default::default()
                },
                Color::TRANSPARENT,
            );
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
            Photo(_) => {
                if let Some(clip) = b.intersection(v) {
                    r.with_layer(clip, |r| {
                        // Match the projected size of the reference's perspective(700px) translateZ(-65px).
                        zoom(r, b, 700. / (700. + 65. * q), |r| {
                            draw(r);
                            fade(r, b, 9., crate::ui::theme::surface(theme).scale_alpha(q));
                        })
                    })
                }
            }
            Panel => {
                r.with_translation(Vector::new(0., 9. * q), |r| zoom(r, b, 1. - 0.09 * q, draw))
            }
            Notice(..) if s.to == 0. => {
                let left = l.children().next().unwrap_or(l).bounds().x;
                r.with_translation(Vector::new((b.x + b.width - left + 2.) * q, 0.), draw)
            }
            Notice(..) | Toast(_) => r.with_translation(Vector::new(9. * q, 0.), draw),
            Warning => {
                if s.value > 0. {
                    r.with_layer(
                        Rectangle {
                            height: b.height * (0.2 + 0.8 * s.value),
                            ..b
                        },
                        |r| r.with_translation(Vector::new(0., -4. * (1. - s.value)), draw),
                    )
                }
            }
            Press(..) if s.failed => {
                r.with_translation(Vector::new(rejection_offset(s.phase), 0.), draw)
            }
            Press(..) => zoom(r, b, spring(s.phase), draw),
            Check(_) => zoom(r, b, check_scale(s.phase), draw),
            Item(_) | Switch(..) | PanelSwitch(..) => {
                let Some(frame) = grid else { return };
                if frame.clip.width <= 0. || frame.clip.height <= 0. {
                    return;
                }
                let item = matches!(self.effect, Item(_));
                if frame.veil >= 1. {
                    return;
                }
                let surface = if matches!(self.effect, PanelSwitch(..)) {
                    super::theme::surface(theme)
                } else {
                    theme.palette().background
                };
                let veil = surface.scale_alpha(frame.veil);
                r.with_layer(frame.clip, |r| r.with_translation(frame.offset, draw));
                if item {
                    fade(r, b + frame.offset, 9., veil);
                } else {
                    fade(r, frame.clip, 0., veil);
                }
            }
            Slide(_) => {
                if let Some(clip) = b.intersection(v) {
                    r.with_layer(clip, |r| r.with_translation(Vector::new(22. * q, 0.), draw));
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
                fade(
                    r,
                    clip,
                    0.,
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

// Invert x(t) for cubic-bezier(x1, y1, x2, 1) as used in the motion mockups.
fn ease_motion(x: f32, x1: f32, y1: f32, x2: f32) -> f32 {
    if x <= 0. || x >= 1. {
        return x.clamp(0., 1.);
    }
    let bezier = |t: f32, a: f32, b: f32| 3. * (1. - t) * t * ((1. - t) * a + t * b) + t * t * t;
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..14 {
        let t = (lo + hi) * 0.5;
        if bezier(t, x1, x2) < x {
            lo = t
        } else {
            hi = t
        }
    }
    bezier((lo + hi) * 0.5, y1, 1.)
}

// Five groups start 24 ms apart. Each moves for 304 ms (400 ms overall).
fn wizard_delay(row: usize) -> std::time::Duration {
    std::time::Duration::from_millis(24 * row as u64)
}

fn wizard_progress(elapsed: std::time::Duration, row: usize) -> f32 {
    let x = elapsed.saturating_sub(wizard_delay(row)).as_secs_f64() / 0.304;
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

fn panel_offset(value: f32) -> Vector {
    Vector::new(0., 140. * (1. - value))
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
fn menu_open(elapsed: f32) -> f32 {
    1. - (1. - elapsed / 0.205).max(0.).powi(3)
}
struct MenuClose {
    fraction: f32,
    at: Instant,
    event: Event,
    cursor: mouse::Cursor,
    origin: iced::Point,
    inside: bool,
}
impl MenuClose {
    fn ready(&self, event: &Event) -> bool {
        matches!(event,Event::Window(iced::window::Event::RedrawRequested(now)) if now.saturating_duration_since(self.at).as_millis()>=148)
            || matches!(event, Event::Window(iced::window::Event::Unfocused))
    }
}
fn menu_press(event: &Event) -> bool {
    matches!(
        event,
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(iced::touch::Event::FingerPressed { .. })
    )
}
struct Pop<'a, M> {
    icons: Option<&'a MenuIcons>,
    instant: bool,
    inline: bool,
    child: overlay::Element<'a, M, Theme, Renderer>,
    start: Instant,
    anchor: Option<f32>,
    closing: &'a mut Option<MenuClose>,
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
        let draw = |r: &mut Renderer| {
            self.child.as_overlay().draw(r, t, s, l, c);
            if let Some(icons) = self.icons {
                use iced::advanced::svg::{Renderer as _, Svg};
                // The pick list lays out one equal-height row per option.
                let stride = b.height / icons.items.len() as f32;
                for (i, icon) in icons.items.iter().enumerate() {
                    let bounds = Rectangle {
                        x: b.x + icons.inset,
                        y: b.y + (i as f32 + 0.5) * stride - icons.size / 2.,
                        width: icons.size,
                        height: icons.size,
                    };
                    r.draw_svg(
                        Svg::new(icon.handle()).color(t.palette().text),
                        bounds,
                        bounds,
                    );
                }
            }
        };
        if self.instant {
            return draw(r);
        }
        if let Some(anchor) = self.anchor {
            let fraction = if let Some(close) = self.closing.as_ref() {
                close.fraction * exit_visibility(close.at.elapsed().as_secs_f32() / 0.148)
            } else {
                menu_open(self.start.elapsed().as_secs_f32())
            };
            if fraction >= 1. {
                draw(r);
                return;
            }
            let height = b.height * fraction;
            if height > 0. {
                r.with_layer(
                    Rectangle {
                        height,
                        y: if b.center_y() < anchor {
                            b.y + b.height - height
                        } else {
                            b.y
                        },
                        ..b
                    },
                    draw,
                );
            }
            return;
        }
        let q = (1. - self.start.elapsed().as_secs_f32() / 0.19).max(0.);
        zoom(r, b, 1. - 0.06 * q.powi(3), draw)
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
        // iced pick_list selects its last hovered row on mouse press. A wheel
        // scroll or moving parent can change that row under a stationary mouse.
        // Resolve it once at press time, before freezing input for the exit.
        if self.anchor.is_some()
            && self.closing.is_none()
            && matches!(
                e,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            )
            && let Some(position) = c.position_over(l.bounds())
        {
            self.child.as_overlay_mut().update(
                &Event::Mouse(mouse::Event::CursorMoved { position }),
                l,
                c,
                r,
                cb,
                sh,
            );
        }
        if self.instant {
            return self.child.as_overlay_mut().update(e, l, c, r, cb, sh);
        }
        if self.anchor.is_some() {
            if let Some(close) = self.closing.as_ref() {
                if close.ready(e) {
                    if close.inside
                        && let Some(close) = self.closing.take()
                    {
                        // The window or tab can finish sliding during the menu's
                        // exit. Replay at the same point within the moved menu.
                        let travel = l.bounds().position() - close.origin;
                        self.child.as_overlay_mut().update(
                            &close.event,
                            l,
                            close.cursor + travel,
                            r,
                            cb,
                            sh,
                        );
                        sh.invalidate_layout();
                        sh.request_redraw();
                        pace(e, sh);
                    }
                } else {
                    sh.request_redraw();
                    pace(e, sh);
                    if (!self.inline || close.inside)
                        && matches!(e, Event::Mouse(_) | Event::Touch(_))
                    {
                        sh.capture_event()
                    }
                }
                return;
            }
            if menu_press(e) {
                let inside = c.is_over(l.bounds());
                // Give a scrollable menu's scrollbar its normal drag sequence.
                if inside
                    && c.position()
                        .is_some_and(|p| p.x >= l.bounds().x + l.bounds().width - 12.)
                {
                    self.child.as_overlay_mut().update(e, l, c, r, cb, sh);
                    return;
                }
                *self.closing = Some(MenuClose {
                    fraction: menu_open(self.start.elapsed().as_secs_f32()),
                    at: Instant::now(),
                    event: e.clone(),
                    cursor: c,
                    origin: l.bounds().position(),
                    inside,
                });
                sh.request_redraw();
                pace(e, sh);
                if inside || !self.inline {
                    sh.capture_event();
                }
                return;
            }
            if self.start.elapsed().as_millis() < 205 {
                sh.request_redraw();
                pace(e, sh);
            }
        }
        self.child.as_overlay_mut().update(e, l, c, r, cb, sh);
        if self.start.elapsed().as_millis() < 190 {
            sh.request_redraw();
            pace(e, sh);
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

pub(crate) const CASCADE_SHIFT: f32 = 12.;

fn exit_visibility(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    (1. - t).powi(2) * (1. + 2. * t)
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

fn spring(p: f32) -> f32 {
    let (start, end, a, b) = if p < 0.28 {
        (0., 0.28, 1., 0.92)
    } else if p < 0.72 {
        (0.28, 0.72, 0.92, 1.05)
    } else {
        (0.72, 1., 1.05, 1.)
    };
    let t = (p - start) / (end - start);
    a + (b - a) * t * t * (3. - 2. * t)
}

// A bounded set of reusable SVG arcs avoids parsing a fresh SVG on every frame.
pub(crate) fn draw_ring(r: &mut Renderer, b: Rectangle, color: Color, percent: usize) {
    use iced::advanced::svg::{Handle, Renderer as _, Svg};
    use std::sync::OnceLock;
    static ARCS: [OnceLock<Handle>; 101] = [const { OnceLock::new() }; 101];
    if percent == 0 {
        return;
    }
    let handle=ARCS[percent.min(100)].get_or_init(||{
        let length=std::f32::consts::TAU*22.5;
        let dash=length*percent as f32/100.;
        Handle::from_memory(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 49 49"><circle cx="24.5" cy="24.5" r="22.5" fill="none" stroke="white" stroke-width="4" stroke-dasharray="{dash} {length}" transform="rotate(-90 24.5 24.5)"/></svg>"#).into_bytes())
    });
    r.draw_svg(
        Svg::new(handle.clone())
            .color(Color { a: 1., ..color })
            .opacity(color.a),
        b,
        b,
    )
}

fn input_focused(child: &Tree) -> bool {
    type Input =
        iced::widget::text_input::State<<Renderer as iced::advanced::text::Renderer>::Paragraph>;
    child.tag == tree::Tag::of::<Input>() && child.state.downcast_ref::<Input>().is_focused()
}
fn rejection_offset(p: f32) -> f32 {
    let t = p.clamp(0., 1.) * 3.;
    if t < 1. {
        7. * t
    } else if t < 2. {
        7. - 10. * (t - 1.)
    } else {
        3. * (t - 3.)
    }
}

fn check_scale(t: f32) -> f32 {
    if t < 0.72 {
        0.9 + 0.126 * t / 0.72
    } else {
        1. + 0.026 * (1. - t) / 0.28
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tab_fade_covers_nested_layers() {
        use iced::widget::{Space, container};
        let size = Size::new(64., 32.);
        let bounds = Rectangle::with_size(size);
        for effect in [
            Page(0, None),
            FilterPage(0, None),
            PanelSwitch(0, "card".into()),
            Switch(0, "list".into()),
        ] {
            let mut renderer = Renderer::Secondary(iced_tiny_skia::Renderer::new(
                crate::ui::fonts::FAMILY,
                iced::Pixels(16.),
            ));
            let content = container(Space::new().width(64).height(32))
                .style(|_| container::Style::default().background(Color::BLACK));
            let mut panel: Element<'_, ()> = motion(effect, motion(ClipBounds(None), content));
            let mut tree = Tree::new(panel.as_widget());
            let node = panel.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, size),
            );
            let phase = tree.state.downcast_mut::<State>();
            phase.index = Some(0);
            phase.at = Some(Instant::now());
            phase.value = 0.5;
            panel.as_widget().draw(
                &tree,
                &mut renderer,
                &Theme::Light,
                &renderer::Style {
                    text_color: Color::BLACK,
                },
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &bounds,
            );
            let Renderer::Secondary(renderer) = &mut renderer else {
                unreachable!()
            };
            let mut pixels = tiny_skia::Pixmap::new(64, 32).unwrap();
            renderer.draw(
                &mut pixels.as_mut(),
                &mut tiny_skia::Mask::new(64, 32).unwrap(),
                &iced_tiny_skia::graphics::Viewport::with_physical_size(Size::new(64, 32), 1.),
                &[bounds],
                Color::WHITE,
            );
            let intensity = pixels.pixel(32, 16).unwrap().green();
            assert!(
                (120..=134).contains(&intensity),
                "halfway fade rendered {intensity}"
            );
        }
    }

    #[test]
    fn closing_panel_stops_forwarding_clicks_to_child_controls() {
        let renderer = Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let bounds = Rectangle::with_size(Size::new(64., 32.));
        for closing in [None, Some(Instant::now())] {
            let mut panel: Element<'_, ()> = scoped(false, || {
                motion(
                    depth(closing),
                    iced::widget::mouse_area(iced::widget::Space::new().width(64).height(32))
                        .on_press(()),
                )
            });
            let mut tree = Tree::new(panel.as_widget());
            let node = panel.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, bounds.size()),
            );
            let mut events = Vec::new();
            panel.as_widget_mut().update(
                &mut tree,
                &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                Layout::new(&node),
                mouse::Cursor::Available(bounds.center()),
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut Shell::new(&mut events),
                &bounds,
            );
            assert_eq!(events.len(), usize::from(closing.is_none()));
        }
    }

    #[test]
    fn cascade_hit_test_tracks_visible_row() {
        let start = Instant::now() - std::time::Duration::from_millis(120);
        let mut row: Motion<'_, ()> = Motion {
            effect: FilterRow(Some(start), 90),
            wheel_step: None,
            on_fit: None,
            content: iced::widget::Space::new().into(),
            reduce: false,
        };
        let cursor = mouse::Cursor::Available(iced::Point::new(18., 5.));
        let mut state = State {
            at: Some(start + std::time::Duration::from_millis(90)),
            ..State::default()
        };
        let bounds = Rectangle::with_size(Size::new(100., 20.));
        assert_eq!(row.row_cursor(&state, cursor, bounds).position(), None);
        state.value = 0.5;
        assert_eq!(
            row.row_cursor(&state, cursor, bounds).position(),
            Some(iced::Point::new(12., 5.))
        );
        row.effect = Cascade(22., 1);
        assert_eq!(row.row_cursor(&state, cursor, bounds).position(), None);
        row.effect = WizardRow(Some(start), Some(1));
        assert_eq!(row.row_cursor(&state, cursor, bounds).position(), None);
        state.at = Some(start);
        state.index = Some(1);
        assert_eq!(
            row.row_cursor(&state, cursor, bounds).position(),
            Some(iced::Point::new(45., 5.))
        );
        let outside = mouse::Cursor::Available(iced::Point::new(-5., 5.));
        assert_eq!(row.row_cursor(&state, outside, bounds).position(), None);
        row.reduce = true;
        assert_eq!(
            row.row_cursor(&state, cursor, bounds).position(),
            cursor.position()
        );
    }
    #[test]
    fn moving_grid_hit_test_respects_delay_viewport_and_switch_clip() {
        let mut row: Motion<'_, ()> = Motion {
            effect: Item(2),
            wheel_step: None,
            on_fit: None,
            content: iced::widget::Space::new().into(),
            reduce: false,
        };
        let bounds = Rectangle {
            x: 5.,
            y: 0.,
            width: 100.,
            height: 20.,
        };
        let viewport = Rectangle::with_size(Size::new(114., 20.));
        let cursor = |x| mouse::Cursor::Available(iced::Point::new(x, 5.));
        let hit = |row: &Motion<'_, ()>, state: &State, x| {
            row.cursor(state, cursor(x), bounds, &viewport)
                .position()
                .map(|p| p.x)
        };
        let mut state = State {
            at: Some(Instant::now()),
            ..State::default()
        };
        assert_eq!(hit(&row, &state, 50.), None);
        state.phase = 0.25;
        let veil = 1. - ease_motion(state.phase, 0.2, 0.72, 0.22);
        assert_eq!(hit(&row, &state, 50.), Some(50. - 9. * veil));
        assert_eq!(hit(&row, &state, 115.), None);
        row.effect = Item(1);
        assert_eq!(hit(&row, &state, 50.), Some(50. + 5. * veil));
        row.effect = Switch(1, "cover".into());
        state.origin = 1.;
        assert_eq!(hit(&row, &state, 50.), None);
        state.value = 0.5;
        assert_eq!(hit(&row, &state, 50.), Some(39.));
        assert_eq!(hit(&row, &state, 110.), None);
        state.origin = -1.;
        assert_eq!(hit(&row, &state, 50.), Some(61.));
        assert_eq!(hit(&row, &state, 3.), None);
        row.reduce = true;
        assert_eq!(hit(&row, &state, 50.), Some(50.));
        row.reduce = false;
        state.at = None;
        assert_eq!(hit(&row, &state, 50.), Some(50.));
        state.index = Some(0);
        state.phase = -8.;
        row.effect = Outgoing(0, Some((1, Instant::now())));
        assert_eq!(hit(&row, &state, 50.), Some(58.));
        state.value = 0.;
        assert_eq!(hit(&row, &state, 50.), None);
        row.effect = Page(1, None);
        state.at = Some(Instant::now());
        state.phase = 10.;
        state.value = 0.5;
        assert_eq!(hit(&row, &state, 50.), Some(40.));
    }

    #[test]
    fn closing_panel_finishes_before_removal_and_stops_requesting_frames() {
        use iced::window::RedrawRequest::{NextFrame, Wait};
        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let bounds = Rectangle::with_size(Size::new(300., 200.));
        let start = Instant::now();
        for nested in [false, true] {
            let mut tree = Tree::empty();
            let mut frame = |ms, closing| {
                let mut panel: Element<'_, ()> = scoped(false, || {
                    if nested {
                        let _ = depth(None);
                    }
                    motion(
                        depth(closing),
                        iced::widget::Space::new().width(300).height(200),
                    )
                });
                tree.diff(panel.as_widget());
                let node = panel.as_widget_mut().layout(
                    &mut tree,
                    &renderer,
                    &layout::Limits::new(Size::ZERO, bounds.size()),
                );
                let mut messages = Vec::new();
                let mut shell = Shell::new(&mut messages);
                panel.as_widget_mut().update(
                    &mut tree,
                    &Event::Window(iced::window::Event::RedrawRequested(
                        start + std::time::Duration::from_millis(ms),
                    )),
                    Layout::new(&node),
                    mouse::Cursor::Unavailable,
                    &renderer,
                    &mut iced::advanced::clipboard::Null,
                    &mut shell,
                    &bounds,
                );
                (
                    tree.state.downcast_ref::<State>().value,
                    shell.redraw_request(),
                )
            };
            let mut previous = panel_offset(frame(0, None).0).y;
            for ms in (16..=320).step_by(16) {
                let y = panel_offset(frame(ms, None).0).y;
                assert!((0.0..1.2).contains(&(previous - y)));
                previous = y;
            }
            assert_eq!(frame(400, None), (1., Wait));
            let close = Some(start + std::time::Duration::from_millis(400));
            let end = if nested { 594 } else { 623 };
            assert_eq!(frame(400, close), (1., NextFrame));
            let middle = frame((400 + end) / 2, close).0;
            assert!((0.5..0.9).contains(&middle));
            assert!(frame(end - 16, close).0 < 0.05);
            assert_eq!(frame(end, close), (0., Wait));
        }
    }

    #[test]
    fn exits_reach_zero_and_interrupted_menus_never_expand() {
        let partial = menu_open(0.045);
        assert!(partial > 0. && partial < 1.);
        assert_eq!(exit_visibility(0.), 1.);
        let mut previous = partial;
        for frame in 0..=120 {
            let visible = partial * exit_visibility(frame as f32 / 120.);
            assert!(visible <= previous && visible >= 0.);
            previous = visible;
        }
        assert_eq!(previous, 0.);
        assert_eq!(exit_visibility(1.1), 0.);
    }

    #[test]
    fn page_is_invisible_when_navigation_replaces_it() {
        let mut state = State::default();
        let now = Instant::now();
        let end = now + std::time::Duration::from_millis(PAGE_EXIT_MS);
        state.page_frame(1, None, now, false, false);
        state.page_frame(1, Some((2, now)), end, false, false);
        assert_eq!((state.value, state.at), (0., None));
        state.page_frame(2, None, end, false, false);
        assert_eq!(state.value, 0.);
    }

    #[test]
    fn page_reversal_preserves_offset_and_alpha() {
        let mut s = State::default();
        let start = Instant::now();
        let turn = start + std::time::Duration::from_millis(41);
        s.page_frame(1, None, start, false, false);
        s.page_frame(1, Some((2, start)), turn, false, false);
        let visible = (s.phase, s.value);
        assert!(visible.0 < 0. && visible.1 > 0.);
        s.page_frame(1, None, turn, false, false);
        assert_eq!(visible, (s.phase, s.value));
        s.page_frame(
            1,
            None,
            turn + std::time::Duration::from_millis(193),
            false,
            false,
        );
        assert_eq!((s.phase, s.value, s.at), (0., 1., None));
    }
    #[test]
    fn menu_follows_moving_panel_and_tab_until_close() {
        let renderer = Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let bounds = Rectangle::with_size(Size::new(300., 320.));
        let start = Instant::now();
        let make = |closing| -> Element<'static, u8> {
            scoped(false, || {
                motion(
                    depth(closing),
                    motion(
                        PanelSwitch(1, "details".into()),
                        motion(
                            Menu,
                            iced::widget::pick_list([1u8, 2], Some(1), |n| n).width(120),
                        ),
                    ),
                )
            })
        };
        let mut panel = make(None);
        let mut tree = Tree::new(&panel);
        let widget = panel.as_widget_mut();
        let node = widget.layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, bounds.size()),
        );
        let field = Layout::new(&node);
        let depth = tree.state.downcast_mut::<State>();
        depth.index = Some(0);
        depth.at = Some(start);
        depth.value = 0.93;
        let tab = tree.children[0].state.downcast_mut::<State>();
        tab.at = Some(start);
        tab.origin = 1.;
        tab.value = 0.5;
        let displacement = panel_offset(0.93) + Vector::new(11., 0.);
        widget.update(
            &mut tree,
            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            field,
            mouse::Cursor::Available(field.bounds().center() + displacement),
            &renderer,
            &mut iced::advanced::clipboard::Null,
            &mut Shell::new(&mut Vec::new()),
            &bounds,
        );
        let parent = Vector::new(4., 8.);
        let menu = widget
            .overlay(&mut tree, field, &renderer, &bounds, parent)
            .unwrap()
            .as_overlay_mut()
            .layout(&renderer, bounds.size());
        let expected = parent + displacement;
        assert!((menu.bounds().x - expected.x).abs() < 0.001);
        assert!((menu.bounds().y - field.bounds().height - expected.y).abs() < 0.001);
        tree.children[0].state.downcast_mut::<State>().value = 0.;
        assert!(
            widget
                .overlay(&mut tree, field, &renderer, &bounds, parent)
                .is_none()
        );
        tree.children[0].state.downcast_mut::<State>().value = 1.;
        let mut closing = make(Some(start));
        tree.diff(closing.as_widget());
        assert!(
            closing
                .as_widget_mut()
                .overlay(&mut tree, field, &renderer, &bounds, parent)
                .is_none()
        );
    }

    #[test]
    fn menu_selection_replays_once_after_collapse() {
        check_menu_replay(Vector::ZERO, false);
        check_menu_replay(Vector::new(11., 10.), false);
        check_menu_replay(Vector::ZERO, true);
    }

    fn check_menu_replay(initial_offset: Vector, reduce: bool) {
        use iced::advanced::clipboard::Null;
        let renderer = Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let bounds = Rectangle::with_size(Size::new(240., 180.));
        let mut element: Element<'_, u8> = scoped(reduce, || {
            motion(
                Menu,
                iced::widget::pick_list([1u8, 2], Some(1), |n| n).width(120),
            )
        });
        let mut tree = Tree::new(&element);
        let widget = element.as_widget_mut();
        let node = widget.layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, bounds.size()),
        );
        let field = Layout::new(&node);
        let mut messages = vec![];
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        widget.update(
            &mut tree,
            &press,
            field,
            mouse::Cursor::Available(field.bounds().center()),
            &renderer,
            &mut Null,
            &mut Shell::new(&mut messages),
            &bounds,
        );
        let overlay_event = |tree: &mut Tree,
                             widget: &mut dyn Widget<u8, Theme, Renderer>,
                             e: &Event,
                             messages: &mut Vec<u8>| {
            let offset = if matches!(e, Event::Window(_)) {
                Vector::ZERO
            } else {
                initial_offset
            };
            let mut overlay = widget
                .overlay(tree, field, &renderer, &bounds, offset)
                .unwrap();
            let layer = overlay.as_overlay_mut();
            let menu = layer.layout(&renderer, bounds.size());
            let layout = Layout::new(&menu);
            // A press by the bottom edge would miss after a 10px upward slide.
            // Start with a stale first-row hover as after a wheel scroll.
            let side = if matches!(e, Event::Mouse(mouse::Event::CursorMoved { .. })) {
                -1.
            } else {
                1.
            };
            let point = layout.bounds().center()
                + Vector::new(0., side * (layout.bounds().height * 0.5 - 4.));
            layer.update(
                e,
                layout,
                mouse::Cursor::Available(point),
                &renderer,
                &mut Null,
                &mut Shell::new(messages),
            );
        };
        overlay_event(
            &mut tree,
            widget,
            &Event::Mouse(mouse::Event::CursorMoved {
                position: iced::Point::ORIGIN,
            }),
            &mut messages,
        );
        overlay_event(&mut tree, widget, &press, &mut messages);
        if reduce {
            assert_eq!(messages, [2]);
            return;
        }
        assert!(messages.is_empty());
        tree.state
            .downcast_mut::<State>()
            .closing
            .as_mut()
            .unwrap()
            .at -= std::time::Duration::from_millis(150);
        overlay_event(
            &mut tree,
            widget,
            &Event::Window(iced::window::Event::RedrawRequested(Instant::now())),
            &mut messages,
        );
        assert_eq!(messages, [2]);
        assert!(
            widget
                .overlay(&mut tree, field, &renderer, &bounds, Vector::ZERO)
                .is_none()
        );
    }
    #[test]
    fn response_keyframes_settle_at_rest() {
        for (t, k) in [(0., 1.), (0.28, 0.92), (0.72, 1.05), (1., 1.)] {
            assert!((spring(t) - k).abs() < 1e-5)
        }
        for (t, k) in [(0., 0.9), (0.72, 1.026), (1., 1.)] {
            assert!((check_scale(t) - k).abs() < 1e-5)
        }
        for (t, x) in [(0., 0.), (1. / 3., 7.), (2. / 3., -3.), (1., 0.)] {
            assert!((rejection_offset(t) - x).abs() < 1e-5)
        }
    }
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
        assert_eq!(s.start, 90.);
        assert!(s.from > 30. && s.from < 90.);
        s.tick(now + std::time::Duration::from_millis(350), 340.);
        assert_eq!(s.value, 30.);
        assert!(s.at.is_none());
        s.select(1, 90., purple, now, true);
        assert!(s.at.is_none());
        assert_eq!(s.value, 90.);
    }

    #[test]
    fn timeline_follows_first_row_and_retargets_before_the_next_frame() {
        let colors = vec![
            Color::from_rgb8(188, 125, 240),
            Color::from_rgb8(25, 200, 120),
        ];
        let effect = Timeline {
            base: 0,
            skip: 0,
            x: 14.,
            colors: colors.clone(),
        };
        let node = layout::Node::with_children(
            Size::new(100., 160.),
            vec![
                layout::Node::new(Size::new(100., 100.)),
                layout::Node::new(Size::new(100., 60.)).move_to(iced::Point::new(0., 100.)),
            ],
        );
        let view = Rectangle::with_size(node.size());
        let now = Instant::now();
        let mut s = State::default();
        for (ms, y, index) in [(0, 97., 0), (16, 105., 1), (32, 98., 0)] {
            let time = now + std::time::Duration::from_millis(ms);
            s.advance_ring(time);
            let picked = effect.closest(
                Layout::new(&node),
                &view,
                mouse::Cursor::Available(iced::Point::new(25., y)),
                &s,
            );
            s.track_row(picked, 0., 160., time, false);
            assert_eq!(s.index, Some(index));
            assert_eq!(s.color, Some(colors[index]));
        }
        assert!(s.value > 50. && s.value < 130.);
        assert_eq!(s.start, 130.);
        let previous = s.value;
        s.advance_ring(now + std::time::Duration::from_millis(40));
        assert!(s.value < previous);
        s.advance_ring(now + std::time::Duration::from_millis(106));
        assert_eq!(s.value, 50.);
        assert!(s.at.is_none());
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
