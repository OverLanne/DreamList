//! Explicitly invoked offscreen layout artifacts; native AppKit subviews are not rendered here.
use super::*;
use iced::advanced::{Layout, layout::Limits, widget::Tree};
#[derive(Default)]
pub(super) struct Bounds(pub(super) std::collections::HashMap<&'static str, iced::Rectangle>);
impl iced::advanced::widget::Operation for Bounds {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        operate(self);
    }
    fn scrollable(
        &mut self,
        id: Option<&iced::advanced::widget::Id>,
        bounds: iced::Rectangle,
        content_bounds: iced::Rectangle,
        translation: iced::Vector,
        _state: &mut dyn iced::advanced::widget::operation::Scrollable,
    ) {
        for key in ["cinema-audit-rows", "atlas-settings-list", "atlas-tabs"] {
            if id == Some(&iced::advanced::widget::Id::new(key)) {
                self.0.insert(key, bounds);
                self.0.insert(
                    match key {
                        "cinema-audit-rows" => "audit-scrolled",
                        "atlas-tabs" => "branches-scrolled",
                        _ => "settings-scrolled",
                    },
                    content_bounds - translation,
                );
            }
        }
        if id == Some(&iced::advanced::widget::Id::new("extra-episode-lengths")) {
            self.0.insert("extra-episode-lengths", bounds);
        }
        if id == Some(&iced::advanced::widget::Id::new("journal-stats-feed")) {
            self.0.insert("journal-stats-feed", bounds);
        }
        if id == Some(&iced::advanced::widget::Id::new("exchange-rows")) {
            self.0.insert("exchange-rows", bounds);
        }
        if id == Some(&iced::advanced::widget::Id::new("compact-page")) {
            self.0.insert("compact-page", bounds);
            self.0.insert("compact-content", content_bounds);
        }
        if id == Some(&iced::advanced::widget::Id::new("filter-tag-results")) {
            self.0.insert("filter-tag-results", bounds);
            self.0.insert("filter-tag-results-content", content_bounds);
        }
        if id == Some(&iced::advanced::widget::Id::new("note-attachments-scroll")) {
            self.0.insert("note-attachments-scroll", bounds);
        }
        if id == Some(&iced::advanced::widget::Id::new("catalog-entries")) {
            self.0.insert("catalog-entries", bounds);
            self.0.insert("catalog-entries-content", content_bounds);
        }
        if id == Some(&iced::advanced::widget::Id::new("attachment-quality-rail")) {
            self.0.insert("attachment-quality-rail", bounds);
            self.0
                .insert("attachment-quality-rail-content", content_bounds);
        }
    }
    fn container(&mut self, id: Option<&iced::advanced::widget::Id>, bounds: iced::Rectangle) {
        for key in [
            "audit-success",
            "audit-panel",
            "exchange-mode",
            "exchange-step-0",
            "exchange-step-1",
            "exchange-step-2",
            "exchange-tip",
            "exchange-options",
            "priority-picker",
            "view-status",
            "cover-announcement",
            "cover-score",
            "cinema-cover-art",
            "cover-universe",
            "cinema-mark-watched",
            "cinema-watch-ring",
            "episode-counter",
            "atlas-episode-five",
            "atlas-inspector",
            "atlas-open-card",
            "atlas-next-season",
            "list-sort",
            "view-Cards",
            "view-Compact",
            "view-List",
            "cinema-favorite",
            "favorite-tab",
            "download-toggle",
            "exchange-count",
            "storage-panel",
            "compact-toast",
            "compact-footer",
            "compact-result",
            "recovery-OpenLibrary",
            "recovery-CreateLibrary",
            "recovery-RetryLibrary",
            "upgrade-panel",
            "upgrade-options",
            "upgrade-warning",
            "upgrade-steps",
            "upgrade-footer",
            "home-content",
            "home-cinema-summary",
            "home-recommendations",
            "home-watching-progress",
            "home-planned-date",
            "search-filter-panel",
            "catalog-grip",
            "catalog-exchange",
            "catalog-heading",
            "button:CatalogTop:Наверх",
            "description",
            "description-frame",
            "card-title-view",
            "media-view",
            "note-document",
            "note-cover-banner",
            "format-toolbar",
            "property-date",
            "property-category",
            "more-attachments",
            "card-panel",
            "card-sections",
            "card-edit-links",
            "card-timestamp",
            "tile-preview-fade",
            "tile-cover-shade",
            "tile-empty-gradient",
            "quick-theme-button",
            "cinema-tile-preview",
            "cinema-filter-options",
            "cinema-filter-statuses",
            "status-selection-mode",
            "cinema-status-0",
            "cinema-whole-series",
            "cinema-cover-auto",
            "cinema-cover-present",
            "cinema-cover-missing",
            "cinema-status-5",
            "photo-content",
            "cinema-rail-toggle",
            "cinema-downloaded",
            "filter-options",
            "filter-menu",
            "filter-tags",
            "episode-help",
            "notes-sort-Title",
            "filter-priority",
            "filter-direction",
            "catalog-editor",
            "catalog-tabs",
            "links-title",
            "link-directions",
        ] {
            if id == Some(&iced::advanced::widget::Id::new(key)) {
                self.0.insert(key, bounds);
            }
        }
    }
}

#[derive(Default)]
struct TestClipboard(Option<String>);

impl iced::advanced::Clipboard for TestClipboard {
    fn read(&self, _: iced::advanced::clipboard::Kind) -> Option<String> {
        self.0.clone()
    }

    fn write(&mut self, _: iced::advanced::clipboard::Kind, text: String) {
        self.0 = Some(text);
    }
}

pub(super) fn render(shell: &Shell, name: &str) -> Bounds {
    render_with_scroll_offset(shell, name, None)
}

