use super::*;
use iced::widget::{Space, column, pin};

const GRIP_WIDTH: f32 = 68.;
const GRIP_HEIGHT: f32 = 18.;
const HEADING_HEIGHT: f32 = 40. + tokens::SECTION_GAP;

#[derive(Default)]
pub(super) struct CatalogHeader {
    pub(super) viewport: Option<f32>,
    grip: Transition,
    collapse: Transition,
    pub(super) hovered: bool,
}

impl CatalogHeader {
    pub(super) fn active(&self) -> bool {
        self.grip.active() || self.collapse.active()
    }

    pub(super) fn tick(&mut self, dt: f32) {
        self.grip.tick(dt);
        self.collapse.tick(dt);
    }

    fn target(&mut self, down: bool, keyboard: bool, reduce: bool) {
        if !down {
            self.hovered = false;
        }
        self.grip.target(if down { 1. } else { 0. }, 0.34, reduce);
        let hide = down && !self.hovered && !keyboard;
        self.collapse
            .target(if hide { 1. } else { 0. }, 0.23, reduce);
    }
}

impl Shell {
    pub(super) fn sync_catalog_header(&mut self, page_changed: bool) {
        let down = match self.nav.page {
            Page::Home => false,
            Page::List => self.nav.list.scroll_y > 0.,
            Page::Cinema => self.cinema_scrolled(),
        };
        if page_changed
            || !self.window_focused
            || self.nav.overlay.is_some()
            || self.nav.dialog.is_some()
        {
            self.catalog_header.hovered = false;
        }
        let keyboard =
            self.keyboard_focus && matches!(self.focus, Some(Focus::Tab(_) | Focus::New));
        let idle = !self.animating();
        self.catalog_header
            .target(down, keyboard, page_changed || !self.motion_enabled());
        if idle && self.catalog_header.active() {
            self.last = None;
        }
    }

