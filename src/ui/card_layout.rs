//! Responsive card proportions in logical pixels (independent of Retina scale).
pub const COMPACT_BELOW_WIDTH: f32 = 1100.;
pub const COMPACT_BELOW_HEIGHT: f32 = 760.;
pub const CARD_WIDTH: f32 = 220.;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    Cards,
    Compact,
    List,
}
impl ViewMode {
    pub const ALL: [Self; 3] = [Self::Cards, Self::Compact, Self::List];
    pub fn grid(self, available: f32, minimum_gap: f32) -> (usize, f32) {
        match self {
            Self::Cards => grid(available, minimum_gap),
            // Three 340 px blocks plus two 14 px gaps at a 1120 px window.
            Self::Compact => (if available >= 1048. { 3 } else { 2 }, 14.),
            Self::List => (1, 0.),
        }
    }
}

#[test]
fn display_modes_respect_available_width() {
    assert_eq!(ViewMode::Compact.grid(1047., 16.), (2, 14.));
    assert_eq!(ViewMode::Compact.grid(1048., 16.), (3, 14.));
    assert_eq!(ViewMode::List.grid(1800., 16.), (1, 0.));
    assert_eq!(ViewMode::default().grid(900., 16.), grid(900., 16.));
}

/// All rows share column positions, including a partially filled last row.
pub fn grid(available: f32, minimum_gap: f32) -> (usize, f32) {
    let columns = ((available + minimum_gap) / (CARD_WIDTH + minimum_gap))
        .floor()
        .max(1.) as usize;
    let gap = if columns > 1 {
        (available - columns as f32 * CARD_WIDTH) / (columns - 1) as f32
    } else {
        minimum_gap
    };
    (columns, gap)
}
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
    fn resize_changes_gaps_without_changing_card_width_or_column_alignment() {
        for available in [868., 1000., 1232., 1400.] {
            let (columns, gap) = grid(available, 16.);
            assert!(gap >= 16.);
            assert!(
                (columns as f32 * CARD_WIDTH + (columns - 1) as f32 * gap - available).abs()
                    < 0.001
            );
        }
        assert_eq!(grid(455., 16.).0, 1);
        assert_eq!(grid(456., 16.), (2, 16.));
        assert_eq!(grid(1232., 16.).0, 5);
        assert_eq!(grid(1280., 16.).0, 5);
        assert!(grid(1280., 16.).1 > grid(1232., 16.).1);
    }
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