pub(super) fn render_with_scroll_offset(
    shell: &Shell,
    name: &str,
    offset: Option<(
        iced::widget::Id,
        iced::advanced::widget::operation::scrollable::AbsoluteOffset<Option<f32>>,
    )>,
) -> Bounds {
    for font in [
        crate::ui::fonts::REGULAR,
        crate::ui::fonts::BOLD,
        crate::ui::fonts::ITALIC,
        crate::ui::fonts::BOLD_ITALIC,
    ] {
        iced_tiny_skia::graphics::text::font_system()
            .write()
            .unwrap()
            .load_font(std::borrow::Cow::Borrowed(font));
    }
    let mut renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
        crate::ui::fonts::FAMILY,
        iced::Pixels(16.),
    ));
    let mut element = shell.view();
    let mut tree = Tree::new(element.as_widget());
    let node =
        element
            .as_widget_mut()
            .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, shell.size));
    if let Some((id, offset)) = offset {
        let mut operation =
            iced::advanced::widget::operation::scrollable::scroll_to::<()>(id, offset);
        element
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &renderer, &mut operation);
    }
    let copy = match name {
        "cinema-selected-title" => Some(("cinema-view-title", "Орбита тишины")),
        "cinema-selected-description" => Some((
            "cinema-view-description",
            "Экипаж орбитальной станции принимает сигнал из сектора, который считался пустым.",
        )),
        _ => None,
    };
    let input = copy.map(|(id, _)| id).or(match shell.focus {
        Some(Focus::Search) => Some("search"),
        Some(Focus::Title) => Some("title"),
        Some(Focus::Date) => Some("date"),
        Some(Focus::TagInput) => Some("tag-input"),
        Some(Focus::CatalogName) => Some("catalog-name"),
        _ => None,
    });
    if let Some(id) = input {
        let mut operation = iced::advanced::widget::operation::focusable::focus::<()>(
            iced::advanced::widget::Id::new(id),
        );
        element
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &renderer, &mut operation);
    }
    let mut measured = Bounds::default();
    element
        .as_widget_mut()
        .operate(&mut tree, Layout::new(&node), &renderer, &mut measured);
    let bounds = iced::Rectangle::with_size(shell.size);
    assert_eq!(node.size(), shell.size);
    if let Some(current) = name
        .strip_prefix("transfer-")
        .and_then(|v| v.parse::<usize>().ok())
    {
        let steps =
            ["exchange-step-0", "exchange-step-1", "exchange-step-2"].map(|key| measured.0[key]);
        let options = measured.0["exchange-options"];
        assert!(
            steps
                .windows(2)
                .all(|w| w[0].x == w[1].x && w[0].y + w[0].height < w[1].y)
        );
        assert!(steps[0].x + steps[0].width < options.x);
        assert!(options.x + options.width < measured.0["exchange-count"].x);
        assert_eq!(measured.0.contains_key("exchange-tip"), current == 0);
        for (index, step) in steps.into_iter().enumerate() {
            let mut messages = Vec::new();
            for event in [
                iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left),
                iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left),
            ] {
                element.as_widget_mut().update(
                    &mut tree,
                    &iced::Event::Mouse(event),
                    Layout::new(&node),
                    iced::mouse::Cursor::Available(step.center()),
                    &renderer,
                    &mut iced::advanced::clipboard::Null,
                    &mut iced::advanced::Shell::new(&mut messages),
                    &bounds,
                );
            }
            let chosen = messages
                .iter()
                .map(|m| match m {
                    Message::PressResponse(_, inner) => inner.as_ref(),
                    other => other,
                })
                .any(|m| matches!(m, Message::Exchange(exchange::Action::Step(i)) if *i == index));
            assert_eq!(chosen, current != index, "{messages:?}");
        }
    }
    if let Some((_, expected)) = copy {
        use iced::keyboard::{Key, Location, Modifiers, key};
        let key = Key::Character("c".into());
        let event = iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: key::Physical::Code(key::Code::KeyC),
            location: Location::Standard,
            modifiers: Modifiers::COMMAND,
            text: None,
            repeat: false,
        });
        let mut clipboard = TestClipboard::default();
        element.as_widget_mut().update(
            &mut tree,
            &event,
            Layout::new(&node),
            iced::mouse::Cursor::Unavailable,
            &renderer,
            &mut clipboard,
            &mut iced::advanced::Shell::new(&mut Vec::new()),
            &bounds,
        );
        assert_eq!(clipboard.0.as_deref(), Some(expected));
    }
    if name == "card-view" {
        let panel = measured.0["card-panel"];
        for (point, closes) in [(iced::Point::new(4., 4.), true), (panel.center(), false)] {
            let mut messages = Vec::new();
            element.as_widget_mut().update(
                &mut tree,
                &iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)),
                Layout::new(&node),
                iced::mouse::Cursor::Available(point),
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut iced::advanced::Shell::new(&mut messages),
                &bounds,
            );
            assert_eq!(
                messages.iter().any(|message| match message {
                    Message::Animate(action, false) =>
                        matches!(**action, Message::Navigate(Intent::Close)),
                    Message::Navigate(Intent::Close) => !shell.motion_enabled(),
                    _ => false,
                }),
                closes
            );
        }
    }
    let theme = shell.theme();
    let style = iced::advanced::renderer::Style {
        text_color: theme.palette().text,
    };
    let sort = (name == "notes-sort-menu").then(|| measured.0["notes-sort-Title"]);
    let picker = (name == "priority-menu").then(|| measured.0["priority-picker"]);
    let menu_trigger = picker.or_else(|| {
        name.starts_with("view-status-")
            .then(|| measured.0["view-status"])
    });
    let mut messages = Vec::new();
    let mut clipboard = iced::advanced::clipboard::Null;
    let press = iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left));
    let help = (name == "ep-help").then(|| measured.0["episode-help"]);
    let mut cursor = menu_trigger
        .or(help)
        .map_or(iced::mouse::Cursor::Unavailable, |rect| {
            iced::mouse::Cursor::Available(rect.center())
        });
    if name == "atlas-hover" {
        let panel = measured.0["atlas-inspector"];
        for y in [panel.y + 3., panel.center_y(), panel.y + panel.height - 18.] {
            for delta in [-60., 60.] {
                let mut emitted = Vec::new();
                let mut ui = iced::advanced::Shell::new(&mut emitted);
                element.as_widget_mut().update(
                    &mut tree,
                    &iced::Event::Mouse(iced::mouse::Event::WheelScrolled {
                        delta: iced::mouse::ScrollDelta::Pixels { x: delta, y: 0. },
                    }),
                    Layout::new(&node),
                    iced::mouse::Cursor::Available(iced::Point::new(panel.center_x(), y)),
                    &renderer,
                    &mut clipboard,
                    &mut ui,
                    &bounds,
                );
                assert!(ui.is_event_captured());
                assert!(!emitted.iter().any(|m| matches!(
                    m,
                    Message::Cinema(cinema::Action::Atlas(cinema::atlas::Command::Scroll(_)))
                )));
            }
        }
        let position = measured.0["atlas-episode-five"].center();
        let now = Instant::now();
        cursor = iced::mouse::Cursor::Available(position);
        for event in [
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }),
            iced::Event::Window(iced::window::Event::RedrawRequested(now)),
            iced::Event::Window(iced::window::Event::RedrawRequested(
                now + std::time::Duration::from_millis(190),
            )),
            press.clone(),
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                iced::mouse::Button::Left,
            )),
        ] {
            element.as_widget_mut().update(
                &mut tree,
                &event,
                Layout::new(&node),
                cursor,
                &renderer,
                &mut clipboard,
                &mut iced::advanced::Shell::new(&mut messages),
                &bounds,
            );
        }
        assert_eq!(
            messages
                .iter()
                .filter(|m| matches!(
                    m,
                    Message::Cinema(cinema::Action::Atlas(cinema::atlas::Command::Mark(_, 5)))
                ))
                .count(),
            1,
            "{messages:?}"
        );
    }
    if name == "cinema-edit-add-cover" || name == "quick-detail-watching" {
        let position = measured.0["cinema-cover-art"].center();
        cursor = iced::mouse::Cursor::Available(position);
        element.as_widget_mut().update(
            &mut tree,
            &iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }),
            Layout::new(&node),
            cursor,
            &renderer,
            &mut clipboard,
            &mut iced::advanced::Shell::new(&mut messages),
            &bounds,
        );
    }
    let stats_row = name
        .strip_prefix("stats-ring-")
        .and_then(|v| v.parse::<usize>().ok());
    if let Some(n) = stats_row {
        let feed = measured.0["journal-stats-feed"];
        let position = iced::Point::new(feed.center_x(), feed.y + 40. + n as f32 * 80.);
        cursor = iced::mouse::Cursor::Available(position);
        let start = Instant::now();
        for event in [
            iced::Event::Window(iced::window::Event::RedrawRequested(start)),
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }),
            // Sample pixels after the window's depth transform has settled.
            iced::Event::Window(iced::window::Event::RedrawRequested(
                start + std::time::Duration::from_millis(500),
            )),
        ] {
            element.as_widget_mut().update(
                &mut tree,
                &event,
                Layout::new(&node),
                cursor,
                &renderer,
                &mut clipboard,
                &mut iced::advanced::Shell::new(&mut messages),
                &bounds,
            );
        }
    }
    let cover_preview = name == "paired-tabs"
        || name.starts_with("cover-project-")
        || name.starts_with("cover-title-");
    if cover_preview {
        let position = measured.0["cover-announcement"].center();
        cursor = iced::mouse::Cursor::Available(position);
        for point in [position, iced::Point::ORIGIN] {
            element.as_widget_mut().update(
                &mut tree,
                &iced::Event::Mouse(iced::mouse::Event::CursorMoved { position: point }),
                Layout::new(&node),
                iced::mouse::Cursor::Available(point),
                &renderer,
                &mut clipboard,
                &mut iced::advanced::Shell::new(&mut messages),
                &bounds,
            );
            assert!(messages.iter().any(|message| matches!(message,
                Message::Cinema(cinema::Action::HoverAnnouncement(_, on)) if *on == (point == position))));
        }
    }
    if menu_trigger.is_some() || help.is_some() {
        element.as_widget_mut().update(
            &mut tree,
            &press,
            Layout::new(&node),
            cursor,
            &renderer,
            &mut clipboard,
            &mut iced::advanced::Shell::new(&mut messages),
            &bounds,
        );
    }
    element.as_widget().draw(
        &tree,
        &mut renderer,
        &theme,
        &style,
        Layout::new(&node),
        cursor,
        &bounds,
    );
    if menu_trigger.is_some() || help.is_some() || shell.sort_open || shell.atlas_menu_open() {
        let overlay = element
            .as_widget_mut()
            .overlay(
                &mut tree,
                Layout::new(&node),
                &renderer,
                &bounds,
                iced::Vector::ZERO,
            )
            .expect("overlay opens");
        let mut overlay = iced::advanced::overlay::Nested::new(overlay);
        let menu = overlay.layout(&renderer, shell.size);
        if menu_trigger.is_some() && shell.motion_enabled() {
            // Render the expanded menu, not its first (fully clipped) frame.
            std::thread::sleep(std::time::Duration::from_millis(206));
        }
        if shell.sort_open || shell.atlas_menu_open() {
            overlay.update(
                &iced::Event::Window(iced::window::Event::RedrawRequested(
                    Instant::now() + std::time::Duration::from_millis(220),
                )),
                Layout::new(&menu),
                cursor,
                &renderer,
                &mut clipboard,
                &mut iced::advanced::Shell::new(&mut messages),
            );
        }
        overlay.draw(&mut renderer, &theme, &style, Layout::new(&menu), cursor);

        if shell.sort_open {
            let trigger = measured.0["list-sort"];
            let position = iced::Point::new(trigger.center_x(), trigger.y + trigger.height + 54.);
            messages.clear();
            for event in [
                press.clone(),
                iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                    iced::mouse::Button::Left,
                )),
            ] {
                let mut dispatch = iced::advanced::Shell::new(&mut messages);
                overlay.update(
                    &event,
                    Layout::new(&menu),
                    iced::mouse::Cursor::Available(position),
                    &renderer,
                    &mut clipboard,
                    &mut dispatch,
                );
                assert!(dispatch.is_event_captured());
            }
            assert_eq!(
                messages
                    .iter()
                    .filter(|m| matches!(
                        match m {
                            Message::PressResponse(_, msg) => msg.as_ref(),
                            other => other,
                        },
                        Message::QuickSort(
                            QuickSort::Note(SortBy::Updated)
                                | QuickSort::Cinema(cinema::CinemaSort::Updated)
                        )
                    ))
                    .count(),
                1,
                "{messages:?}"
            );
        }

        if let Some(field) = picker {
            let last = iced::Point::new(field.center_x(), field.y + 4.5 * field.height);
            let download = measured.0["download-toggle"].center();
            drop(overlay);
            messages.clear();
            for (event, point) in [
                (
                    iced::Event::Mouse(iced::mouse::Event::CursorMoved { position: last }),
                    last,
                ),
                (
                    iced::Event::Mouse(iced::mouse::Event::CursorMoved { position: download }),
                    download,
                ),
                (press.clone(), download),
                (
                    iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                        iced::mouse::Button::Left,
                    )),
                    download,
                ),
                (
                    iced::Event::Window(iced::window::Event::RedrawRequested(
                        Instant::now() + std::time::Duration::from_millis(180),
                    )),
                    download,
                ),
            ] {
                let mut cursor = iced::mouse::Cursor::Available(point);
                if let Some(layer) = element.as_widget_mut().overlay(
                    &mut tree,
                    Layout::new(&node),
                    &renderer,
                    &bounds,
                    iced::Vector::ZERO,
                ) {
                    let mut overlay = iced::advanced::overlay::Nested::new(layer);
                    let menu = overlay.layout(&renderer, shell.size);
                    let mut dispatch = iced::advanced::Shell::new(&mut messages);
                    overlay.update(
                        &event,
                        Layout::new(&menu),
                        cursor,
                        &renderer,
                        &mut clipboard,
                        &mut dispatch,
                    );
                    if dispatch.is_event_captured() {
                        continue;
                    }
                    if overlay.mouse_interaction(Layout::new(&menu), cursor, &renderer)
                        != iced::mouse::Interaction::None
                    {
                        cursor = iced::mouse::Cursor::Unavailable;
                    }
                }
                element.as_widget_mut().update(
                    &mut tree,
                    &event,
                    Layout::new(&node),
                    cursor,
                    &renderer,
                    &mut clipboard,
                    &mut iced::advanced::Shell::new(&mut messages),
                    &bounds,
                );
            }
            let mut actions = messages.iter().map(|m| match m {
                Message::PressResponse(_, inner) => inner.as_ref(),
                other => other,
            });
            assert_eq!(
                actions
                    .clone()
                    .filter(|m| matches!(m, Message::Cinema(cinema::Action::Downloaded(true))))
                    .count(),
                1,
                "{messages:?}"
            );
            assert!(
                !actions.any(|m| matches!(m, Message::Cinema(cinema::Action::SetPriority(..))))
            );
            assert!(
                element
                    .as_widget_mut()
                    .overlay(
                        &mut tree,
                        Layout::new(&node),
                        &renderer,
                        &bounds,
                        iced::Vector::ZERO
                    )
                    .is_none(),
                "priority menu still open"
            );
        }
    }
    if let Some(tile) = sort {
        for event in [
            press,
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                iced::mouse::Button::Left,
            )),
        ] {
            element.as_widget_mut().update(
                &mut tree,
                &event,
                Layout::new(&node),
                iced::mouse::Cursor::Available(tile.center()),
                &renderer,
                &mut clipboard,
                &mut iced::advanced::Shell::new(&mut messages),
                &bounds,
            );
        }
        assert_eq!(
            messages
                .iter()
                .filter(|m| matches!(
                    match m {
                        Message::PressResponse(_, inner) => inner.as_ref(),
                        other => other,
                    },
                    Message::Sort(SortBy::Title)
                ))
                .count(),
            1
        );
    }
    let scale = if cover_preview { 2 } else { 1 };
    let width = shell.size.width as u32 * scale;
    let height = shell.size.height as u32 * scale;
    let mut pixmap = tiny_skia::Pixmap::new(width, height).unwrap();
    let mut mask = tiny_skia::Mask::new(width, height).unwrap();
    let viewport = iced_tiny_skia::graphics::Viewport::with_physical_size(
        iced::Size::new(width, height),
        scale as f32,
    );
    let iced::Renderer::Secondary(renderer) = &mut renderer else {
        unreachable!()
    };
    renderer.draw(
        &mut pixmap.as_mut(),
        &mut mask,
        &viewport,
        &[iced::Rectangle::with_size(Size::new(
            width as f32,
            height as f32,
        ))],
        theme.palette().background,
    );
    // The software compositor writes BGRA while the PNG encoder expects RGBA.
    for pixel in pixmap.data_mut().chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    if name == "atlas-card-universe-hover" {
        // Moving the SVG outside the button is invisible to bounds checks.
        let capsule = measured.0["cover-universe"];
        let x = capsule.x as u32 + 14;
        let y = capsule.center_y() as u32 - 9;
        let mut ink = 0;
        for i in x..x + 18 {
            for j in y..y + 18 {
                let p = pixmap.pixel(i, j).unwrap();
                if p.green().saturating_sub(p.red()) > 50 {
                    ink += 1;
                }
            }
        }
        assert!(ink > 16, "missing orbit in hovered button: {ink} pixels");
    }
    if let Some(n) = stats_row {
        // Sample the rendered dot and outline independently. A shifted ring or
        // a stale repeat color fails even if hover still highlights the button.
        let feed = measured.0["journal-stats-feed"];
        let x = (feed.x + 6. + 59. + 8. + 14.).round() as u32;
        for i in 0..2 {
            let y = (feed.y + 40. + i as f32 * 80.).round() as u32;
            let dot = pixmap.pixel(x, y).unwrap();
            assert!(dot.blue().max(dot.green()) > 120, "Missing dot at {x},{y}");
            let ring = pixmap.pixel(x + 6, y).unwrap();
            let same_color = dot.red().abs_diff(ring.red()) < 35
                && dot.green().abs_diff(ring.green()) < 35
                && dot.blue().abs_diff(ring.blue()) < 35;
            assert_eq!(same_color, i == n, "row {i} at {x},{y}: {dot:?}, {ring:?}");
        }
    }
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/p12-visual");
    std::fs::create_dir_all(&folder).unwrap();
    if cover_preview {
        let art = measured.0["cinema-cover-art"];
        let rect = tiny_skia::IntRect::from_xywh(
            (art.x * 2.).round() as i32,
            (art.y * 2.).round() as i32,
            (art.width * 2.).round() as u32,
            (art.height * 2.).round() as u32,
        )
        .unwrap();
        pixmap
            .clone_rect(rect)
            .unwrap()
            .save_png(folder.join(format!("{name}.png")))
            .unwrap();
    }
    pixmap
        .save_png(folder.join(format!(
            "{name}-{}x{}.png",
            shell.size.width as u32, shell.size.height as u32
        )))
        .unwrap();
    if !shell.editing
        && shell
            .notes
            .as_ref()
            .is_none_or(|notes| notes.items.is_empty())
        && let Some(panel) = measured.0.get("card-panel")
    {
        assert!(
            (panel.center_x() - shell.size.width / 2.).abs() <= 1.,
            "{name}"
        );
    }
    if let (Some(panel), Some(sections)) = (
        measured.0.get("card-panel"),
        measured.0.get("card-sections"),
    ) {
        assert!(
            (panel.center_x() - sections.center_x()).abs() <= 1.,
            "{name}"
        );
    }
    if let (Some(panel), Some(links)) = (
        measured.0.get("card-panel"),
        measured.0.get("card-edit-links"),
    ) {
        assert!((panel.center_x() - links.center_x()).abs() <= 1., "{name}");
    }
    if let (Some(description), Some(timestamp)) = (
        measured.0.get("description-frame"),
        measured.0.get("card-timestamp"),
    ) {
        assert!(timestamp.y >= description.y + description.height);
        assert!(timestamp.x >= measured.0["card-panel"].x);
        assert!(timestamp.width > 120.);
    }
    if shell.note_editor.is_some() {
        let note = measured
            .0
            .get("note-document")
            .expect("native note editor frame");
        assert!(note.height >= 160.);
    }
    if let (Some(slot), Some(frame)) = (
        measured.0.get("description"),
        measured.0.get("description-frame"),
    ) {
        assert_eq!(slot.x - frame.x, 4.);
        assert_eq!(slot.y - frame.y, 4.);
    }
    if let Some(title) = measured.0.get("card-title-view") {
        assert!(
            title.height <= 90.1,
            "{name}: title must not displace controls"
        );
    }
    if shell.nav.dialog.is_none()
        && matches!(shell.nav.overlay, Some(Overlay::Card(_) | Overlay::NewCard))
        && shell.description_visible()
    {
        let description = measured.0.get("description").expect("visible editor frame");
        assert!(
            description.height >= 48.,
            "{name}: editor too small: {description:?}"
        );
        assert!(
            description.y + description.height <= shell.size.height,
            "{name}: editor outside window"
        );
    }
    measured
}
fn resize(shell: &mut Shell, width: f32, height: f32) {
    shell.size = Size::new(width, height);
    shell.density.target(
        if Density::for_window(width, height) == Density::Compact {
            1.
        } else {
            0.
        },
        0.,
        true,
    );
}