    pub(super) fn catalog_search<'a>(
        &self,
        search: Element<'a, Message>,
        filters: Element<'a, Message>,
        expanded: bool,
    ) -> Element<'a, Message> {
        let limit = (self.size.height - tokens::HEADER_HEIGHT - 24. - HEADING_HEIGHT - 82. - 110.)
            .max(100.);
        let options = expanded
            .then(|| container(scrollable(filters).height(iced::Length::Shrink)).max_height(limit));
        search_filter_panel(column![search, options].spacing(10))
    }

    pub(super) fn join_grip<'a>(&self, header: Element<'a, Message>) -> Element<'a, Message> {
        // Bridge the header's 1px bottom border without moving its controls.
        let join =
            (self.catalog_header.grip.value() > 0. && self.nav.page != Page::Home).then(|| {
                container(
                    container(Space::new())
                        .width(GRIP_WIDTH - 2.)
                        .height(1.)
                        .style(|theme| container::background(tokens::surface(theme))),
                )
                .center_x(Fill)
                .align_bottom(tokens::HEADER_HEIGHT)
            });
        stack![header, join].into()
    }

    fn header_gap(&self, pad: f32) -> f32 {
        pad + (24. - pad) * self.catalog_header.grip.value()
    }

    pub(super) fn catalog_padding(&self, pad: f32) -> iced::Padding {
        // Keep the scroll range stable while the header retracts, even if
        // the last row only just overflows the expanded viewport.
        let reclaimed = HEADING_HEIGHT * self.catalog_header.collapse.value();
        iced::Padding::from([tokens::SECTION_GAP, pad])
            .bottom((2. * pad + reclaimed - self.header_gap(pad)).max(0.))
    }

    pub(super) fn pinned_catalog<'a>(
        &self,
        pad: f32,
        heading: Element<'a, Message>,
        search: Element<'a, Message>,
        results: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let grip = self.catalog_header.grip.value();
        let visible = HEADING_HEIGHT * (1. - self.catalog_header.collapse.value());
        let gap = self.header_gap(pad);
        let light = self.light_theme;
        let arrow = if self.catalog_header.hovered {
            Icon::ChevronUp
        } else {
            Icon::ChevronDown
        };
        let tab = container(arrow.view().width(16).height(16).style(move |_, _| {
            iced::widget::svg::Style {
                color: Some(tokens::accent(light).scale_alpha(grip)),
            }
        }))
        .id("catalog-grip")
        .center_x(GRIP_WIDTH)
        .center_y(GRIP_HEIGHT + 1.)
        .style(move |theme| {
            let mut style = tokens::panel(theme);
            style.border.radius = iced::border::Radius::default().bottom(10);
            style.border.color = style.border.color.scale_alpha(grip);
            style
        });
        let trigger = mouse_area(motion(
            MotionFx::ClipBounds,
            pin(tab)
                .y((grip - 1.) * GRIP_HEIGHT - 1.)
                .width(GRIP_WIDTH)
                .height(gap),
        ))
        .on_enter(Message::CatalogHover(true))
        .on_press(Message::CatalogHover(true))
        .interaction(iced::mouse::Interaction::Pointer);
        let handle: Element<'a, Message> = if grip > 0. {
            container(trigger).center_x(Fill).into()
        } else {
            Space::new().height(gap).into()
        };
        // Retain horizontal tab scroll and selection while the strip is hidden.
        let drawer = {
            motion(
                MotionFx::ClipBounds,
                pin(container(heading).width(Fill).padding([0., pad]))
                    .y(visible - HEADING_HEIGHT)
                    .height(visible),
            )
        };
        let top =
            mouse_area(column![handle, drawer].width(Fill)).on_exit(Message::CatalogHover(false));
        column![
            top,
            container(search).padding([0., pad]).width(Fill),
            results
        ]
        .height(Fill)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_grip_reverses_without_jumps_and_stops() {
        let mut header = CatalogHeader::default();
        header.target(true, false, false);
        header.tick(0.08);
        let partial = header.grip.value();
        assert!(0. < partial && partial < 1.);
        header.target(false, false, false);
        assert_eq!(partial, header.grip.value());
        header.tick(0.4);
        assert!(!header.active());
        assert_eq!(header.grip.value(), 0.);
        header.target(true, false, true);
        assert_eq!(header.collapse.value(), 1.);
        header.hovered = true;
        header.target(true, false, false);
        for _ in 0..30 {
            header.target(true, false, false);
            header.tick(0.016);
        }
        assert!(!header.active());
        assert_eq!(header.grip.value(), 1.);
        assert_eq!(header.collapse.value(), 0.);
        header.target(false, false, true);
        assert!(!header.hovered && !header.active());
    }

    #[test]
    fn catalog_search_returns_both_sections_to_the_top() {
        for page in [Page::List, Page::Cinema] {
            let mut shell = Shell::with_demo(true);
            shell.reduce = true;
            let _ = shell.update(Message::Navigate(Intent::Page(page)));
            let _ = shell.update(if page == Page::List {
                Message::Scroll(430., 500.)
            } else {
                Message::Cinema(cinema::Action::ListScrolled(430., 24.))
            });
            assert_eq!(shell.catalog_header.grip.value(), 1.);
            if page == Page::List {
                let _ = shell.update(Message::Search("тест".into()));
                let _ = shell.update(Message::Tick(
                    Instant::now() + std::time::Duration::from_millis(180),
                ));
                assert_eq!(shell.nav.list.scroll_y, 0.);
                let _ = shell.update(Message::Scroll(0., 436.));
                assert_eq!(shell.catalog_header.viewport, Some(436.));
            } else {
                let _ = shell.update(Message::Cinema(cinema::Action::Query("тест".into())));
                assert!(!shell.cinema_scrolled());
            }
            assert_eq!(shell.catalog_header.grip.value(), 0.);
            assert!(!shell.catalog_header.active());
        }
    }
}
