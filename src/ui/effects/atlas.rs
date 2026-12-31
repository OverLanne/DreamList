//! Timelines shared by the layers of a cinema mode change.
use super::Instant;
use std::time::Duration;

pub(crate) const SLIDE: Duration = Duration::from_millis(460);
pub(crate) const EXPAND: Duration = Duration::from_millis(460);

#[derive(Clone, Copy, Debug)]
pub struct Slide {
    pub start: Instant,
    pub to_atlas: bool,
    from: f32,
}
impl Slide {
    pub(crate) fn new(previous: Option<Self>, to_atlas: bool, start: Instant) -> Self {
        let from = previous.map_or(if to_atlas { 0. } else { 1. }, |s| s.position(start));
        Self {
            start,
            to_atlas,
            from,
        }
    }
    pub(crate) fn position(self, now: Instant) -> f32 {
        let x =
            (now.saturating_duration_since(self.start).as_secs_f32() / SLIDE.as_secs_f32()).min(1.);
        let to = if self.to_atlas { 1. } else { 0. };
        to + (self.from - to) * (1. - x).powi(3)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Plane {
    Sky,
    Catalog,
    Atlas,
}

impl Plane {
    pub(super) fn outgoing(self, slide: Option<Slide>) -> bool {
        slide.is_some_and(|s| {
            matches!(
                (self, s.to_atlas),
                (Self::Catalog, true) | (Self::Atlas, false)
            )
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub start: Instant,
    pub offset: iced::Vector,
    pub scale: f32,
}
impl Flight {
    pub fn fraction(self, now: Instant) -> f32 {
        (now.saturating_duration_since(self.start).as_secs_f32() / EXPAND.as_secs_f32()).min(1.)
    }
    pub fn frame(self, t: f32) -> (iced::Vector, f32) {
        let remaining = 1. - smooth(t / 0.88);
        (self.offset * remaining, 1. + (self.scale - 1.) * remaining)
    }
}
pub fn smooth(t: f32) -> f32 {
    let k = t.clamp(0., 1.);
    k * k * (3. - 2. * k)
}
#[derive(Clone, Copy)]
pub enum Part {
    Sphere,
    Depart,
    Moon(iced::Vector),
    Retract(iced::Vector, f32),
    Controls(f32),
    Label,
}
impl Part {
    pub fn frame(self, flight: Flight, t: f32) -> (iced::Vector, f32) {
        let (shift, scale) = flight.frame(t);
        match self {
            Part::Sphere => (shift, scale),
            Part::Depart => (iced::Vector::ZERO, 1. - smooth(t / 0.54)),
            Part::Moon(delta) => {
                let k = smooth((t - 0.18) / 0.82);
                (shift + delta * ((1. - k) * 0.65), smooth(k * 1.4))
            }
            Part::Retract(delta, phase) => {
                let k = (1. - smooth(t / 0.66)) * phase;
                (
                    shift - flight.offset + delta * ((1. - k) * 0.65),
                    smooth(k * 1.4),
                )
            }
            Part::Controls(y) => (iced::Vector::new(0., y * (1. - smooth(t / 0.88))), 1.),
            Part::Label => (shift, smooth((t - 0.43) / 0.57)),
        }
    }
}
pub(super) fn plaque(
    bounds: iced::Rectangle,
    delta: iced::Vector,
    fraction: f32,
) -> (iced::Vector, iced::Rectangle) {
    let shift = delta - iced::Vector::new(0., 6. * (1. - fraction));
    let reveal = iced::Rectangle {
        height: bounds.height * fraction,
        ..bounds + shift
    };
    (shift, reveal)
}

// A poster clips against the viewport before drawing. Undo the flight
// transform for child culling while keeping the real screen clip outside.
pub(super) fn local_viewport(
    view: iced::Rectangle,
    center: iced::Point,
    shift: iced::Vector,
    scale: f32,
) -> iced::Rectangle {
    let origin = center + (view.position() - center - shift) * (1. / scale);
    iced::Rectangle::new(
        origin,
        iced::Size::new(view.width / scale, view.height / scale),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn poster_moving_past_left_edge_remains_visible_until_it_leaves() {
        let view = iced::Rectangle::with_size(iced::Size::new(600., 300.));
        let center = iced::Point::new(-45., 100.);
        for scale in [0.25, 1., 1.7] {
            assert!(
                local_viewport(view, center, iced::Vector::new(190., 10.), scale).contains(center)
            );
            assert!(!local_viewport(view, center, iced::Vector::ZERO, scale).contains(center));
        }
    }

    #[test]
    fn modes_reverse_without_jumping_and_settle_at_the_deadline() {
        let start = Instant::now();
        let slide = Slide::new(None, true, start);
        let now = start + SLIDE / 4;
        let back = Slide::new(Some(slide), false, now);
        assert_eq!(slide.position(start), 0.);
        assert_eq!(slide.position(start + SLIDE), 1.);
        assert_eq!(slide.position(now), back.position(now));
        assert_eq!(back.position(now + SLIDE), 0.);
        assert!(Plane::Atlas.outgoing(Some(back)));
        assert!(!Plane::Sky.outgoing(Some(back)));
    }

    #[test]
    fn collapse_tracks_the_moving_center_and_retires_season_controls() {
        let start = Instant::now();
        let flight = Flight {
            start,
            offset: iced::Vector::new(235., -120.),
            scale: 2.,
        };
        let moon = Part::Retract(iced::Vector::new(55., 78.), 1.);
        assert_eq!(moon.frame(flight, 0.), (iced::Vector::ZERO, 1.));
        let mut prev = 2.;
        for step in 0..=100 {
            let t = flight.fraction(start + EXPAND * step / 100);
            let (shift, size) = flight.frame(t);
            assert!(size <= prev && size >= 1.);
            assert!(shift.x >= 0. && shift.x <= 235.);
            prev = size;
        }
        assert_eq!(moon.frame(flight, 1.).1, 0.);
        assert_eq!(flight.frame(1.), (iced::Vector::ZERO, 1.));
        assert_eq!(
            Part::Controls(-106.).frame(flight, 1.).0,
            iced::Vector::ZERO
        );
    }

    #[test]
    fn sphere_grows_from_click_and_moons_settle_once() {
        let start = Instant::now();
        let flight = Flight {
            start,
            offset: iced::Vector::new(38., -29.),
            scale: 0.5,
        };
        assert_eq!(flight.frame(0.), (flight.offset, 0.5));
        let moon = Part::Moon(iced::Vector::new(-88., 35.));
        assert_eq!(moon.frame(flight, 0.1).1, 0.);
        let mut previous = 0.;
        for step in 0..=100 {
            let t = flight.fraction(start + EXPAND * step / 100);
            let (_, size) = flight.frame(t);
            assert!(size >= previous && size <= 1.);
            previous = size;
        }
        for part in [moon, Part::Label, Part::Sphere] {
            assert_eq!(part.frame(flight, 1.), (iced::Vector::ZERO, 1.));
        }
    }
}