#[test]
#[ignore = "render and select a Notes sort tile"]
fn render_notes_sort_menu() {
    let mut shell = Shell::with_demo(true);
    shell.tags = ["Идеи", "Лунный берег", "Сценарий"]
        .into_iter()
        .map(|name| Tag {
            id: TagId::new(),
            key: crate::domain::model::name_key(name),
            name: name.into(),
            color: None,
        })
        .collect();
    let _ = shell.update(Message::Navigate(Intent::Page(Page::List)));
    let _ = shell.update(Message::Filters);
    assert_eq!(shell.notes_section, NotesSection::Sort);
    for (width, height) in [(900., 640.), (1280., 850.)] {
        resize(&mut shell, width, height);
        let layout = render(&shell, "notes-sort-menu");
        let options = layout.0["filter-options"];
        assert_eq!(layout.0["filter-direction"].width, 88.);
        let sort = layout.0["notes-sort-Title"];
        assert!(sort.x > options.x && sort.x + sort.width < options.x + options.width);
        assert_eq!(options.height, layout.0["filter-menu"].height);
    }
    let days = shell.filter_days();
    let _ = shell.update(Message::FilterDay(days[5]));
    let _ = shell.update(Message::FilterDay(days[2]));
    let _ = shell.update(Message::FilterTag(shell.tags[0].id));
    let _ = shell.update(Message::FilterPhoto);
    for (section, name) in [
        (NotesSection::Dates, "notes-dates"),
        (NotesSection::Tags, "notes-tags"),
        (NotesSection::Media, "notes-media"),
    ] {
        shell.notes_section = section;
        for (w, h) in [(900., 640.), (1280., 850.)] {
            resize(&mut shell, w, h);
            let layout = render(&shell, name);
            let key = if section == NotesSection::Tags {
                "filter-tags"
            } else {
                "filter-options"
            };
            assert_eq!(layout.0[key].height, layout.0["filter-menu"].height);
            if section == NotesSection::Tags {
                shell.light_theme = true;
                let light = render(&shell, "notes-tags-light");
                assert_eq!(light.0[key], layout.0[key]);
                shell.light_theme = false;
            }
        }
    }
}

#[test]
#[ignore = "render the centered home content at compact and wide window sizes"]
fn render_home_max_width() {
    let mut shell = Shell::with_demo(true);
    shell.featured = shell.cards.first().map(|card| card.manifest.id);
    let minimum = Shell::MIN_WINDOW_SIZE;
    for (window_width, window_height, content_width) in [
        (
            minimum.width,
            minimum.height,
            minimum.width - 2. * tokens::COMPACT_PADDING,
        ),
        (1280., 850., minimum.width),
        (1600., 850., minimum.width),
    ] {
        resize(&mut shell, window_width, window_height);
        let layout = render(&shell, "home-max-width").0;
        let bounds = layout["home-content"];
        let stats = layout["home-cinema-summary"];
        let recommendations = layout["home-recommendations"];
        assert_eq!(bounds.width, content_width);
        assert_eq!(bounds.center_x(), window_width / 2.);
        assert_eq!(stats.width, bounds.width);
        assert_eq!(recommendations.width, bounds.width);
        assert!(stats.y + stats.height <= recommendations.y);
        assert!(recommendations.y + recommendations.height <= window_height);
    }
}

#[test]
#[ignore = "generate and inspect offscreen visual artifacts explicitly; native editor/player excluded"]
fn render_visual_fixtures() {
    let root = tempfile::tempdir().unwrap();
    let settings = tempfile::tempdir().unwrap();
    let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
    let mut shell = Shell::with_demo(true);
    shell.tags = [
        "Лунный берег",
        "Очень длинное название тега для проверки",
        "Лес",
        "Повторяющийся сон",
        "Море",
    ]
    .into_iter()
    .map(|name| Tag {
        id: TagId::new(),
        name: name.into(),
        key: crate::domain::model::name_key(name),
        color: None,
    })
    .collect();
    shell.demo = false;
    shell.cards.last_mut().unwrap().manifest.tags = shell.tags.iter().map(|tag| tag.id).collect();
    shell.cards.last_mut().unwrap().manifest.title = Some("Очень длинное название сна, которое занимает больше двух строк и должно аккуратно обрезаться".into());
    shell.loader.state = LoadState::Ready(session);
    shell.nav.page = Page::List;
    for (width, height) in [(900., 640.), (1280., 850.), (1600., 1000.)] {
        resize(&mut shell, width, height);
        render(&shell, "list");
    }
    resize(&mut shell, 1280., 850.);
    let covered = shell.cards.last().unwrap().manifest.id;
    shell.covers.insert(
        covered,
        iced::widget::image::Handle::from_rgba(88, 220, [80, 60, 150, 255].repeat(88 * 220)),
    );
    for light in [false, true] {
        shell.light_theme = light;
        assert!(
            !render(&shell, if light { "tile-light" } else { "tile-dark" })
                .0
                .contains_key("tile-preview-fade")
        );
        shell
            .motion
            .entry(covered)
            .or_default()
            .target(1., 0., true);
        let hovered = render(
            &shell,
            if light {
                "tile-hover-light"
            } else {
                "tile-hover-dark"
            },
        );
        let shade = hovered.0["tile-cover-shade"];
        assert_eq!(
            shade.width,
            crate::ui::card_layout::CARD_WIDTH - 2. * tokens::CARD_COVER_INSET
        );
        assert!(!hovered.0.contains_key("tile-preview-fade"));
        shell.motion.remove(&covered);
    }
    shell.covers.remove(&covered);
    shell.light_theme = false;
    shell
        .motion
        .entry(covered)
        .or_default()
        .target(1., 0., true);
    let uncovered = render(&shell, "tile-hover-no-cover");
    let gradient = uncovered.0["tile-preview-fade"];
    assert_eq!(
        gradient.width,
        crate::ui::card_layout::CARD_WIDTH - 2. * tokens::CARD_COVER_INSET
    );
    assert_eq!(gradient.height, 92.);
    shell.motion.remove(&covered);
    shell.light_theme = false;
    resize(&mut shell, 900., 640.);
    shell.focus = Some(Focus::Search);
    render(&shell, "search-focus");
    shell.focus = None;
    shell.filters_open = true;
    shell.notes_section = NotesSection::Tags;
    let filters = render(&shell, "filters");
    let options_height = filters.0["filter-menu"].height;
    assert_eq!(options_height, filters.0["filter-tags"].height);
    let original_tag_count = shell.tags.len();
    shell.tags.extend((0..35).map(|index| {
        let name = format!("Фильтр {index:02}");
        Tag {
            id: TagId::new(),
            key: crate::domain::model::name_key(&name),
            name,
            color: None,
        }
    }));
    let filters = render(&shell, "filters-scroll");
    assert_eq!(options_height, filters.0["filter-tags"].height);
    assert!(
        filters.0["filter-tag-results"].height < filters.0["filter-tag-results-content"].height
    );
    shell.tags.truncate(original_tag_count);
    shell.filters_open = false;
    shell.grouped = true;
    render(&shell, "groups");
    shell.grouped = false;
    let id = shell.cards.last().unwrap().manifest.id;
    let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(id))));
    render(&shell, "card-view");
    let _ = shell.update(Message::CardTimestampHover(true));
    shell.card_timestamp_motion.tick(0.22);
    render(&shell, "card-created-hover");
    let _ = shell.update(Message::CardTimestampHover(false));
    shell.card_timestamp_motion.tick(0.22);
    shell.light_theme = true;
    render(&shell, "card-view-light");
    shell.light_theme = false;
    let title = shell.title.clone();
    shell.title = "Очень длинное название ".repeat(200);
    render(&shell, "card-view-long-title");
    shell.title = title;
    shell.card_section = 3;
    render(&shell, "card-view-details");
    shell.card_section = 0;
    shell.editing = true;
    render(&shell, "card-edit");
    let handle = iced::widget::image::Handle::from_rgba(32, 24, vec![90u8; 32 * 24 * 4]);
    for index in 0..20 {
        let id = MediaId::new();
        let video = index % 4 == 0;
        shell.media.items.push(crate::domain::model::Media {
            id,
            path: format!("media/{id}.{}", if video { "mp4" } else { "png" }),
            original_name: format!(
                "Вложение {index} с очень длинным именем.{}",
                if video { "mp4" } else { "png" }
            ),
            kind: if video {
                crate::domain::model::MediaKind::Video
            } else {
                crate::domain::model::MediaKind::Photo
            },
            width: 1600,
            height: 900,
            duration_ms: video.then_some(1000),
        });
        shell.media.posters.insert(id, handle.clone());
    }
    shell.media.cover = Some(shell.media.items[0].id);
    let edit = render(&shell, "card-edit-20-media");
    assert!(edit.0["format-toolbar"].height > 32.);
    let counter = edit.0["more-attachments"];
    assert!(counter.x + counter.width <= edit.0["card-panel"].x + edit.0["card-panel"].width);
    let selected = shell.media.items[1].id;
    let _ = shell.update(Message::ToggleAttachments);
    shell.cascade_ms = 400.;
    let _ = shell.update(Message::MediaSelect(selected));
    let _ = shell.update(Message::AttachmentLayout(true));
    let grid = render(&shell, "note-attachments-edit-grid");
    assert!(grid.0.contains_key("note-attachments-scroll"));
    assert!(!shell.native_visible());
    assert!(
        shell
            .accessible
            .borrow()
            .values()
            .any(|entry| { matches!(entry.action, Message::MediaOpen(id) if id == selected) })
    );
    let _ = shell.update(Message::AttachmentLayout(false));
    render(&shell, "note-attachments-edit-list");
    assert_eq!(shell.attachment_selection(), Some(selected));
    let _ = shell.update(Message::ToggleAttachments);
    shell.cascade_ms = 400.;

    shell.card_section = 3;
    let details = render(&shell, "card-edit-details");
    let date = details.0["property-date"];
    assert!(date.y + date.height < details.0["property-category"].y);
    shell.card_section = 1;
    let layout = render(&shell, "link-picker");
    let title = layout.0["links-title"];
    let directions = layout.0["link-directions"];
    assert!(title.x + title.width <= directions.x);
    assert!((title.center_y() - directions.center_y()).abs() < 1.);
    shell.card_section = 4;
    render(&shell, "card-tags");
    shell.card_section = 0;
    resize(&mut shell, 1280., 850.);
    render(&shell, "card-edit");
    render(&shell, "card-edit-20-media");
    shell.editing = false;
    render(&shell, "card-view");
    shell.light_theme = true;
    render(&shell, "card-view-light");
    shell.light_theme = false;
    shell.card_section = 1;
    shell.outgoing = shell.cards.iter().take(2).map(|c| c.manifest.id).collect();
    for id in &shell.outgoing {
        shell.covers.insert(*id, handle.clone());
    }
    render(&shell, "card-links");
    shell.card_section = 0;
    shell.note_editor = Some((None, Document::from_plain("Заметка")));
    let normal = render(&shell, "note-editor");
    shell.formatting[8] = Some(true);
    let table = render(&shell, "note-editor-table");
    assert_eq!(normal.0["note-document"], table.0["note-document"]);
    assert!(table.0["format-toolbar"].width <= table.0["note-document"].width);
    shell.formatting[8] = Some(false);
    shell.note_editor = None;
    shell.media.items[0].height = 2400;
    let card = render(&shell, "note-cover-header");
    assert!((card.0["note-cover-banner"].height - 255.).abs() < 1.);
    shell.media.items[0].height = 900;
    assert!((140. ..=198.).contains(&card.0["note-cover-banner"].width));
    let _ = shell.update(Message::ToggleAttachments);
    shell.cascade_ms = 400.;
    render(&shell, "note-attachments-view");
    let _ = shell.update(Message::ToggleAttachments);
    shell.cascade_ms = 400.;
    resize(&mut shell, 900., 640.);
    shell.viewer_media = Some(shell.media.items[1].id);
    shell.viewer_photo = Some(handle);
    shell.viewer_zoom = 1.;
    shell.viewer_path = Some(root.path().join("fixture.png"));
    shell.nav.dialog = Some(Dialog::Media);
    render(&shell, "photo-gallery");
    shell.viewer_zoom = 2.;
    render(&shell, "photo-gallery-zoom");
    shell.viewer_media = Some(shell.media.items[0].id);
    shell.viewer_path = None;
    shell.viewer_photo = None;
    render(&shell, "video-loading");
    shell.nav.dialog = None;
    shell.media.load(vec![], None);
    shell.nav.overlay = Some(Overlay::Settings);
    shell.nav.dialog = None;
    for (width, height) in [(900., 640.), (1280., 850.)] {
        resize(&mut shell, width, height);
        render(&shell, "settings");
        shell.light_theme = true;
        render(&shell, "settings-light");
        shell.light_theme = false;
    }
    resize(&mut shell, 900., 640.);
    shell.nav.dialog = Some(Dialog::Catalog);
    shell.catalog_tags = true;
    shell.focus = Some(Focus::CatalogName);
    let manager = render(&shell, "tag-manager");
    assert!(manager.0["catalog-editor"].center_y() < manager.0["catalog-entries"].y);
    shell.catalog_tags = false;
    shell.catalog_selection = Some(CatalogItem::Notes(CatalogEntry::Tab(shell.tabs[0].id)));
    shell.catalog_name.clone_from(&shell.tabs[0].name);
    let collections = render(&shell, "collection-manager");
    assert!(collections.0["catalog-editor"].center_y() < collections.0["catalog-entries"].y);
    shell.catalog_tags = true;
    shell.catalog_selection = None;
    shell.catalog_name.clear();
    let original_tag_count = shell.tags.len();
    shell.tags.extend((0..35).map(|index| {
        let name = format!("Тестовая запись {index:02}");
        Tag {
            id: TagId::new(),
            key: crate::domain::model::name_key(&name),
            name,
            color: None,
        }
    }));
    shell.catalog_name = "тестовая".into();
    let manager = render(&shell, "tag-manager-scroll");
    assert!(manager.0["catalog-entries"].height < manager.0["catalog-entries-content"].height);
    shell.catalog_name.clear();
    shell.tags.truncate(original_tag_count);
    shell.catalog_confirm = Some((CatalogItem::Notes(CatalogEntry::Tag(shell.tags[0].id)), 234));
    render(&shell, "tag-delete");
    shell.catalog_confirm = None;
    shell.nav.dialog = Some(Dialog::Trash);
    shell.trash = shell.cards[..2].to_vec();
    render(&shell, "trash");
    shell.trash_confirm = Some((id, TrashAction::Purge));
    render(&shell, "trash-purge");
    shell.trash_confirm = None;
    shell.error =
        "Проверка длинного сообщения о недоступном файле и повторном открытии библиотеки. "
            .repeat(40);
    shell.nav.dialog = Some(Dialog::Error);
    render(&shell, "long-error");
    let mut empty = Shell::with_demo(false);
    resize(&mut empty, 900., 640.);
    render(&empty, "unconfigured");
    empty.loader.state = shell.loader.state.clone();
    render(&empty, "empty-home");
    empty.nav.page = Page::List;
    render(&empty, "empty-list");
}

