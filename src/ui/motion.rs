//! Interruptible transitions with Lunaris ease-out timing.
#[derive(Debug, Clone, Copy, Default)]
pub struct Transition {
    from: f32,
    to: f32,
    elapsed: f32,
    duration: f32,
    symmetric: bool,
}
impl Transition {
    pub fn value(&self) -> f32 {
        let progress = if self.duration <= 0. {
            1.
        } else {
            (self.elapsed / self.duration).clamp(0., 1.)
        };
        let weight = if self.symmetric {
            progress * progress * (3. - 2. * progress)
        } else {
            ease(progress)
        };
        self.from + (self.to - self.from) * weight
    }
    pub fn target(&mut self, to: f32, duration: f32, reduce: bool) {
        if self.to == to && !reduce {
            return;
        }
        self.from = self.value();
        self.symmetric = false;
        self.to = to;
        self.elapsed = 0.;
        self.duration = if reduce || self.from == to {
            0.
        } else {
            duration
        };
    }
    // Equal fade-out and fade-in time for alternating captions.
    pub fn target_symmetric(&mut self, to: f32, duration: f32, reduce: bool) {
        self.target(to, duration, reduce);
        self.symmetric = true;
    }
    pub fn tick(&mut self, seconds: f32) {
        self.elapsed = (self.elapsed + seconds.max(0.)).min(self.duration);
    }
    pub fn active(&self) -> bool {
        self.elapsed < self.duration
    }
}
fn ease(x: f32) -> f32 {
    if x <= 0. {
        return 0.;
    }
    if x >= 1. {
        return 1.;
    }
    // Solve x(t) for cubic-bezier(0,0,.2,1), then return y(t).
    let mut lo = 0.;
    let mut hi = 1.;
    for _ in 0..18 {
        let t = (lo + hi) * 0.5;
        let v = 3. * (1. - t) * t * t * 0.2 + t * t * t;
        if v < x { lo = t } else { hi = t }
    }
    let t = (lo + hi) * 0.5;
    3. * (1. - t) * t * t + t * t * t
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn symmetric_fade_has_equal_halves_and_respects_reduced_motion() {
        let mut t = Transition::default();
        t.target_symmetric(1., 0.48, false);
        t.tick(0.24);
        assert_eq!(t.value(), 0.5);
        t.target_symmetric(0., 0.14, true);
        assert_eq!(t.value(), 0.);
        assert!(!t.active());
    }
    #[test]
    fn reversal_starts_at_visible_value_and_finishes_on_time() {
        let mut t = Transition::default();
        t.target(1., 0.3, false);
        t.tick(0.15);
        assert!((t.value() - 0.8392).abs() < 0.001);
        let before = t.value();
        t.target(0., 0.3, false);
        assert!((before - t.value()).abs() < 0.001);
        t.tick(0.3);
        assert!(t.value() < 0.001);
        assert!(!t.active());
    }
    #[test]
    fn card_height_resize_reverses_without_jump() {
        let mut height = Transition::default();
        height.target(500., 0., true);
        height.target(320., 0.3, false);
        height.tick(0.1);
        let visible = height.value();
        assert!(visible > 320. && visible < 500.);
        height.target(500., 0.3, false);
        assert_eq!(height.value(), visible);
        height.tick(0.3);
        assert_eq!(height.value(), 500.);
        assert!(!height.active());
    }
    #[test]
    fn reduced_motion_snaps() {
        let mut t = Transition::default();
        t.target(1., 0.5, true);
        assert!(t.value() > 0.999);
        assert!(!t.active());
    }
}
