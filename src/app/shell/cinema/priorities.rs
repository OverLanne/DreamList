use super::*;
use iced::{
    Color,
    widget::{checkbox, column, rule},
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
        .width(16)
        .height(16)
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
    .text_size(13)
    .padding(iced::Padding::from([8, 10]).left(32))
    // Iced shares the trigger width with the menu, including «Без приоритета».
    .width(164)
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
    stack![
        container(motion(MotionFx::InlineMenu, picker)).id("priority-picker"),
        container(icon)
            .padding(iced::Padding::ZERO.left(10))
            .center_y(Fill)
    ]
    .into()
}

impl State {
    pub(super) fn planned_only(&self) -> bool {
        !self.filter.excluding && self.filter.only == Some(PLANNED)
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
        let center = iced::Alignment::Center;
        let small = width < 1090.;
        let mut choices = row![].spacing(5);
        for (sort, glyph, label) in [
            (Updated, Icon::Clock, "Изменение"),
            (Title, Icon::Paragraph, "Название"),
            (Premiere, Icon::Calendar, "Премьера"),
            (Rating, Icon::Star, "Оценка"),
            (Priority, Icon::Sort, "Приоритет"),
        ] {
            if sort == Priority && !self.planned_only() {
                continue;
            }
            let active = self.sort == sort;
            let mut line = row![].spacing(6).align_y(center);
            if !small {
                line = line.push(glyph.view().width(16).height(16).style(move |_, _| {
                    iced::widget::svg::Style {
                        color: Some(if active { ac } else { grey }),
                    }
                }));
            }
            choices = choices.push(
                button(container(line.push(text(label).size(13))).center_x(Fill))
                    .width(Fill)
                    .padding([9, 1])
                    .on_press(msg(Action::Sort(sort)))
                    .style(move |t, s| tokens::control(t, s, active, false)),
            );
        }
        let ascending = matches!(self.sort_direction, Direction::Ascending);
        let dir = |up: bool, label: &'static str| {
            let on = up == ascending;
            let glyph = if up {
                Icon::DirectionReverse
            } else {
                Icon::Direction
            };
            button(
                container(
                    row![
                        glyph.view().width(16).height(16).style(move |_, _| {
                            iced::widget::svg::Style {
                                color: Some(if on { ac } else { grey }),
                            }
                        }),
                        text(label).size(13)
                    ]
                    .align_y(center)
                    .spacing(6),
                )
                .center_x(Fill),
            )
            .width(Fill)
            .on_press(msg(if on {
                Action::Sort(self.sort)
            } else {
                Action::ReverseSort
            }))
            .style(move |t, s| tokens::control(t, s, on, false))
            .padding([8, 4])
        };
        let arrows = row![dir(false, "По убыванию"), dir(true, "По возрастанию")]
            .spacing(4)
            .width(312);
        let mut options = row![year, rule::vertical(1), arrows]
            .height(38)
            .align_y(center)
            .spacing(14);
        let mut layout =
            column![container(choices).padding(4).style(tokens::card_frame)].padding(4);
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
            if small {
                return layout.push(options).push(hide);
            }
            options = options.push(Space::new().width(Fill)).push(hide);
        }
        layout = layout.push(options);
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn priority_requires_planned_view_and_filter() {
        let mut s = Shell::with_demo(true);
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
        assert_eq!(lib.cinema().unwrap().priority(id), None);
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
            super::super::super::visual_tests::render(&s, "quick-sort");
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
            let available = layout.0["priority-picker"].width - 32. - 10. - 13.;
            assert!(measured_width(&Level(None).to_string(), 13.) <= available);
            let _ = s.cinema_update(Action::Close);
        }
    }
}