#[test]
#[ignore = "render the quick theme button and light card previews"]
fn render_light_theme_previews() {
    let mut shell = Shell::with_demo(true);
    resize(&mut shell, 1280., 960.);
    shell.nav.page = Page::List;
    let _ = shell.view();
    let id = iced::advanced::widget::Id::new("button:Theme:Включить светлую тему");
    let action = shell.accessible.borrow()[&id].action.clone();
    assert!(matches!(action, Message::ThemeRequested(true)));
    let _ = shell.update(action);
    assert!(shell.light_theme);

    let covered = shell.cards.last().unwrap().manifest.id;
    shell.covers.insert(
        covered,
        iced::widget::image::Handle::from_bytes(
            &include_bytes!("../../assets/cinema/backgrounds/orbit.png")[..],
        ),
    );
    shell
        .motion
        .entry(covered)
        .or_default()
        .target(1., 0., true);
    let notes = render(&shell, "quick-theme-notes-light");
    assert!(notes.0["quick-theme-button"].center_x() > shell.size.width / 2.);
    let width = crate::ui::card_layout::CARD_WIDTH;
    for surface in ["tile-cover-shade", "tile-empty-gradient"] {
        assert_eq!(
            notes.0[surface].width,
            width - 2. * tokens::CARD_COVER_INSET
        );
    }
    assert!(!notes.0.contains_key("tile-preview-fade"));

    shell.nav.page = Page::Cinema;
    render(&shell, "quick-theme-cinema-light");
    assert!(shell.targets().contains(&Focus::Theme));
    shell.focus = Some(Focus::Theme);
    let _ = shell.activate();
    assert!(!shell.light_theme);
}

#[test]
#[ignore = "render both collection manager tabs"]
fn render_collection_tabs() {
    let root = tempfile::tempdir().unwrap();
    let settings = tempfile::tempdir().unwrap();
    let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
    let mut shell = Shell::with_demo(true);
    resize(&mut shell, 1280., 850.);
    shell.loader.state = LoadState::Ready(session);
    shell.nav.overlay = Some(Overlay::Settings);
    render(&shell, "settings-with-collections");
    let _ = shell.update(Message::ManageCatalog(false));
    assert!(!shell.catalog_cinema);
    let notes = render(&shell, "collections-notes");

    let _ = shell.update(Message::CatalogCollection(true));
    assert!(shell.catalog_cinema);
    let layout = render(&shell, "collections-cinema");
    for bounds in [&notes, &layout] {
        assert!((bounds.0["catalog-tabs"].center_x() - shell.size.width / 2.).abs() < 1.);
    }
    assert!(layout.0["catalog-editor"].center_y() < layout.0["catalog-entries"].y);
    let _ = shell.update(Message::CatalogSelect(Some(CatalogItem::Cinema(0))));
    render(&shell, "collections-cinema-selected");
}

#[test]
fn rail_hover_expands_right_and_stops_at_rest() {
    use cinema::Action;
    let mut shell = Shell::with_demo(true);
    shell.nav.page = Page::Cinema;
    shell.size = iced::Size::new(900., 640.);
    shell.reduce = false;
    shell.system_reduce = false;
    let _ = shell.update(Message::Cinema(Action::Open(uuid::Uuid::from_u128(100))));
    let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
        crate::ui::fonts::FAMILY,
        iced::Pixels(16.),
    ));
    let mut tree = Tree::empty();
    let mut frame = |shell: &Shell, point: Option<iced::Point>| {
        let mut view = shell.view();
        tree.diff(view.as_widget());
        let node = view.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &Limits::new(iced::Size::ZERO, shell.size),
        );
        let mut bounds = Bounds::default();
        view.as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &renderer, &mut bounds);
        let button = bounds.0["cinema-rail-toggle"];
        let mut messages = vec![];
        if let Some(position) = point {
            view.as_widget_mut().update(
                &mut tree,
                &iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }),
                Layout::new(&node),
                iced::mouse::Cursor::Available(position),
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut iced::advanced::Shell::new(&mut messages),
                &iced::Rectangle::with_size(shell.size),
            );
        }
        let hover = messages
            .into_iter()
            .filter_map(|m| match m {
                Message::Cinema(Action::HoverRail(v)) => Some(v),
                _ => None,
            })
            .collect::<Vec<_>>();
        (button, hover)
    };
    for _ in 0..2 {
        let compact = frame(&shell, None).0;
        assert_eq!(compact.width, 32.);
        let cursor = compact.center();
        assert_eq!(frame(&shell, Some(cursor)).1, [true]);
        let _ = shell.update(Message::Cinema(Action::HoverRail(true)));
        for _ in 0..16 {
            shell.cinema.tick(0.02);
            let (rect, events) = frame(&shell, Some(cursor));
            assert_eq!(rect.x, compact.x);
            assert!(rect.contains(cursor) && events.is_empty());
        }
        let expanded = frame(&shell, Some(cursor)).0;
        assert!(expanded.width > compact.width + 90.);
        assert!(!shell.cinema.animating());
        let outside = iced::Point::new(compact.x - 3., cursor.y);
        assert_eq!(frame(&shell, Some(outside)).1, [false]);
        let _ = shell.update(Message::Cinema(Action::HoverRail(false)));
        shell.cinema.tick(0.3);
        assert_eq!(frame(&shell, Some(outside)), (compact, vec![]));
        assert!(!shell.cinema.animating());
        let _ = shell.update(Message::Cinema(Action::ToggleRail));
        shell.cinema.tick(0.3);
    }
}

#[test]
#[ignore = "render cinema layouts explicitly"]
fn render_cinema_fixtures() {
    use cinema::Action;
    let mut shell = Shell::with_demo(true);
    resize(&mut shell, 1280., 850.);
    let _ = shell.update(Message::Navigate(Intent::Page(Page::Cinema)));
    let _ = shell.update(Message::Cinema(Action::ToggleFilters));
    render(&shell, "cinema-list");
    for a in [
        Action::Section(cinema::FilterSection::Announcements),
        Action::Year(Some(2025)),
        Action::Announcement(1, Some(true)),
        Action::Announcement(0, Some(false)),
    ] {
        let _ = shell.update(Message::Cinema(a));
    }
    render(&shell, "cinema-announced-projects");
    let _ = shell.update(Message::Cinema(Action::ResetFilters));
    let _ = shell.update(Message::Cinema(Action::Open(uuid::Uuid::from_u128(100))));
    render(&shell, "cinema-view");
    let _ = shell.update(Message::Cinema(Action::Edit));
    shell.cinema.tick(1.);
    render(&shell, "cinema-edit");
}

#[test]
#[ignore = "render the status picker with and without replay"]
fn render_view_status_menu() {
    use cinema::Action;
    for (id, light, name) in [
        (105, false, "view-status-full"),
        (100, true, "view-status-short"),
    ] {
        let mut shell = Shell::with_demo(true);
        resize(&mut shell, 900., 640.);
        shell.nav.page = Page::Cinema;
        shell.light_theme = light;
        shell.reduce = light;
        shell.system_reduce = false;
        let _ = shell.update(Message::Cinema(Action::Open(uuid::Uuid::from_u128(id))));
        let layout = render(&shell, name).0;
        let score = layout["cover-score"];
        let cover = layout["cinema-cover-art"];
        let announcement = layout["cover-announcement"];
        assert_eq!(score.x, announcement.x);
        assert_eq!(announcement.y - score.y - score.height, 6.);
        assert_eq!((score.x - cover.x, score.y - cover.y), (5., 5.));
    }
}

