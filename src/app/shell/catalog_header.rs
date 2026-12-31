use super::*;
use iced::widget::{Space, column, pin};

const RESULTS_INSET: f32 = 12.;
const GRIP_WIDTH: f32 = 34.;
const GRIP_HEIGHT: f32 = 4.;
const GRIP_GAP: f32 = 8.;
const GRIP_OVERLAP: f32 = 10.;
const HEADING_ROW: f32 = 40.;
const HEADING_HEIGHT: f32 = HEADING_ROW + tokens::SECTION_GAP;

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

    fn visible_grip(&self) -> f32 {
        let progress = self.grip.value();
        if progress * GRIP_HEIGHT < 0.5 {
            0.
        } else {
            progress
        }
    }

    fn target(&mut self, down: bool, keep_open: bool, reduce: bool) {
        if !down {
            self.hovered = false;
        }
        self.grip
            .target_symmetric(if down { 1. } else { 0. }, 0.40, reduce);
        let hide = down && !self.hovered && !keep_open;
        self.collapse
            .target_symmetric(if hide { 1. } else { 0. }, 0.40, reduce);
    }
}

pub(super) fn glass_panel(theme: &iced::Theme, alpha: f32) -> container::Style {
    let mut panel = tokens::panel(theme);
    panel.background = Some(tokens::surface(theme).scale_alpha(1. - 0.22 * alpha).into());
    panel
}

impl Shell {
    pub(super) fn catalog_title_size(&self) -> f32 {
        if self.size.width < 1100. {
            24.
        } else {
            tokens::TITLE_SIZE
        }
    }

    pub(super) fn catalog_reclaimed(&self) -> f32 {
        let pad = if self.size.width < 1100. {
            tokens::COMPACT_PADDING
        } else {
            tokens::PAGE_PADDING
        };
        HEADING_HEIGHT * self.catalog_header.collapse.value() + pad - self.header_gap(pad)
    }

    fn catalog_scrolled(&self) -> bool {
        match self.nav.page {
            Page::Home => false,
            Page::List => self.nav.list.scroll_y > 0.,
            Page::Cinema => self.cinema_scrolled(),
        }
    }

    pub(super) fn sync_catalog_header(&mut self, page_changed: bool) {
        let down = self.catalog_scrolled();
        if page_changed
            || !self.window_focused
            || self.cinema_present()
            || self.nav.overlay.is_some()
            || self.nav.dialog.is_some()
        {
            self.catalog_header.hovered = false;
        }
        let keyboard =
            self.keyboard_focus && matches!(self.focus, Some(Focus::Tab(_) | Focus::New));
        let idle = !self.animating();
        // The mode menu extends below the hover target. Its anchor must stay
        // visible until the menu has handled the selection or dismissal.
        // On a scrolled list, let the incoming title finish before folding
        // the drawer back into the grip.
        let menu = self.atlas_mode_menu() || self.returning_to_catalog();
        self.catalog_header.target(
            down,
            keyboard || menu,
            page_changed || !self.motion_enabled(),
        );
        if self.focus == Some(Focus::CatalogTop) && (page_changed || !self.show_catalog_top()) {
            self.focus = match self.nav.page {
                Page::Home => Some(Focus::Home),
                _ => Some(Focus::FilterReset),
            };
        }
        if idle && self.catalog_header.active() {
            self.last = None;
        }
    }

    pub(super) fn show_catalog_top(&self) -> bool {
        self.catalog_header.collapse.value() >= 1. && !self.catalog_header.hovered
    }

