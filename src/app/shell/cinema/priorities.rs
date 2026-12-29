use super::*;
use iced::{
    Color,
    widget::{checkbox, column},
};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Level(Option<Priority>);
impl std::fmt::Display for Level {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}
impl Level {
    fn label(self) -> &'static str {
        match self.0 {
            Some(Priority::High) => "Высокий",
            Some(Priority::Medium) => "Средний",
            Some(Priority::Low) => "Низкий",
            None => "Без приоритета",
        }
    }
}
fn palette(level: Priority) -> (u32, u32, Icon) {
    match level {
        Priority::High => (0xff9990, 0x402024, Icon::ChevronUp),
        Priority::Medium => (0xfaca73, 0x422f16, Icon::Minus),
        Priority::Low => (0x61dfba, 0x12372f, Icon::ChevronDown),
    }
}
pub(super) fn ticket(
    level: Priority,
    reveal: f32,
    width: &std::cell::OnceCell<f32>,
) -> Element<'static, Message> {
    let (paper, ink, glyph) = palette(level);
    tile_ticket(
        Level(Some(level)).label(),
        glyph,
        rgb(paper),
        rgb(ink),
        reveal,
        width,
    )
}
fn rgb(n: u32) -> Color {
    Color::from_rgb8((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
pub(super) fn picker(id: Uuid, level: Option<Priority>) -> Element<'static, Message> {
    let (color, back, glyph) = level
        .map(palette)
        .unwrap_or((0xd1d2dc, 0x262730, Icon::Sort));
    let fg = rgb(color);
    let bg = rgb(back);
    let border = iced::border::rounded(iced::border::Radius::default().right(9.));
    let icon = glyph
        .view()
        .width(14)
        .height(14)
        .style(move |_, _| iced::widget::svg::Style { color: Some(fg) });
    let picker = pick_list(
        [
            Some(Priority::High),
            Some(Priority::Medium),
            Some(Priority::Low),
            None,
        ]
        .map(Level),
        Some(Level(level)),
        move |v| msg(Action::SetPriority(id, v.0)),
    )
    .text_size(12)
    .text_line_height(iced::widget::text::LineHeight::Absolute(iced::Pixels(
        COVER_TAB_HEIGHT - 14.,
    )))
    .padding(iced::Padding::from([7, 5]).left(if level.is_some() { 22. } else { 8. }))
    // Iced shares the trigger width with the menu, including «Без приоритета».
    .width(COVER_TAB_WIDTH)
    .style(move |theme, status| pick_list::Style {
        text_color: fg,
        handle_color: fg,
        background: bg.into(),
        border: if status == pick_list::Status::Active {
            border
        } else {
            border.color(fg).width(1.)
        },
        ..pick_list::default(theme, status)
    })
    .menu_style(tokens::dropdown_menu);
    // Only the picker owns the popup. A stack groups overlays in a window-sized layer.
    let mut tab = stack![container(motion(MotionFx::InlineMenu, picker)).id("priority-picker")];
    if level.is_some() {
        tab = tab.push(
            container(icon)
                .padding(iced::Padding::ZERO.left(5))
                .center_y(Fill),
        );
    }
    tab.into()
}

impl State {
    pub(in crate::app::shell) fn planned_only(&self) -> bool {
        !self.filter.excluding && self.filter.shown.items == [PLANNED]
    }
    pub(super) fn sync_priority_filter(&mut self) {
        if !self.planned_only() {
            self.hide_unranked = false;
            if self.sort == CinemaSort::Priority {
                self.sort = CinemaSort::Updated;
                self.sort_direction = self.sort.default_direction();
            }
        }
    }
    pub(super) fn quick_sort<'a>(
        &self,
        year: Element<'a, Message>,
        width: f32,
        light: bool,
    ) -> iced::widget::Column<'a, Message> {
        use CinemaSort::*;
        let ac = tokens::accent(light);
        let grey = tokens::muted(light);
        let mut choices = row![].spacing(8);
        for (sort, glyph, label) in [
            (Updated, Icon::Clock, "Изменение"),
            (Title, Icon::Type, "Название"),
            (Premiere, Icon::Calendar, "Премьера"),
            (Rating, Icon::ScoreBars, "Оценка"),
            (Priority, Icon::Flag, "Приоритет"),
        ] {
            if sort == Priority && !self.planned_only() {
                continue;
            }
            let tile = filters::tile(
                label,
                glyph,
                self.sort == sort,
                false,
                Some(msg(Action::Sort(sort))),
            );
            choices = choices.push(if sort == Priority {
                Element::from(container(tile).id("filter-priority").width(Fill))
            } else {
                tile
            });
        }
        let ascending = matches!(self.sort_direction, Direction::Ascending);
        let order = match self.sort {
            Title => filters::Order::Name,
            Priority => filters::Order::Priority,
            Rating => filters::Order::Number,
            _ => filters::Order::Date,
        };
        let arrows = filters::direction(ascending, order, None, Some(msg(Action::ReverseSort)));
        let mut options = row![arrows, Space::new().width(Fill), year]
            .spacing(10)
            .align_y(iced::Alignment::Center);
        let layout = column![filters::reveal(self.filter_reveal, 0, choices)];
        if self.sort == Priority {
            let checked = self.hide_unranked;
            let hide = checkbox(checked)
                .label("Скрыть без приоритета")
                .size(17)
                .text_size(13)
                .on_toggle(|v| msg(Action::HideUnranked(v)))
                .style(move |theme: &iced::Theme, _| checkbox::Style {
                    background: if checked {
                        ac
                    } else {
                        theme.palette().background
                    }
                    .into(),
                    icon_color: if light { Color::WHITE } else { Color::BLACK },
                    border: iced::border::rounded(4).width(1.).color(if checked {
                        ac
                    } else {
                        grey
                    }),
                    text_color: None,
                });
            let hide = motion(MotionFx::Check(checked), hide);
            if width < 1090. {
                return layout
                    .push(filters::reveal(self.filter_reveal, 45, options))
                    .push(filters::reveal(self.filter_reveal, 90, hide));
            }
            options = options.push(hide);
        }
        layout.push(filters::reveal(self.filter_reveal, 90, options))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn priority_requires_planned_view_and_filter() {
        let mut s = Shell::with_demo(true);
        assert_eq!(s.cinema.section, FilterSection::Sort);
        let _ = s.update(Message::Navigate(Intent::Page(Page::Cinema)));
        let id = Uuid::from_u128(103);
        let other = Uuid::from_u128(106);
        for (id, level) in [(id, Priority::High), (other, Priority::Low)] {
            for a in [
                Action::Open(id),
                Action::SetPriority(id, Some(level)),
                Action::Edit,
                Action::SetPriority(id, None),
            ] {
                let _ = s.cinema_update(a);
            }
            assert_eq!(s.cinema.data.priority(id), Some(level));
            let _ = s.cinema_update(Action::Close);
            let _ = s.cinema_update(Action::Close);
        }
        let current = Uuid::from_u128(100);
        for a in [
            Action::Open(current),
            Action::SetPriority(current, Some(Priority::Medium)),
            Action::Status(PLANNED),
            Action::Close,
            Action::Filter(Some(PLANNED)),
            Action::Sort(CinemaSort::Priority),
        ] {
            let _ = s.cinema_update(a);
        }
        assert_eq!(s.cinema.sorted_ids(), [id, other, current]);
        let _ = s.cinema_update(Action::ReverseSort);
        assert_eq!(s.cinema.sorted_ids(), [other, id, current]);
        let _ = s.cinema_update(Action::HideUnranked(true));
        assert_eq!(s.cinema.sorted_ids(), [other, id]);
        let _ = s.cinema_update(Action::Filter(None));
        assert_eq!(s.cinema.sort, CinemaSort::Updated);
        assert_eq!(s.cinema.sorted_ids().len(), 7);
        assert!(!s.cinema.hide_unranked);
    }
    #[test]
    fn priority_is_cleared_on_every_exit_from_planned() {
        let mut s = Shell::with_demo(true);
        let id = Uuid::from_u128(103);
        let _ = s.update(Message::Navigate(Intent::Page(Page::Cinema)));
        let _ = s.cinema_update(Action::Open(id));
        let _ = s.cinema_update(Action::Status(WATCHED));
        let _ = s.cinema_update(Action::Status(PLANNED));
        for status in 0..STATUSES.len() {
            if status == PLANNED {
                continue;
            }
            let _ = s.cinema_update(Action::SetPriority(id, Some(Priority::Medium)));
            let _ = s.cinema_update(Action::Status(PLANNED));
            assert_eq!(s.cinema.data.priority(id), Some(Priority::Medium));
            let _ = s.cinema_update(Action::Status(status));
            assert_eq!(s.cinema.data.titles[&id].status, status);
            assert!(!s.cinema.data.plans.contains_key(&id));
            let _ = s.cinema_update(Action::Status(PLANNED));
            assert_eq!(s.cinema.data.titles[&id].status, PLANNED);
            assert_eq!(s.cinema.data.priority(id), None);
        }
    }

    #[test]
    fn priority_roundtrip() {
        let profile = Shell::create_demo_profile().unwrap();
        let session = Session::from_settings(&profile.path().join("settings"))
            .unwrap()
            .unwrap();
        let lib = session.library.lock().unwrap();
        let old = lib.cinema().unwrap();
        let t = old.active_titles().find(|t| t.status == PLANNED).unwrap();
        let id = t.id;
        let mut next = old.clone();
        next.plans.insert(
            id,
            PlanEntry {
                added: t.updated,
                priority: Some(Priority::High),
            },
        );
        lib.save_cinema(&old, next, None).unwrap();
        let saved = lib.cinema().unwrap();
        assert_eq!(saved.priority(id), Some(Priority::High));
        assert_eq!(&saved.titles[&id], t);
        let mut next = saved.clone();
        next.plans.get_mut(&id).unwrap().priority = None;
        lib.save_cinema(&saved, next, None).unwrap();
        let cleared = lib.cinema().unwrap();
        assert_eq!(cleared.priority(id), None);
        let mut ranked = cleared.clone();
        ranked.plans.get_mut(&id).unwrap().priority = Some(Priority::High);
        lib.save_cinema(&cleared, ranked, None).unwrap();
        let ranked = lib.cinema().unwrap();
        assert_eq!(ranked.priority(id), Some(Priority::High));
        let mut watching = ranked.clone();
        assert!(watching.titles.get_mut(&id).unwrap().toggle_episode(1));
        assert_ne!(watching.titles[&id].status, PLANNED);
        lib.save_cinema(&ranked, watching, None).unwrap();
        let watching = lib.cinema().unwrap();
        assert!(!watching.plans.contains_key(&id));
        let mut planned = watching.clone();
        planned
            .titles
            .get_mut(&id)
            .unwrap()
            .set_viewing_status(PLANNED);
        lib.save_cinema(&watching, planned, None).unwrap();
        let reopened = lib.cinema().unwrap();
        assert_eq!(reopened.plans[&id].priority, None);
    }
    #[test]
    #[ignore = "render collapsed and expanded announcements on a planned title"]
    fn render_priority_announcements() {
        use super::super::super::visual_tests::render;
        let mut s = Shell::with_demo(true);
        s.nav.page = Page::Cinema;
        s.size = Size::new(1280., 850.);
        s.reduce = false;
        s.system_reduce = false;
        let id = Uuid::from_u128(106);
        let root = tempfile::tempdir().unwrap();
        if let Some(file) = std::env::var_os("DREAMLIST_PREVIEW_POSTER") {
            let dir = root.path().join(format!("titles/{id}"));
            std::fs::create_dir_all(&dir).unwrap();
            let t = s.cinema.data.titles.get_mut(&id).unwrap();
            let digest = "a".repeat(64);
            std::fs::copy(file, dir.join(format!("cover-{digest}.webp"))).unwrap();
            t.cover = true;
            t.cover_digest = Some(digest);
            s.cinema.data.preview_covers(root.path());
            assert!(s.cinema.data.cover_path(id).is_some());
        }
        s.cinema.data.plans.insert(
            id,
            PlanEntry {
                priority: Some(Priority::High),
                added: s.cinema.data.titles[&id].updated,
            },
        );
        let _ = s.cinema_update(Action::Open(id));
        let _ = s.cinema_update(Action::HoverTicket(id, true));
        s.cinema.tick(0.4);
        let tabs = render(&s, "paired-tabs").0;
        let priority = tabs["priority-picker"];
        let favorite = tabs["favorite-tab"];
        assert_eq!(priority.size(), favorite.size());
        assert_eq!(priority.y, favorite.y);
        assert_eq!(favorite.x - priority.x - priority.width, 6.);
        let _ = s.cinema_update(Action::HoverTicket(id, false));
        s.cinema.tick(0.4);
        for (own, name) in [(false, "project"), (true, "title")] {
            s.cinema.data.titles.get_mut(&id).unwrap().upcoming = own;
            let closed = render(&s, &format!("cover-{name}-closed")).0;
            let icon = closed["cover-announcement"];
            assert_eq!(icon.width, 34.);
            assert_eq!(icon.x, closed["cinema-cover-art"].x + COVER_EDGE_INSET);
            assert!(!icon.intersects(&closed["priority-picker"]));
            let _ = s.cinema_update(Action::HoverAnnouncement(id, true));
            s.cinema.tick(0.3);
            let opened = render(&s, &format!("cover-{name}-open")).0;
            let label = opened["cover-announcement"];
            assert_eq!(label.position(), icon.position());
            assert!(label.width > 100.);
            assert!(!label.intersects(&opened["cinema-favorite"]));
            assert_eq!(closed["priority-picker"], opened["priority-picker"]);
            let _ = s.cinema_update(Action::HoverAnnouncement(id, false));
            s.cinema.tick(0.3);
            assert_eq!(s.cinema.announcement_reveal.value(), 0.);
        }
    }

    #[test]
    #[ignore]
    fn render_priority() {
        let mut s = Shell::with_demo(true);
        let _ = s.update(Message::Navigate(Intent::Page(Page::Cinema)));
        let id = Uuid::from_u128(103);
        let t = s.cinema.data.titles.get_mut(&id).unwrap();
        t.favorite = true;
        t.upcoming = true;
        for a in [
            Action::Open(id),
            Action::SetPriority(id, Some(Priority::High)),
            Action::Close,
            Action::ToggleFilters,
            Action::Filter(Some(PLANNED)),
            Action::Section(FilterSection::Sort),
            Action::Sort(CinemaSort::Priority),
        ] {
            let _ = s.cinema_update(a);
        }
        for (w, h) in [(900., 640.), (1280., 850.)] {
            s.reduce = w == 900.;
            s.system_reduce = false;
            s.size = Size::new(w, h);
            let layout = super::super::super::visual_tests::render(&s, "quick-sort").0;
            assert_eq!(layout["filter-direction"].width, 88.);
            let priority = layout["filter-priority"];
            let panel = layout["cinema-filter-statuses"];
            assert!(priority.width > 90. && priority.x + priority.width <= panel.x + panel.width);
            let hover = |kind, on| Action::HoverTileTicket(id, kind, on);
            let _ = s.cinema_update(hover(TileTicket::Announcement, true));
            s.cinema.tick(0.4);
            let _ = s.cinema_update(hover(TileTicket::Priority, true));
            s.cinema.tick(0.4);
            assert_eq!(s.cinema.tile_tickets.len(), 1);
            assert_eq!(
                s.cinema.tile_tickets[&(id, TileTicket::Priority)].value(),
                1.
            );
            super::super::super::visual_tests::render(&s, "priority-ticket");
            let _ = s.cinema_update(hover(TileTicket::Priority, false));
            s.cinema.tick(0.4);
            assert!(s.cinema.tile_tickets.is_empty());
            let _ = s.cinema_update(Action::Open(id));
            super::super::super::visual_tests::render(&s, "planned-tags");
            let layout = super::super::super::visual_tests::render(&s, "priority-menu");
            let available = layout.0["priority-picker"].width - 22. - 5.;
            assert!(measured_width(&Level(None).to_string(), 12.) <= available);
            let _ = s.cinema_update(Action::Close);
        }
    }
}