#[test]
#[ignore = "render the cinema filter with multiple statuses excluded"]
fn render_cinema_status_exclusions() {
    use crate::storage::cinema::{PLANNED, WATCHING};
    use cinema::Action;

    let mut shell = Shell::with_demo(true);
    let _ = shell.update(Message::Navigate(Intent::Page(Page::Cinema)));
    let _ = shell.update(Message::Cinema(Action::ToggleFilters));
    let _ = shell.update(Message::Cinema(Action::Section(
        cinema::FilterSection::Status,
    )));
    let _ = shell.update(Message::Cinema(Action::StatusExclusion(true)));
    let _ = shell.update(Message::Cinema(Action::Filter(Some(WATCHING))));
    let _ = shell.update(Message::Cinema(Action::Filter(Some(PLANNED))));
    let _ = shell.update(Message::Cinema(Action::WholeSeries(true)));
    for (width, height) in [(900., 640.), (1280., 850.)] {
        resize(&mut shell, width, height);
        let layout = render(&shell, "cinema-filter-two-columns");
        let panel = layout.0["search-filter-panel"];
        let options = layout.0["cinema-filter-options"];
        let statuses = layout.0["cinema-filter-statuses"];
        assert!((options.x - panel.x - 16.).abs() < 0.1);
        assert!((panel.x + panel.width - statuses.x - statuses.width - 16.).abs() < 0.1);
        assert!((statuses.x - options.x - options.width - 10.).abs() < 0.1);
        assert!((options.y - statuses.y).abs() < 0.1);
        assert!((options.height - statuses.height).abs() < 0.1);
        assert!(statuses.width > options.width);
        assert!(statuses.x + statuses.width < width);
        let mode = layout.0["status-selection-mode"];
        assert_eq!((mode.width, mode.height), (88., 41.));
        let toggle = layout.0["cinema-whole-series"];
        assert!(toggle.y >= statuses.y && toggle.y + toggle.height <= statuses.y + statuses.height);
        let first = layout.0["cinema-status-0"];
        let last = layout.0["cinema-status-5"];
        assert!(first.y >= statuses.y && last.y + last.height <= statuses.y + statuses.height);
        assert_eq!(first.height, last.height);
        assert!(last.height >= 28.);
    }
    for (key, state) in [
        ("cinema-mode-true".to_string(), "выбрано"),
        (format!("cinema-status-{WATCHING}"), "исключено"),
    ] {
        let id = iced::advanced::widget::Id::from(key);
        assert!(shell.accessible.borrow()[&id].control.label.contains(state));
    }
    let id = iced::advanced::widget::Id::new("cinema-whole-series");
    assert!(matches!(
        shell.accessible.borrow()[&id].action,
        Message::Cinema(Action::WholeSeries(false))
    ));
    shell.light_theme = true;
    render(&shell, "cinema-exclude-light");
    shell.light_theme = false;
    let _ = shell.update(Message::Cinema(Action::ToggleFilters));
    render(&shell, "cinema-exclude-chips");
    let _ = shell.update(Message::Cinema(Action::ToggleFilters));
    let _ = shell.update(Message::Cinema(Action::StatusExclusion(false)));
    let _ = shell.update(Message::Cinema(Action::Filter(Some(PLANNED))));
    render(&shell, "cinema-filter-show");
    for (section, name, actions) in [
        (
            cinema::FilterSection::Announcements,
            "cinema-announcements",
            vec![
                Action::Announcement(0, Some(true)),
                Action::Announcement(1, Some(false)),
            ],
        ),
        (
            cinema::FilterSection::Rating,
            "cinema-rating",
            vec![
                Action::FilterFavorite(true),
                Action::FilterCover(Some(false)),
                Action::RatingOperator(cinema::RatingOperator::GreaterOrEqual),
                Action::RatingQuery("8,5".into()),
            ],
        ),
        (
            cinema::FilterSection::Rating,
            "cinema-rating-invalid",
            vec![Action::RatingQuery("12".into())],
        ),
    ] {
        let _ = shell.update(Message::Cinema(Action::Section(section)));
        for action in actions {
            let _ = shell.update(Message::Cinema(action));
        }
        for (w, h) in [(900., 640.), (1280., 850.)] {
            resize(&mut shell, w, h);
            let layout = render(&shell, name);
            if section == cinema::FilterSection::Rating {
                let panel = layout.0["cinema-filter-statuses"];
                for id in [
                    "cinema-cover-auto",
                    "cinema-cover-present",
                    "cinema-cover-missing",
                ] {
                    let control = layout.0[id];
                    assert!(
                        control.x >= panel.x && control.x + control.width <= panel.x + panel.width
                    );
                    assert!(
                        control.y >= panel.y
                            && control.y + control.height <= panel.y + panel.height
                    );
                }
            }
            assert_eq!(
                layout.0["cinema-filter-options"].height,
                layout.0["cinema-filter-statuses"].height
            );
        }
    }
    let _ = shell.update(Message::Cinema(Action::RatingQuery(String::new())));
    let _ = shell.update(Message::Cinema(Action::FilterCover(Some(true))));
    shell.light_theme = true;
    resize(&mut shell, 900., 640.);
    render(&shell, "cinema-cover-light");
    let id = iced::advanced::widget::Id::new("cinema-cover-present");
    assert!(
        shell.accessible.borrow()[&id]
            .control
            .label
            .contains("выбрано")
    );
}

#[test]
#[ignore = "render and copy both read-only fields in a cinema card"]
fn render_cinema_selectable_text() {
    use cinema::{Action, ViewText};
    use iced::widget::text_editor;
    let mut shell = Shell::with_demo(true);
    let _ = shell.update(Message::Navigate(Intent::Page(Page::Cinema)));
    let _ = shell.update(Message::Cinema(Action::Open(uuid::Uuid::from_u128(100))));
    for (field, name) in [
        (ViewText::Title, "cinema-selected-title"),
        (ViewText::Description, "cinema-selected-description"),
    ] {
        let _ = shell.update(Message::Cinema(Action::SelectText(
            field,
            text_editor::Action::SelectAll,
        )));
        let _ = shell.update(Message::Cinema(Action::SelectText(
            field,
            text_editor::Action::Edit(text_editor::Edit::Insert('!')),
        )));
        render(&shell, name);
    }
}

#[test]
#[ignore = "render the shared photo viewer for a cover and the downloaded badge"]
fn render_cinema_cover_and_archive() {
    use cinema::Action;
    let mut shell = Shell::with_demo(true);
    resize(&mut shell, 1280., 850.);
    shell.nav.page = Page::Cinema;
    let _ = shell.update(Message::Cinema(Action::Open(uuid::Uuid::from_u128(100))));
    let _ = shell.update(Message::Cinema(Action::Downloaded(true)));
    let _ = shell.update(Message::Cinema(Action::Close));
    let list = render(&shell, "cinema-downloaded");
    assert!(list.0.contains_key("cinema-downloaded"));

    let _ = shell.update(Message::Cinema(Action::Open(uuid::Uuid::from_u128(100))));
    let _ = shell.update(Message::Cinema(Action::Cover));
    let viewer = render(&shell, "cinema-cover-viewer");
    assert!(viewer.0.contains_key("photo-content"));
}

#[test]
#[ignore = "render cinema hover with and without a description"]
fn render_cinema_hover() {
    use cinema::Action;
    let mut shell = Shell::with_demo(true);
    resize(&mut shell, 1280., 850.);
    shell.nav.page = Page::Cinema;
    let [with_description, without_description] = [100, 101].map(uuid::Uuid::from_u128);
    let start = std::time::Instant::now();
    let _ = shell.update(Message::Cinema(Action::Hover(with_description, true)));
    let _ = shell.update(Message::Tick(start));
    let _ = shell.update(Message::Tick(start + std::time::Duration::from_millis(350)));
    let preview = render(&shell, "cinema-hover-description");
    assert!(preview.0.contains_key("cinema-tile-preview"));
    assert!(!preview.0.contains_key("tile-preview-fade"));

    let _ = shell.update(Message::Cinema(Action::Hover(without_description, true)));
    let _ = shell.update(Message::Tick(start + std::time::Duration::from_millis(351)));
    let _ = shell.update(Message::Tick(start + std::time::Duration::from_millis(700)));
    let preview = render(&shell, "cinema-hover-no-description");
    assert!(!preview.0.contains_key("cinema-tile-preview"));
}

#[test]
#[ignore = "render cinema date fields and picker"]
fn render_cinema_dates() {
    use crate::storage::cinema::ProjectStyle;
    use cinema::{Action, ReleaseDate};
    let mut shell = Shell::with_demo(true);
    resize(&mut shell, 1280., 850.);
    shell.nav.page = Page::Cinema;
    let _ = shell.update(Message::Cinema(Action::New));
    let _ = shell.update(Message::Cinema(Action::FilmWatched(true)));
    render(&shell, "cinema-new-film");
    let _ = shell.update(Message::Cinema(Action::Film(false)));
    let _ = shell.update(Message::Cinema(Action::Style(ProjectStyle::Animation)));
    let start = std::time::Instant::now();
    let _ = shell.update(Message::Tick(start));
    let _ = shell.update(Message::Tick(start + std::time::Duration::from_millis(75)));
    render(&shell, "cinema-format-transition");
    let _ = shell.update(Message::Tick(start + std::time::Duration::from_millis(300)));
    let _ = shell.update(Message::Cinema(Action::Field(
        cinema::Field::Name,
        "Дальний берег".into(),
    )));
    let _ = shell.update(Message::Cinema(Action::Field(
        cinema::Field::Episodes,
        "12".into(),
    )));
    let _ = shell.update(Message::Cinema(Action::Field(
        cinema::Field::Seen,
        "10".into(),
    )));
    render(&shell, "cinema-new-series");
    let _ = shell.update(Message::Cinema(Action::Calendar(ReleaseDate::End)));
    render(&shell, "cinema-date-picker");
    let _ = shell.update(Message::Cinema(Action::Close));
    resize(&mut shell, 900., 640.);
    render(&shell, "cinema-new-series-compact");
}

#[test]
#[ignore = "render the migration confirmation"]
fn render_migration_confirmation() {
    let mut shell = Shell::with_demo(false);
    resize(&mut shell, 1280., 850.);
    shell.migration = Some(crate::storage::library::MigrationRequired {
        path: "/Users/demo/Documents/Библиотека DreamList".into(),
        id: crate::domain::ids::LibraryId::new(),
    });
    for (width, height, light) in [(1280., 850., false), (900., 640., true)] {
        resize(&mut shell, width, height);
        shell.light_theme = light;
        for (choice, name) in [
            (UpgradeChoice::Here, "migration-confirmation"),
            (UpgradeChoice::Copy, "migration-new"),
            (UpgradeChoice::Other, "migration-other"),
        ] {
            let _ = shell.update(Message::SelectUpgrade(choice));
            assert_eq!(shell.upgrade_choice, choice);
            let bounds = render(&shell, name).0;
            let panel = bounds["upgrade-panel"];
            let options = bounds["upgrade-options"];
            let footer = bounds["upgrade-footer"];
            assert_eq!(panel.width, 508.);
            assert!(panel.y >= 0. && panel.y + panel.height <= height);
            assert_eq!(options.width, 464.);
            assert_eq!(options.height, 198.);
            assert!(options.y + options.height <= footer.y);
            assert_eq!(
                bounds.contains_key("upgrade-steps"),
                choice == UpgradeChoice::Here
            );
            assert_eq!(
                bounds.contains_key("upgrade-warning"),
                choice == UpgradeChoice::Here
            );
            if choice == UpgradeChoice::Here {
                let steps = bounds["upgrade-steps"];
                let warning = bounds["upgrade-warning"];
                assert_eq!(steps.y + steps.height + 16., options.y);
                assert_eq!(options.y + options.height + 16., warning.y);
                assert!(warning.y + warning.height <= footer.y);
            }
            let controls = shell.accessible.borrow();
            assert_eq!(
                controls
                    .values()
                    .filter(|c| matches!(c.action, Message::SelectUpgrade(_)))
                    .count(),
                3
            );
            assert_eq!(
                controls
                    .values()
                    .filter(|c| matches!(c.action, Message::ContinueUpgrade))
                    .count(),
                1
            );
        }
    }
}

#[test]
#[ignore = "compare episode duration controls with and without a known season length"]
fn render_cinema_episode_durations() {
    use cinema::{Action, Field};
    let mut shell = Shell::with_demo(true);
    resize(&mut shell, 900., 640.);
    shell.nav.page = Page::Cinema;
    for action in [
        Action::Open(uuid::Uuid::from_u128(100)),
        Action::Edit,
        Action::Film(false),
        Action::Field(Field::Seen, "1".into()),
        Action::Field(Field::Minutes, "24".into()),
    ] {
        let _ = shell.update(Message::Cinema(action));
    }
    shell.cinema.tick(1.); // Measure the settled editor, after the mode switch.
    for (total, name) in [("24", "cinema-known-total"), ("", "cinema-unknown-total")] {
        let _ = shell.update(Message::Cinema(Action::DetailRatings(false)));
        let _ = shell.update(Message::Cinema(Action::Field(
            Field::Episodes,
            total.into(),
        )));
        let _ = shell.update(Message::Cinema(Action::ExtraSettings));
        let layout = render(&shell, name);
        assert_eq!(
            layout.0.contains_key("extra-episode-lengths"),
            !total.is_empty()
        );
    }
}

#[test]
#[ignore = "render cinema editor alternatives"]
fn render_cinema_editor_options() {
    use cinema::Action;
    let mut shell = Shell::with_demo(true);
    resize(&mut shell, 1280., 850.);
    shell.nav.page = Page::Cinema;
    let _ = shell.update(Message::Cinema(Action::Open(uuid::Uuid::from_u128(100))));
    render(&shell, "cinema-view-aligned");
    let _ = shell.update(Message::Cinema(Action::Edit));
    shell.reduce = true;
    render(&shell, "cinema-edit-footer");
    shell.light_theme = true;
    render(&shell, "cinema-edit-light");
    render(&shell, "cinema-edit-add-cover");
    shell.light_theme = false;
    shell.cinema.header_save_preview = true;
    render(&shell, "cinema-edit-header");
    let _ = shell.update(Message::Cinema(Action::Field(
        cinema::Field::Name,
        "Изменённый тайтл".into(),
    )));
    let _ = shell.update(Message::Cinema(Action::Close));
    render(&shell, "cinema-unsaved");
}

