//! Fixed-size row virtualization. Spacer geometry preserves scroll height and equal grid gaps.
#[derive(Debug, PartialEq)]
pub struct Rows {
    pub start: usize,
    pub end: usize,
    pub before: f32,
    pub after: f32,
}
pub fn visible(count: usize, top: f32, scroll: f32, viewport: f32, stride: f32) -> Rows {
    let stride = stride.max(1.);
    let first = ((scroll - top).max(0.) / stride).floor() as usize;
    // Apply overscan before clamping. Otherwise every group below the
    // viewport builds its first row, however far away it is.
    let last = ((scroll + viewport.max(0.) - top) / stride).ceil();
    let start = first.saturating_sub(1).min(count);
    let end = ((last + 1.) as usize).min(count).max(start);
    Rows {
        start,
        end,
        before: start as f32 * stride,
        after: (count - end) as f32 * stride,
    }
}
impl Rows {
    /// Keep spacers out of the child list so each child is exactly one row.
    pub fn column<'a, M: 'a>(
        &self,
        rows: iced::widget::Column<'a, M>,
        trailing_gap: f32,
    ) -> iced::Element<'a, M> {
        super::effects::motion(
            super::effects::Effect::VirtualRows(self.start, self.end),
            rows.padding(iced::Padding {
                top: self.before,
                bottom: (self.after - trailing_gap).max(0.),
                ..Default::default()
            }),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ten_thousand_rows_mount_only_viewport_and_preserve_total_extent() {
        for scroll in [0., 300., 500_000., 5_499_999.] {
            let rows = visible(10_000, 300., scroll, 850., 550.);
            assert!(rows.end - rows.start <= 5);
            assert_eq!(
                rows.before + (rows.end - rows.start) as f32 * 550. + rows.after,
                5_500_000.
            );
        }
        let rows = visible(10_000, 1000., 0., 640., 352.);
        assert_eq!(rows.start, 0);
        assert_eq!(rows.end, 0);
        assert_eq!(rows.after, 3_520_000.);
        assert_eq!(visible(10_000, 1000., 9., 640., 352.).end, 1);
        assert_eq!(
            visible(0, 0., 0., 850., 550.),
            Rows {
                start: 0,
                end: 0,
                before: 0.,
                after: 0.
            }
        );
    }
}