    pub(super) fn catalog_view_controls(&self, mode: ViewMode) -> Element<'static, Message> {
        // Reserve the button and its gap progressively. Keep the view switch in
        // the same widget slot and the arrow inactive until the heading is gone.
        let width = 50. * self.catalog_header.collapse.value();
        let slot: Element<'static, Message> = if self.show_catalog_top() {
            container(self.action(
                "Наверх",
                Focus::CatalogTop,
                Message::CatalogTop(self.nav.page),
                false,
            ))
            .width(width)
            .into()
        } else {
            Space::new().width(width).height(40).into()
        };
        row![slot, self.view_switch(mode)]
            .align_y(iced::Alignment::Center)
            .into()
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
        let alpha = self.catalog_header.grip.value();
        container(column![search, options].spacing(10))
            .id("search-filter-panel")
            .padding(16)
            .width(Fill)
            .style(move |theme| glass_panel(theme, alpha))
            .into()
    }

    pub(super) fn join_grip<'a>(&self, page: Element<'a, Message>) -> Element<'a, Message> {
        let grip = self.catalog_header.visible_grip();
        let mark = (grip > 0. && self.nav.page != Page::Home).then(|| {
            let open = (grip - self.catalog_header.collapse.value()).max(0.);
            let width = GRIP_WIDTH * grip + 16. * open;
            container(
                container(Space::new())
                    .id("catalog-grip")
                    .width(width)
                    .height(GRIP_HEIGHT)
                    .style(move |theme| {
                        let base = if tokens::light(theme) {
                            iced::Color::from_rgb8(161, 182, 186)
                        } else {
                            iced::Color::from_rgb8(99, 99, 109)
                        };
                        let accent = tokens::highlight(theme);
                        let mix = |a: f32, b: f32| a + (b - a) * open;
                        container::Style {
                            background: Some(
                                iced::Color::from_rgba(
                                    mix(base.r, accent.r),
                                    mix(base.g, accent.g),
                                    mix(base.b, accent.b),
                                    grip,
                                )
                                .into(),
                            ),
                            border: iced::border::rounded(GRIP_HEIGHT / 2.),
                            ..Default::default()
                        }
                    }),
            )
            .center_x(Fill)
            .align_bottom(tokens::HEADER_HEIGHT + GRIP_HEIGHT / 2.)
        });
        stack![page, mark].into()
    }

    fn header_gap(&self, pad: f32) -> f32 {
        pad + (GRIP_GAP - pad) * self.catalog_header.grip.value()
    }

    pub(super) fn catalog_heading_origin(&self, pad: f32) -> iced::Vector {
        let grip = self.catalog_header.grip.value();
        iced::Vector::new(
            pad + 12. * grip,
            self.header_gap(pad) + 6. * grip - 9. * self.catalog_header.collapse.value(),
        )
    }

    pub(super) fn catalog_padding(&self, pad: f32) -> iced::Padding {
        // Keep the scroll range stable while the header retracts, even if
        // the last row only just overflows the expanded viewport.
        let reclaimed = HEADING_HEIGHT * self.catalog_header.collapse.value();
        iced::Padding::from([tokens::SECTION_GAP, pad + RESULTS_INSET])
            .bottom((2. * pad + reclaimed - self.header_gap(pad)).max(0.))
    }

    pub(super) fn pinned_catalog<'a>(
        &self,
        inset: crate::ui::glass::Inset,
        pad: f32,
        heading: Element<'a, Message>,
        search: Element<'a, Message>,
        results: Element<'a, Message>,
    ) -> Element<'a, Message> {
        // The last subpixel of the handle is culled, but the panel's
        // padding and tint should interpolate continuously to the end.
        let grip = self.catalog_header.grip.value();
        let progress = 1. - self.catalog_header.collapse.value();
        let visible = HEADING_HEIGHT * progress;
        // Borrow space from the gap so the floating tabs have room above
        // and below, without moving search or changing the scroll extent.
        let inset_y = 6. * grip;
        let reveal = crate::ui::glass::Reveal {
            panel_height: HEADING_ROW + 2. * inset_y,
            progress,
            pad,
            origin_width: GRIP_WIDTH,
            outset: 0.,
        };
        let gap = self.header_gap(pad);
        let handle = Space::new().height(gap);
        // Retain horizontal tab scroll and selection while the strip is hidden.
        let drawer = {
            motion(
                // The floating panel already has room around the mode button.
                // At the top only the control clip needs the extra space.
                MotionFx::ClipBounds(Some(crate::ui::glass::Reveal {
                    outset: if self.nav.page == Page::Cinema {
                        (tokens::MODE_HEADING_OUTSET - inset_y).max(0.)
                    } else {
                        0.
                    },
                    ..reveal
                })),
                pin(container(
                    mouse_area(
                        container(heading)
                            .width(Fill)
                            .id("catalog-heading")
                            .height(reveal.panel_height)
                            .padding([inset_y, 12. * grip])
                            .style(move |theme| {
                                let mut panel = tokens::panel(theme);
                                panel.background =
                                    Some(tokens::surface(theme).scale_alpha(0.78 * grip).into());
                                panel.border.color = panel.border.color.scale_alpha(grip);
                                panel
                            }),
                    )
                    .interaction(iced::mouse::Interaction::Idle),
                )
                .width(Fill)
                .padding([0., pad]))
                .y(-9. * (1. - progress))
                .height(HEADING_HEIGHT),
            )
        };
        // Extend the target into the bottom of the header. Track exit over the
        // entire drawer so moving from the handle to a tab keeps it open.
        let hit = (self.catalog_header.visible_grip() > 0.).then(|| {
            // A quick pointer can reach a tab well before the opening
            // animation. Track exit over the destination from frame one.
            let reach = gap
                + if self.catalog_header.hovered {
                    HEADING_HEIGHT
                } else {
                    visible
                };
            let target = mouse_area(Space::new().width(76).height(GRIP_OVERLAP + GRIP_GAP))
                .on_enter(Message::CatalogHover(self.nav.page, true))
                .on_press(Message::CatalogHover(self.nav.page, true))
                .interaction(iced::mouse::Interaction::Pointer);
            pin(mouse_area(
                container(target)
                    .center_x(Fill)
                    .height(GRIP_OVERLAP + reach),
            )
            .on_exit(Message::CatalogHover(self.nav.page, false)))
            .width(Fill)
            .height(reach)
            .y(-GRIP_OVERLAP)
        });
        let list_part = |item: Element<'a, Message>| {
            if self.nav.page == Page::Cinema {
                motion(
                    MotionFx::AtlasPiece(crate::ui::effects::atlas::Piece::List),
                    item,
                )
            } else {
                item
            }
        };
        let panels = stack![
            column![
                handle,
                drawer,
                container(
                    mouse_area(list_part(search)).interaction(iced::mouse::Interaction::Idle)
                )
                .padding([0., pad])
                .width(Fill),
            ]
            .width(Fill),
            hit
        ];
        // Stack lays out its base first, so even wrapped filters reserve exactly
        // their measured height in the scrollable underneath, in the same frame.
        stack![motion(MotionFx::MeasureInset(inset.clone()), panels)]
            .push_under(list_part(motion(
                MotionFx::Glass(crate::ui::glass::Panels {
                    inset,
                    reveal,
                    gap,
                    visible,
                    // At offset zero the strip only contains the spacer. Avoid
                    // a second pass for the entire return-to-top animation.
                    enabled: grip > 0. && self.catalog_scrolled(),
                    at_top: !self.catalog_scrolled(),
                }),
                results,
            )))
            .width(Fill)
            .height(Fill)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_pointer_reaches_tabs_before_the_drawer_finishes_opening() {
        use iced::advanced::{Layout, layout::Limits, widget::Tree};
        let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ));
        let size = iced::Size::new(900., 640.);
        for page in [Page::List, Page::Cinema] {
            let mut app = Shell::with_demo(true);
            app.nav.page = page;
            app.window_focused = true;
            app.reduce = false;
            app.system_reduce = false;
            let _ = app.update(if page == Page::List {
                Message::Scroll(220., 500.)
            } else {
                Message::Cinema(cinema::Action::ListScrolled(220., 184.))
            });
            app.catalog_header.tick(1.);
            let mut tree = Tree::empty();
            for (x, y, expected) in [(450., 3., true), (270., 32., true), (270., 86., false)] {
                let mut messages = Vec::new();
                let position = iced::Point::new(x, y);
                let mut panel = app.pinned_catalog(
                    Default::default(),
                    tokens::COMPACT_PADDING,
                    Space::new().width(Fill).height(HEADING_ROW).into(),
                    Space::new().width(Fill).height(72).into(),
                    Space::new().width(Fill).height(Fill).into(),
                );
                let widget = panel.as_widget_mut();
                tree.diff(&*widget);
                let node =
                    widget.layout(&mut tree, &renderer, &Limits::new(iced::Size::ZERO, size));
                widget.update(
                    &mut tree,
                    &iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }),
                    Layout::new(&node),
                    iced::mouse::Cursor::Available(position),
                    &renderer,
                    &mut iced::advanced::clipboard::Null,
                    &mut iced::advanced::Shell::new(&mut messages),
                    &iced::Rectangle::with_size(size),
                );
                for message in messages {
                    let _ = app.update(message);
                }
                assert_eq!(app.catalog_header.hovered, expected, "{page:?} {x} {y}");
                app.catalog_header.tick(0.016);
            }
        }
    }

    #[test]
    fn cinema_mode_menu_holds_the_grip_until_dismissed() {
        use cinema::atlas::{Command, Menu};
        let mut app = Shell::with_demo(true);
        app.nav.page = Page::Cinema;
        app.window_focused = true;
        app.reduce = true;
        let _ = app.update(Message::Cinema(cinema::Action::ListScrolled(220., 184.)));
        assert!(app.show_catalog_top());
        for close in [Message::Dismiss, Message::WindowFocus(false)] {
            let _ = app.update(Message::CatalogHover(Page::Cinema, true));
            let _ = app.update(Message::Cinema(cinema::Action::Atlas(Command::Menu(Some(
                Menu::Mode,
            )))));
            let _ = app.update(Message::CatalogHover(Page::Cinema, false));
            assert!(app.atlas_mode_menu());
            assert_eq!(app.catalog_header.collapse.value(), 0.);
            let _ = app.update(close);
            assert!(!app.atlas_popup());
            assert!(app.show_catalog_top());
        }
    }

    #[test]
    fn opening_a_cinema_card_releases_the_catalog_grip() {
        let mut app = Shell::with_demo(true);
        app.nav.page = Page::Cinema;
        app.window_focused = true;
        app.reduce = true;
        let _ = app.update(Message::Cinema(cinema::Action::ListScrolled(220., 184.)));
        let _ = app.update(Message::CatalogHover(Page::Cinema, true));
        assert!(app.catalog_header.hovered);
        let _ = app.update(Message::Cinema(cinema::Action::Open(
            uuid::Uuid::from_u128(100),
        )));
        assert!(app.cinema_present());
        assert!(!app.catalog_header.hovered);
        assert!(app.show_catalog_top());
    }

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
    fn grip_disappears_with_the_last_visible_pixel() {
        let mut header = CatalogHeader::default();
        header.target(true, false, true);
        header.target(false, false, false);
        header.tick(0.12);
        assert!((0.01..0.9).contains(&header.visible_grip()));
        header.tick(0.20);
        assert!(header.active());
        assert_eq!(header.visible_grip(), 0.);
    }

    #[test]
    fn switching_catalogs_resets_scroll_and_releases_the_heading() {
        for reduced in [false, true] {
            let mut shell = Shell::with_demo(true);
            shell.nav.page = Page::Home;
            shell.reduce = reduced;
            shell.system_reduce = false;
            shell.window_focused = true;
            for page in [Page::Cinema, Page::List, Page::Cinema, Page::List] {
                let previous = shell.nav.page;
                shell.keyboard_focus = true;
                shell.focus = Some(Focus::Tab(0));
                let _ = shell.update(Message::Animate(
                    Box::new(Message::Navigate(Intent::Page(page))),
                    false,
                ));
                let start = shell
                    .pending_motion
                    .as_ref()
                    .map_or_else(Instant::now, |p| p.end);
                let _ = shell.update(Message::Tick(start));
                assert_eq!(shell.nav.page, page);
                assert_eq!(shell.catalog_header.grip.value(), 0.);
                assert_eq!(shell.catalog_header.collapse.value(), 0.);
                assert!(!shell.catalog_header.hovered);
                if page == Page::List {
                    assert_eq!(shell.nav.list.scroll_y, 0.);
                    let _ = shell.update(Message::Scroll(430., 500.));
                } else {
                    assert!(!shell.cinema_scrolled());
                    let _ = shell.update(Message::Cinema(cinema::Action::ListScrolled(430., 24.)));
                }
                let _ = shell.update(Message::CatalogHover(previous, true));
                for ms in [1, 80, 450] {
                    let _ =
                        shell.update(Message::Tick(start + std::time::Duration::from_millis(ms)));
                }
                assert_eq!(shell.catalog_header.collapse.value(), 1.);
                assert!(!shell.catalog_header.active());
                let _ = shell.update(Message::CatalogHover(page, true));
                assert!(shell.catalog_header.hovered);
            }
        }
    }

    #[test]
    fn catalog_top_only_appears_when_folded_and_preserves_search() {
        for page in [Page::List, Page::Cinema] {
            let mut shell = Shell::with_demo(true);
            shell.reduce = true;
            let _ = shell.update(Message::Navigate(Intent::Page(page)));
            shell.nav.list.search = "тест".into();
            assert!(!shell.show_catalog_top());
            let _ = shell.update(if page == Page::List {
                Message::Scroll(430., 500.)
            } else {
                Message::Cinema(cinema::Action::ListScrolled(430., 24.))
            });
            assert!(shell.show_catalog_top());
            let _ = shell.update(Message::CatalogHover(page, true));
            assert!(!shell.show_catalog_top());
            let _ = shell.update(Message::CatalogHover(page, false));
            let _ = shell.update(Message::CatalogTop(page));
            assert!(!shell.show_catalog_top());
            assert_eq!(shell.nav.list.scroll_y, 0.);
            assert!(!shell.cinema_scrolled());
            assert_eq!(shell.nav.list.search, "тест");
        }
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