#[test]
#[ignore = "render attachment quality comparisons on demo data"]
fn render_media_quality_flow() {
    use crate::domain::model::{Media, MediaKind};
    use crate::storage::media_quality::{Candidate, Decision, Encoded, Mode};

    let mut shell = Shell::with_demo(true);
    resize(&mut shell, 900., 640.);
    shell.nav.page = Page::List;
    let fixtures = [
        (
            "Орбита.jpg",
            4800,
            3200,
            14_200_000,
            1_100_000,
            include_bytes!("../../assets/cinema/backgrounds/orbit.png").as_slice(),
        ),
        (
            "Закат.jpg",
            4000,
            3000,
            8_400_000,
            1_000_000,
            include_bytes!("../../assets/cinema/backgrounds/tide.png").as_slice(),
        ),
        (
            "Город.png",
            3200,
            2400,
            6_800_000,
            900_000,
            include_bytes!("../../assets/cinema/backgrounds/city.png").as_slice(),
        ),
        (
            "Сигнал.jpg",
            3600,
            2400,
            5_100_000,
            800_000,
            include_bytes!("../../assets/cinema/backgrounds/ether.png").as_slice(),
        ),
    ];
    for (name, width, height, before, after, image) in fixtures {
        let id = MediaId::new();
        let media = Media {
            id,
            path: format!("media/{id}.jpg"),
            original_name: name.into(),
            kind: MediaKind::Photo,
            width,
            height,
            duration_ms: None,
        };
        let preview = iced::widget::image::Handle::from_bytes(image.to_vec());
        let encoded = Encoded {
            bytes: vec![0; after],
            width: 2560,
            height: (height * 2560 + width / 2) / width,
            source_size: (width, height),
            preview: None,
        };
        let candidate = Candidate::from_encoded(
            None,
            media.clone(),
            "fixture".into(),
            before,
            encoded,
            Some(preview.clone()),
        );
        shell.media.items.push(media);
        shell.media.posters.insert(id, preview);
        shell.media.quality.insert(
            id,
            Decision {
                hash: "fixture".into(),
                mode: Mode::Compact,
            },
        );
        shell.media.candidates.push(candidate);
    }
    shell.nav.overlay = Some(Overlay::NewCard);
    shell.editing = true;
    shell.title = "Орбита над станцией".into();
    shell.card_section = 2;
    let first = shell.media.items[0].id;
    let second = shell.media.items[1].id;
    let _ = shell.update(Message::Quality(quality::Action::Shield(first)));
    let _ = shell.update(Message::Quality(quality::Action::Shield(second)));
    assert_eq!(shell.media.quality[&first].mode, Mode::Original);
    render(&shell, "quality-shield");
    let _ = shell.update(Message::AttachmentLayout(false));
    render(&shell, "quality-shield-list");
    let _ = shell.update(Message::AttachmentLayout(true));

    let _ = shell.update(Message::Quality(quality::Action::Shield(first)));
    let _ = shell.update(Message::Quality(quality::Action::Shield(second)));
    shell.media.quality_reviewed.clear();
    shell.quality.upload_notice = true;
    render(&shell, "quality-import-toast");
    let _ = shell.update(Message::Quality(quality::Action::ConfigureImport));
    assert_eq!(shell.nav.dialog, Some(Dialog::QualityReview));
    assert_eq!(shell.quality.summary(), "Настроено 0 из 4 · 0 без потерь");
    let _ = shell.update(Message::Quality(quality::Action::Choose(Mode::Original)));
    assert_eq!(shell.quality.summary(), "Настроено 1 из 4 · 1 без потерь");
    render(&shell, "quality-review");

    shell.editing = false;
    shell.card_section = 0;
    shell.nav.overlay = None;
    shell.nav.dialog = None;
    shell.show_quality_forecast();
    shell.quality.files = shell.media.candidates[..3].to_vec();
    render(&shell, "quality-startup-forecast");
    shell.light_theme = true;
    render(&shell, "quality-forecast-light");
    shell.light_theme = false;

    let _ = shell.update(Message::Quality(quality::Action::ConfigureRun));
    assert_eq!(shell.quality.mode_for(first), Mode::Compact);
    assert_eq!(shell.quality.summary(), "Настроено 0 из 3 · 0 без потерь");
    let _ = shell.update(Message::Quality(quality::Action::Choose(Mode::Original)));
    assert_eq!(shell.quality.mode_for(first), Mode::Original);
    assert_eq!(shell.quality.mode_for(second), Mode::Compact);
    assert_eq!(shell.quality.summary(), "Настроено 1 из 3 · 1 без потерь");

    for mut candidate in shell.media.candidates.iter().take(3).cloned() {
        candidate.media.id = MediaId::new();
        shell.quality.files.push(candidate);
    }
    shell.light_theme = true;
    shell.quality.files[0].media.original_name =
        "Длинное название изображения с далёкой орбиты и кольцами Сатурна.png".into();
    render(&shell, "quality-review-light");
    shell.light_theme = false;
    let bounds = render(&shell, "quality-scrollbar-gap").0;
    let rail = bounds["attachment-quality-rail"];
    let thumbs = bounds["attachment-quality-rail-content"];
    assert!(thumbs.height > rail.height);
    assert_eq!(rail.width - thumbs.width, 12.0);
}

#[test]
fn scrolling_across_row_boundaries_does_not_restart_visible_animations() {
    use iced::window::RedrawRequest::Wait;
    let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
        crate::ui::fonts::FAMILY,
        iced::Pixels(16.),
    ));
    let mut tree = Tree::empty();
    let now = Instant::now();
    let mut frame = |scroll, ms| {
        let rows = crate::ui::virtual_rows::visible(6, 0., scroll, 175., 100.);
        let mut column = iced::widget::column![];
        for i in rows.start..rows.end {
            let photo = motion(
                MotionFx::Photo(i.to_string()),
                iced::widget::Space::new().width(100).height(90),
            );
            column = column.push(container(motion(MotionFx::Item(i), photo)).height(100));
        }
        let mut grid: Element<'_, ()> = rows.column(column, 0.);
        tree.diff(grid.as_widget());
        let node = grid.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &Limits::new(Size::ZERO, Size::new(100., f32::INFINITY)),
        );
        assert_eq!(node.size().height, 600.);
        let mut messages = vec![];
        let mut shell = iced::advanced::Shell::new(&mut messages);
        grid.as_widget_mut().update(
            &mut tree,
            &iced::Event::Window(iced::window::Event::RedrawRequested(
                now + std::time::Duration::from_millis(ms),
            )),
            Layout::new(&node),
            iced::mouse::Cursor::Unavailable,
            &renderer,
            &mut iced::advanced::clipboard::Null,
            &mut shell,
            &iced::Rectangle {
                x: 0.,
                y: scroll,
                width: 100.,
                height: 175.,
            },
        );
        shell.redraw_request()
    };
    assert_ne!(frame(425., 0), Wait);
    assert_eq!(frame(425., 500), Wait);
    for (step, y) in (0..425).rev().chain(1..=425).enumerate() {
        assert_eq!(frame(y as f32, 516 + step as u64 * 16), Wait, "scroll {y}");
    }
}

#[test]
fn motion_redraw_requests_stop_after_settling() {
    use iced::window::RedrawRequest::{At, NextFrame, Wait};
    use std::time::Duration;
    let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
        crate::ui::fonts::FAMILY,
        iced::Pixels(16.),
    ));
    let bounds = iced::Rectangle::with_size(Size::new(100., 100.));
    let now = Instant::now();
    let at = |ms| now + Duration::from_millis(ms);
    let mut tree = Tree::empty();
    let viewport = std::cell::Cell::new(bounds);
    let mut frame = |effect, ms, reduce| {
        let mut el: Element<'_, ()> = crate::ui::effects::scoped(reduce, || {
            motion(effect, iced::widget::Space::new().width(100).height(100))
        });
        tree.diff(el.as_widget());
        let node = el.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &Limits::new(Size::ZERO, bounds.size()),
        );
        let mut messages = vec![];
        let mut shell = iced::advanced::Shell::new(&mut messages);
        el.as_widget_mut().update(
            &mut tree,
            &iced::Event::Window(iced::window::Event::RedrawRequested(at(ms))),
            Layout::new(&node),
            iced::mouse::Cursor::Available(bounds.center()),
            &renderer,
            &mut iced::advanced::clipboard::Null,
            &mut shell,
            &viewport.get(),
        );
        shell.redraw_request()
    };
    assert_eq!(frame(MotionFx::Panel, 0, false), NextFrame);
    assert_eq!(frame(MotionFx::Panel, 350, false), Wait);
    assert_eq!(frame(MotionFx::Episode(1, true, false), 360, false), Wait);
    assert_eq!(
        frame(MotionFx::Episode(1, true, true), 370, false),
        NextFrame
    );
    assert_eq!(frame(MotionFx::Episode(2, true, false), 380, false), Wait);
    viewport.set(iced::Rectangle { y: 150., ..bounds });
    assert_eq!(frame(MotionFx::Episode(2, true, true), 390, false), Wait);
    viewport.set(bounds);
    assert_eq!(frame(MotionFx::Episode(2, true, true), 395, false), Wait);
    assert_eq!(frame(MotionFx::Slide("a".into()), 400, false), Wait);
    assert_eq!(frame(MotionFx::Slide("a".into()), 700, false), Wait);
    assert_eq!(frame(MotionFx::Slide("b".into()), 750, true), Wait);
    assert_eq!(
        frame(MotionFx::Notice(at(5000), "a".into()), 1000, false),
        NextFrame
    );
    assert_eq!(
        frame(MotionFx::Notice(at(5000), "a".into()), 1400, false),
        At(at(4831))
    );
    assert_eq!(
        frame(MotionFx::Notice(at(5000), "a".into()), 4831, false),
        NextFrame
    );
    assert_eq!(
        frame(MotionFx::Notice(at(8800), "b".into()), 4900, false),
        NextFrame
    );
    assert_eq!(
        frame(MotionFx::Notice(at(8800), "b".into()), 5300, false),
        At(at(8631))
    );
    assert_eq!(
        frame(MotionFx::Notice(at(8800), "b".into()), 8800, false),
        Wait
    );
    let last = || MotionFx::WizardRow(Some(at(9000)), Some(4));
    assert_eq!(frame(last(), 9000, false), At(at(9096)));
    assert_eq!(frame(last(), 9096, false), NextFrame);
    assert_eq!(frame(last(), 9200, true), Wait);
    assert_eq!(frame(last(), 9399, false), NextFrame);
    assert_eq!(frame(last(), 9400, false), Wait);
    assert_eq!(frame(last(), 9800, false), Wait);
    let color = iced::Color::WHITE;
    assert_eq!(frame(MotionFx::Spinner, 9800, false), NextFrame);
    assert_eq!(frame(MotionFx::Spinner, 9810, true), Wait);
    assert_eq!(frame(MotionFx::Waiting(color), 9900, false), At(at(10050)));
    assert_eq!(frame(MotionFx::Waiting(color), 10050, false), NextFrame);
    assert_eq!(frame(MotionFx::Waiting(color), 10055, true), Wait);
    let fill = |p| MotionFx::Fill(p, color);
    assert_eq!(frame(fill(0.5), 10100, false), NextFrame);
    assert_eq!(frame(fill(0.5), 10349, false), NextFrame);
    assert_eq!(frame(fill(0.5), 10350, false), Wait);
    assert_eq!(frame(fill(0.7), 10400, false), NextFrame);
    assert_eq!(frame(fill(0.9), 10480, false), NextFrame);
    assert_eq!(frame(fill(0.9), 10730, false), Wait);
    assert_eq!(frame(fill(1.), 10750, true), Wait);
    let ring = || MotionFx::Ring(0.7, color, color);
    assert_eq!(frame(ring(), 10800, false), NextFrame);
    assert_eq!(frame(ring(), 11050, false), Wait);
    let stamp = || MotionFx::Stamp(at(11050), color);
    assert_eq!(frame(stamp(), 11060, false), NextFrame);
    assert_eq!(frame(stamp(), 11070, true), Wait);
    assert_eq!(frame(stamp(), 11521, false), Wait);
    let exit = || MotionFx::StampExit(at(11050));
    assert_eq!(frame(exit(), 11522, false), At(at(12130)));
    assert_eq!(frame(exit(), 12130, false), NextFrame);
    assert_eq!(frame(exit(), 12131, true), Wait);
    assert_eq!(frame(exit(), 12371, false), Wait);
    let toast = || MotionFx::Toast("quality");
    assert_eq!(frame(toast(), 11100, false), NextFrame);
    assert_eq!(frame(toast(), 11335, false), Wait);
    let tab = |i| MotionFx::Switch(i, format!("tab-{i}"));
    // A newly mounted switch must not inherit the preceding toast's key.
    assert_eq!(frame(tab(0), 11350, false), Wait);
    assert_eq!(frame(tab(1), 11400, false), NextFrame);
    assert_eq!(frame(tab(1), 11591, false), NextFrame);
    assert_eq!(frame(tab(1), 11592, false), Wait);
    assert_eq!(frame(tab(1), 11600, false), Wait);
    assert_eq!(frame(tab(0), 11610, false), NextFrame);
    assert_eq!(frame(tab(2), 11650, true), Wait);
    let photo = || MotionFx::Photo("cover".to_owned());
    assert_eq!(frame(photo(), 11700, false), NextFrame);
    assert_eq!(frame(photo(), 12019, false), NextFrame);
    assert_eq!(frame(photo(), 12020, false), Wait);
    assert_eq!(frame(photo(), 12040, false), Wait);
    let home = |loading| MotionFx::HomeValue {
        loading,
        order: 5,
        wide: false,
    };
    assert_eq!(frame(home(true), 12100, false), NextFrame);
    assert_eq!(frame(home(false), 12200, false), At(at(12315)));
    assert_eq!(frame(home(false), 12400, false), NextFrame);
    assert_eq!(frame(home(false), 12601, false), Wait);
    assert_eq!(frame(home(false), 12800, false), Wait);
    assert_eq!(frame(home(true), 12900, true), Wait);
    assert_eq!(frame(home(false), 13000, true), Wait);
    assert_eq!(frame(MotionFx::Waiting(color), 13100, false), At(at(13250)));
    assert_eq!(frame(MotionFx::Check(true), 13101, false), Wait);
    assert_eq!(frame(MotionFx::Item(2), 13200, false), At(at(13312)));
    assert_eq!(frame(MotionFx::Item(2), 13312, false), NextFrame);
    assert_eq!(frame(MotionFx::Item(2), 13582, false), Wait);
    let cascade = || MotionFx::FilterRow(Some(at(13600)), 90);
    assert_eq!(frame(cascade(), 13600, false), At(at(13690)));
    assert_eq!(frame(cascade(), 13690, false), NextFrame);
    assert_eq!(frame(cascade(), 13909, false), NextFrame);
    assert_eq!(frame(cascade(), 13910, false), Wait);
    assert_eq!(
        frame(MotionFx::FilterRow(Some(at(13920)), 0), 13920, true),
        Wait
    );
    assert_eq!(frame(MotionFx::TitleGhost, 13930, false), Wait);
    assert_eq!(
        frame(MotionFx::TitleShift(iced::Vector::ZERO, 0.5), 13930, false),
        Wait
    );
    let button: fn() -> MotionFx = || MotionFx::Press(true, Default::default());
    for effect in [
        button,
        || MotionFx::Hover,
        || MotionFx::Photo("scroll".into()),
    ] {
        viewport.set(bounds);
        assert_eq!(frame(effect(), 14000, false), NextFrame);
        assert_eq!(frame(effect(), 14020, false), NextFrame);
        viewport.set(iced::Rectangle { y: 150., ..bounds });
        assert_eq!(frame(effect(), 14040, false), Wait);
        viewport.set(bounds);
        let expected = if matches!(effect(), MotionFx::Photo(_)) {
            Wait
        } else {
            NextFrame
        };
        assert_eq!(frame(effect(), 14060, false), expected);
        assert_eq!(frame(effect(), 14500, false), Wait);
    }
    let live_ring = |progress| MotionFx::LiveRing(progress, color, color);
    assert_eq!(frame(live_ring(0.72), 14600, false), Wait);
    assert_eq!(frame(live_ring(0.8), 14610, false), NextFrame);
    assert_eq!(frame(live_ring(0.8), 14860, false), Wait);
    viewport.set(iced::Rectangle { y: 150., ..bounds });
    assert_eq!(frame(MotionFx::Toast("optimization"), 14900, false), Wait);
    assert_eq!(frame(MotionFx::Stamp(at(14900), color), 14930, false), Wait);
    assert_eq!(frame(MotionFx::StampExit(at(14900)), 14950, false), Wait);
    let mut out = Vec::<()>::new();
    let mut sh = iced::advanced::Shell::new(&mut out);
    let event = iced::Event::Window(iced::window::Event::RedrawRequested(now));
    crate::ui::effects::pace(&event, &mut sh);
    assert_eq!(sh.redraw_request(), Wait);
    sh.request_redraw();
    crate::ui::effects::pace(&event, &mut sh);
    assert_eq!(
        sh.redraw_request(),
        At(now + Duration::from_nanos(8_333_333))
    );
}

