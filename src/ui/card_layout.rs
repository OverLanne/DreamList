//! Responsive card proportions in logical pixels (independent of Retina scale).
pub const COMPACT_BELOW_WIDTH: f32 = 1100.;
pub const COMPACT_BELOW_HEIGHT: f32 = 760.;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    Full,
    Compact,
}
impl Density {
    pub fn for_window(width: f32, height: f32) -> Self {
        if width < COMPACT_BELOW_WIDTH || height < COMPACT_BELOW_HEIGHT {
            Self::Compact
        } else {
            Self::Full
        }
    }
    pub fn card_height(self, width: f32) -> f32 {
        width
            * match self {
                Self::Full => 2.5,
                Self::Compact => 1.6,
            }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_width_or_height_selects_compact_without_changing_full_size() {
        assert_eq!(Density::for_window(1280., 850.).card_height(200.), 500.);
        assert_eq!(Density::for_window(1000., 850.).card_height(200.), 320.);
        assert_eq!(Density::for_window(1280., 640.).card_height(200.), 320.);
        assert_eq!(Density::for_window(900., 640.), Density::Compact);
    }
    #[test]
    fn boundaries_and_resize_back_are_deterministic() {
        assert_eq!(Density::for_window(1100., 760.), Density::Full);
        assert_eq!(Density::for_window(1099., 760.), Density::Compact);
        assert_eq!(Density::for_window(1100., 759.), Density::Compact);
        assert_eq!(Density::for_window(1512., 858.), Density::Full);
    }
}