#[test]
#[ignore = "verify home loading placeholders in the on-screen layout"]
fn render_home_loading() {
    let root = tempfile::tempdir().unwrap();
    let settings = tempfile::tempdir().unwrap();
    let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
    let mut shell = Shell::with_demo(false);
    for (width, height) in [(900., 640.), (1280., 850.)] {
        resize(&mut shell, width, height);
        shell.loader.state = LoadState::Loading;
        let waiting = render(&shell, "home-loading").0;
        shell.loader.state = LoadState::Ready(session.clone());
        let ready = render(&shell, "home-loaded").0;
        for name in ["home-cinema-summary", "home-recommendations"] {
            assert_eq!(waiting[name], ready[name], "{name}");
        }
    }
}

#[test]
#[ignore = "inspect the trailing corners during section entry"]
fn render_card_cascade() {
    let mut shell = Shell::with_demo(true);
    resize(&mut shell, 900., 640.);
    shell.reduce = false;
    shell.system_reduce = false;
    shell.window_focused = true;
    shell.nav.overlay = Some(Overlay::NewCard);
    shell.editing = true;
    shell.card_section = 3;
    shell.cascade_ms = 79.;
    let entering = render(&shell, "card-properties-entering");
    shell.cascade_ms = 400.;
    let settled = render(&shell, "card-properties-settled");
    for id in ["property-date", "property-category"] {
        let rect = entering.0[id];
        assert_eq!(rect, settled.0[id]);
        let panel = entering.0["card-panel"];
        assert!(rect.x + rect.width + crate::ui::effects::CASCADE_SHIFT <= panel.x + panel.width);
    }
}

#[test]
#[ignore = "render an active replay with separate episode marks"]
fn render_active_replay() {
    use crate::storage::cinema::REWATCHING;
    use cinema::Action;
    let mut shell = Shell::with_demo(true);
    let id = uuid::Uuid::from_u128(105);
    let _ = shell.update(Message::Navigate(Intent::Page(Page::Cinema)));
    for action in [
        Action::Open(id),
        Action::Status(REWATCHING),
        Action::EpisodePanel(true),
        Action::ToggleEpisode(id, 2),
    ] {
        let _ = shell.update(Message::Cinema(action));
    }
    shell.activity_notice = None;
    shell.cinema.tick(1.);
    shell.light_theme = true;
    for (w, h) in [(900., 640.), (1280., 850.)] {
        resize(&mut shell, w, h);
        render(&shell, "cinema-rewatching");
    }
}

#[test]
#[ignore = "render responsive display modes"]
fn render_display_modes() {
    for (page, section) in [(Page::List, "notes"), (Page::Cinema, "cinema")] {
        let mut shell = Shell::with_demo(true);
        shell.reduce = true;
        if page == Page::List {
            for (card, art) in shell.cards.iter().rev().zip([
                &include_bytes!("../../assets/cinema/backgrounds/orbit.png")[..],
                &include_bytes!("../../assets/cinema/backgrounds/city.png")[..],
                &include_bytes!("../../assets/cinema/backgrounds/ether.png")[..],
            ]) {
                shell.covers.insert(
                    card.manifest.id,
                    iced::widget::image::Handle::from_bytes(art),
                );
            }
        }
        let _ = shell.update(Message::Navigate(Intent::Page(page)));
        for (width, height) in [(900., 640.), (1280., 850.)] {
            resize(&mut shell, width, height);
            shell.light_theme = width == 900.;
            for mode in [ViewMode::Compact, ViewMode::List] {
                let _ = shell.update(Message::ChangeView(page, mode));
                let bounds = render(&shell, &format!("display-{section}-{mode:?}")).0;
                let last = bounds["view-List"];
                assert_eq!(bounds.contains_key("list-sort"), mode == ViewMode::List);
                if let Some(sort) = bounds.get("list-sort") {
                    assert_eq!(sort.center_y(), last.center_y());
                    assert!(sort.x < 105.);
                }
                assert!(last.x + last.width <= width);
                assert_eq!(last.width, 39.);
                assert_eq!(last.height, 36.);
                assert_eq!(last.x - bounds["view-Cards"].x, 84.);
            }
            if width == 1280. {
                let _ = shell.update(if page == Page::List {
                    Message::Sort(SortBy::Title)
                } else {
                    Message::Cinema(cinema::Action::Sort(cinema::CinemaSort::Rating))
                });
                render(&shell, &format!("display-{section}-sorted"));
            }
        }
    }
}

#[test]
#[ignore = "render the anchored list sort menus"]
fn render_list_sort_popup() {
    for (page, section) in [(Page::List, "notes"), (Page::Cinema, "cinema")] {
        let mut shell = Shell::with_demo(true);
        shell.reduce = true;
        let _ = shell.update(Message::Navigate(Intent::Page(page)));
        let _ = shell.update(Message::ChangeView(page, ViewMode::List));
        let _ = shell.update(Message::QuickSort(QuickSort::Toggle));
        assert!(shell.sort_open);
        for (width, height) in [(900., 640.), (1280., 850.)] {
            resize(&mut shell, width, height);
            shell.light_theme = width == 900.;
            let layout = render(&shell, &format!("sort-popup-{section}"));
            assert!(layout.0.contains_key("list-sort"));
        }
    }
}

#[test]
fn grip_hover_reaches_tabs_and_closes_over_search() {
    let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
        crate::ui::fonts::FAMILY,
        iced::Pixels(16.),
    ));
    for page in [Page::List, Page::Cinema] {
        let mut app = Shell::with_demo(true);
        app.nav.page = page;
        app.reduce = true;
        resize(&mut app, 1280., 650.);
        let _ = app.update(if page == Page::List {
            Message::Scroll(220., 640.)
        } else {
            Message::Cinema(cinema::Action::ListScrolled(220., 184.))
        });
        let mut tree = Tree::empty();
        for (x, y, expected) in [
            (607., 60., true),
            (640., 68., true),
            (460., 92., true),
            (460., 155., false),
        ] {
            let mut messages = vec![];
            {
                let mut el = app.view();
                let w = el.as_widget_mut();
                tree.diff(&*w);
                let node = w.layout(&mut tree, &renderer, &Limits::new(Size::ZERO, app.size));
                let position = iced::Point::new(x, y);
                w.update(
                    &mut tree,
                    &iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }),
                    Layout::new(&node),
                    iced::mouse::Cursor::Available(position),
                    &renderer,
                    &mut iced::advanced::clipboard::Null,
                    &mut iced::advanced::Shell::new(&mut messages),
                    &iced::Rectangle::with_size(app.size),
                );
            }
            for message in messages {
                let _ = app.update(message);
            }
            assert_eq!(app.catalog_header.hovered, expected, "{page:?} at {x},{y}");
        }
    }
}

#[test]
#[ignore = "scroll long cinema checks and branch lists at minimum window size"]
fn render_cinema_sheet_scroll() {
    use crate::storage::cinema::{Cinema, Title};
    use cinema::{Action, atlas::Command as Atlas, journal::Command as Journal};

    let mut app = Shell::with_demo(true);
    app.nav.page = Page::Cinema;
    app.reduce = true;
    resize(&mut app, 900., 640.);
    let mut data = Cinema::default();
    for n in 1..=32 {
        let mut t = Title::new("Сериалы".into());
        t.film = false;
        t.name = format!("Между звёздами · Сезон {n}");
        t.upcoming = true;
        t.premiere = "2020-10-02".into();
        data.catalog.ids.push(t.id);
        data.titles.insert(t.id, t);
    }
    let first = data.catalog.ids[0];
    for n in 1..data.catalog.ids.len() {
        data.join(first, data.catalog.ids[n]);
    }
    let key = data.links().find(first).unwrap().0.id;
    app.cinema.replace_data(data);
    let check = |app: &Shell, name: &str, id: &'static str, shifted: &str| {
        let offset = Some((
            iced::widget::Id::new(id),
            iced::widget::operation::AbsoluteOffset {
                x: None,
                y: Some(100_000.),
            },
        ));
        let positions = render_with_scroll_offset(app, name, offset).0;
        let viewport = positions[id];
        let content = positions[shifted];
        assert!(
            viewport.height > 40. && viewport.y + viewport.height < app.size.height,
            "{name}: {viewport:?}"
        );
        assert!(
            content.y < viewport.y
                && (content.y + content.height - viewport.y - viewport.height).abs() < 1.,
            "{name}: {viewport:?} {content:?}"
        );
    };
    let _ = app.update(Message::Cinema(Action::Journal(Journal::Audit)));
    check(&app, "audit-bottom", "cinema-audit-rows", "audit-scrolled");
    let _ = app.update(Message::Cinema(Action::Journal(Journal::Close)));
    let atlas = |cmd| Message::Cinema(Action::Atlas(cmd));
    for cmd in [Atlas::Enter(first), Atlas::Configure(key)] {
        let _ = app.update(atlas(cmd));
    }
    check(
        &app,
        "branch-bottom",
        "atlas-settings-list",
        "settings-scrolled",
    );
    for _ in 0..14 {
        let _ = app.update(atlas(Atlas::Add));
    }
    check(
        &app,
        "branch-tabs-bottom",
        "atlas-tabs",
        "branches-scrolled",
    );
    app.light_theme = true;
    let _ = app.update(atlas(Atlas::Matrix(true)));
    check(
        &app,
        "matrix-bottom",
        "atlas-settings-list",
        "settings-scrolled",
    );
    let _ = app.update(atlas(Atlas::Chronologies));
    check(
        &app,
        "chapters-bottom",
        "atlas-settings-list",
        "settings-scrolled",
    );
}

#[test]
#[ignore = "render pinned catalog header and hover states"]
fn render_catalog_grip() {
    for light in [false, true] {
        for (page, section) in [(Page::List, "notes"), (Page::Cinema, "cinema")] {
            let mut shell = Shell::with_demo(true);
            shell.reduce = true;
            shell.light_theme = light;
            let section = if light {
                format!("{section}-light")
            } else {
                section.to_string()
            };
            shell.window_focused = true;
            let _ = shell.update(Message::Navigate(Intent::Page(page)));
            let _ = shell.update(Message::ChangeView(page, ViewMode::Cards));
            resize(&mut shell, 1280., 650.);
            let scroll = |y| {
                if page == Page::List {
                    Message::Scroll(y, 640.)
                } else {
                    Message::Cinema(cinema::Action::ListScrolled(y, 24.))
                }
            };
            let at_top = render(&shell, &format!("grip-{section}-top")).0;
            assert!(!at_top.contains_key("catalog-grip"));
            assert_eq!(at_top["catalog-exchange"].size(), Size::new(40., 40.));
            let _ = shell.update(scroll(220.));
            let up = "button:CatalogTop:Наверх";
            assert!(!at_top.contains_key(up));
            let offset = || {
                Some((
                    iced::widget::Id::new(if page == Page::List {
                        "list"
                    } else {
                        "cinema-list"
                    }),
                    iced::widget::operation::AbsoluteOffset {
                        x: None,
                        y: Some(220.),
                    },
                ))
            };
            let down =
                render_with_scroll_offset(&shell, &format!("grip-{section}-down"), offset()).0;
            assert!(down["search-filter-panel"].contains(down[up].center()));
            assert_eq!(down["catalog-grip"].center_x(), 640.);
            assert_eq!(down["catalog-grip"].center_y(), tokens::HEADER_HEIGHT);
            assert_eq!(down["catalog-grip"].size(), Size::new(34., 4.));
            assert_eq!(down["search-filter-panel"].y, tokens::HEADER_HEIGHT + 8.);
            let _ = shell.update(Message::CatalogHover(shell.nav.page, true));
            let hover =
                render_with_scroll_offset(&shell, &format!("grip-{section}-hover"), offset()).0;
            assert!(!hover.contains_key(up));
            assert_eq!(at_top["catalog-heading"].height, 40.);
            let heading = hover["catalog-heading"];
            assert_eq!(heading.y, tokens::HEADER_HEIGHT + 8.);
            assert_eq!(heading.height, 52.);
            assert_eq!(
                hover["search-filter-panel"].y - heading.y - heading.height,
                12.
            );
            assert_eq!(hover["catalog-grip"].size(), Size::new(50., 4.));
            let _ = shell.update(scroll(0.));
            assert!(
                !render(&shell, &format!("grip-{section}-back"))
                    .0
                    .contains_key("catalog-grip")
            );
        }
    }
}
#[test]
fn resizing_until_catalog_fits_restores_tabs_once() {
    let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
        crate::ui::fonts::FAMILY,
        iced::Pixels(16.),
    ));
    for page in [Page::List, Page::Cinema] {
        let mut shell = Shell::with_demo(true);
        shell.reduce = true;
        let _ = shell.update(Message::Navigate(Intent::Page(page)));
        let _ = shell.update(Message::ChangeView(page, ViewMode::List));
        let _ = shell.update(if page == Page::List {
            Message::Scroll(60., 480.)
        } else {
            Message::Cinema(cinema::Action::ListScrolled(60., 24.))
        });
        let mut tree = Tree::empty();
        for (height, expected) in [(640., 0), (950., 1), (950., 0)] {
            resize(&mut shell, 900., height);
            let mut messages = Vec::new();
            {
                let mut view = shell.view();
                tree.diff(view.as_widget());
                let node = view.as_widget_mut().layout(
                    &mut tree,
                    &renderer,
                    &Limits::new(Size::ZERO, shell.size),
                );
                view.as_widget_mut().update(
                    &mut tree,
                    &iced::Event::Window(iced::window::Event::RedrawRequested(Instant::now())),
                    Layout::new(&node),
                    iced::mouse::Cursor::Unavailable,
                    &renderer,
                    &mut iced::advanced::clipboard::Null,
                    &mut iced::advanced::Shell::new(&mut messages),
                    &iced::Rectangle::with_size(shell.size),
                );
            }
            messages.retain(|m| matches!(m, Message::CatalogFits(p) if *p == page));
            assert_eq!(messages.len(), expected, "{page:?} {height}");
            for message in messages {
                let _ = shell.update(message);
            }
        }
        assert_eq!(shell.nav.list.scroll_y, 0.);
        assert!(!shell.cinema_scrolled());
    }
}

#[test]
#[ignore = "Profile catalog transitions with a persistent widget tree"]
fn profile_catalog_motion() {
    use iced::advanced::Renderer as _;
    let mut renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
        crate::ui::fonts::FAMILY,
        iced::Pixels(16.),
    ));
    for page in [Page::List, Page::Cinema] {
        let mut app = Shell::with_demo(true);
        app.window_focused = true;
        app.nav.page = page;
        app.reduce = false;
        app.system_reduce = false;
        resize(&mut app, 1280., 760.);
        let mut tree = Tree::empty();
        let bounds = iced::Rectangle::with_size(app.size);
        let theme = app.theme();
        let start = Instant::now();
        for phase in 0..4 {
            match phase {
                1 => {
                    let _ = app.update(if page == Page::List {
                        Message::Scroll(220., 640.)
                    } else {
                        Message::Cinema(cinema::Action::ListScrolled(220., 184.))
                    });
                }
                2 => {
                    let _ = app.update(Message::CatalogHover(page, true));
                }
                3 => {
                    let _ = app.update(Message::Navigate(Intent::Open(Overlay::Settings)));
                }
                _ => {}
            }
            let mut times = vec![];
            let mut last_y = None;
            let mut max_step = 0f32;
            for i in 0..32 {
                let now = start + std::time::Duration::from_millis((phase * 32 + i) * 16);
                let before = Instant::now();
                let _ = app.update(Message::Tick(now));
                let mut el = app.view();
                let w = el.as_widget_mut();
                tree.diff(&*w);
                let node = w.layout(&mut tree, &renderer, &Limits::new(Size::ZERO, app.size));
                let l = Layout::new(&node);
                if i == 0 && phase == 1 {
                    let mut op = iced::advanced::widget::operation::scrollable::scroll_to::<()>(
                        iced::widget::Id::new(if page == Page::List {
                            "list"
                        } else {
                            "cinema-list"
                        }),
                        iced::widget::operation::AbsoluteOffset {
                            x: None,
                            y: Some(220.),
                        },
                    );
                    w.operate(&mut tree, l, &renderer, &mut op);
                }
                let cursor = iced::mouse::Cursor::Unavailable;
                let mut messages = vec![];
                w.update(
                    &mut tree,
                    &iced::Event::Window(iced::window::Event::RedrawRequested(now)),
                    l,
                    cursor,
                    &renderer,
                    &mut iced::advanced::clipboard::Null,
                    &mut iced::advanced::Shell::new(&mut messages),
                    &bounds,
                );
                renderer.reset(bounds);
                w.draw(
                    &tree,
                    &mut renderer,
                    &theme,
                    &Default::default(),
                    l,
                    cursor,
                    &bounds,
                );
                times.push(before.elapsed().as_micros());
                let mut measured = Bounds::default();
                w.operate(&mut tree, l, &renderer, &mut measured);
                let y = measured.0["search-filter-panel"].y;
                if let Some(prev) = last_y {
                    max_step = max_step.max(f32::abs(y - prev));
                }
                last_y = Some(y);
            }
            assert!(max_step < 5., "abrupt header displacement {max_step}");
            times.sort();
            eprintln!(
                "{page:?} phase {phase}: median {} p95 {} us max step {max_step}",
                times[16], times[30]
            );
        }
    }
}

#[test]
fn title_mode_reuses_live_tree_and_settles_after_reversal() {
    use cinema::Action;
    use iced::advanced::Renderer as _;
    use iced::window::RedrawRequest;
    let mut app = Shell::with_demo(true);
    app.nav.page = Page::Cinema;
    app.window_focused = true;
    app.system_reduce = false;
    app.reduce = false;
    resize(&mut app, 900., 640.);
    let mut renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
        crate::ui::fonts::FAMILY,
        iced::Pixels(16.),
    ));
    let mut tree = Tree::empty();
    let viewport = iced::Rectangle::with_size(app.size);
    let mut now = Instant::now();
    let mut first = None;
    // A new widget tree per screenshot would miss stale state on a quick reversal.
    for (action, frames) in [
        (Action::Open(uuid::Uuid::from_u128(100)), 12),
        (Action::Edit, 4),
        (Action::Close, 3),
        (Action::Edit, 18),
        (Action::ExtraSettings, 8),
        (Action::Close, 20),
    ] {
        let _ = app.update(Message::Cinema(action));
        for i in 0..frames {
            now += std::time::Duration::from_millis(80);
            app.cinema.tick(0.08);
            let mut view = app.cinema_overlay();
            let w = view.as_widget_mut();
            tree.diff(&*w);
            let node = w.layout(&mut tree, &renderer, &Limits::new(Size::ZERO, app.size));
            let layout = Layout::new(&node);
            let mut messages = vec![];
            let mut events = iced::advanced::Shell::new(&mut messages);
            let cursor = iced::mouse::Cursor::Unavailable;
            w.update(
                &mut tree,
                &iced::Event::Window(iced::window::Event::RedrawRequested(now)),
                layout,
                cursor,
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut events,
                &viewport,
            );
            renderer.reset(viewport);
            w.draw(
                &tree,
                &mut renderer,
                &app.theme(),
                &Default::default(),
                layout,
                cursor,
                &viewport,
            );
            let mut measured = Bounds::default();
            w.operate(&mut tree, layout, &renderer, &mut measured);
            let art = measured.0["cinema-cover-art"];
            assert_eq!(*first.get_or_insert(art), art);
            if frames >= 18 && i + 1 == frames {
                assert!(!app.cinema.animating());
                assert_eq!(events.redraw_request(), RedrawRequest::Wait);
            }
        }
    }
}

#[test]
#[ignore = "render planned title actions in both themes"]
fn render_quick_watch() {
    let mut shell = Shell::with_demo(true);
    shell.reduce = true;
    let _ = shell.update(Message::Navigate(Intent::Page(Page::Cinema)));
    for action in [
        cinema::Action::Open(uuid::Uuid::from_u128(100)),
        cinema::Action::Status(crate::storage::cinema::PLANNED),
        cinema::Action::Downloaded(true),
        cinema::Action::Close,
    ] {
        let _ = shell.update(Message::Cinema(action));
    }
    for width in [900., 1120., 1280.] {
        shell.activity_notice = None;
        resize(&mut shell, width, 720.);
        shell.light_theme = width == 900.;
        for mode in [ViewMode::Cards, ViewMode::Compact, ViewMode::List] {
            let _ = shell.update(Message::ChangeView(Page::Cinema, mode));
            let b = render(&shell, &format!("quick-{mode:?}")).0["cinema-mark-watched"];
            assert_eq!(b.size(), Size::new(29., 28.));
        }
        let _ = shell.update(Message::Cinema(cinema::Action::Open(
            uuid::Uuid::from_u128(100),
        )));
        for (status, name) in [
            (crate::storage::cinema::PLANNED, "planned"),
            (crate::storage::cinema::WATCHING, "watching"),
        ] {
            let _ = shell.update(Message::Cinema(cinema::Action::Status(status)));
            shell.activity_notice = None;
            let rects = render(&shell, &format!("quick-detail-{name}")).0;
            let art = rects["cinema-cover-art"];
            let ring = rects["cinema-watch-ring"];
            let picker = rects["view-status"];
            assert!(ring.x > art.x && ring.x + ring.width < art.x + art.width - 40.);
            assert_eq!(picker.x + picker.width, rects["cinema-mark-watched"].x);
        }
        let _ = shell.update(Message::Cinema(cinema::Action::Status(
            crate::storage::cinema::PLANNED,
        )));
        let _ = shell.update(Message::Cinema(cinema::Action::Close));
    }
}
