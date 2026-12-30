//! Quick list ordering. Both catalogs keep their normal sorting and filtering rules.
use super::*;
use crate::domain::query::Direction;
use cinema::CinemaSort;
use filters::Order;
use iced::widget::{Space, column};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickSort {
    Toggle,
    Close,
    Note(SortBy),
    Cinema(CinemaSort),
    Ascending(bool),
}

impl Shell {
    pub(super) fn can_show_sort(&self) -> bool {
        self.nav.overlay.is_none()
            && self.nav.dialog.is_none()
            && !self.nav.saving
            && !self.recovering()
            && !self.cinema_present()
            && !self.browsing_universes()
            && !self.atlas_popup()
            && !self
                .exchange
                .as_ref()
                .is_some_and(|e| e.visible() || e.confirming())
            && match self.nav.page {
                Page::List => self.notes_view == ViewMode::List,
                Page::Cinema => self.cinema_view == ViewMode::List && !self.cinema.saving,
                Page::Home => false,
            }
    }

    fn sort_field(&self) -> QuickSort {
        if self.nav.page == Page::Cinema {
            QuickSort::Cinema(self.cinema.list_order().0)
        } else {
            QuickSort::Note(self.note_axis())
        }
    }

    fn sort_fields(&self) -> Vec<(QuickSort, Icon)> {
        use QuickSort::{Cinema, Note};
        if self.nav.page == Page::Cinema {
            let mut fields = vec![
                (Cinema(CinemaSort::Updated), Icon::HistoryClock),
                (Cinema(CinemaSort::Premiere), Icon::CalendarDays),
                (Cinema(CinemaSort::Rating), Icon::Star),
                (Cinema(CinemaSort::Title), Icon::Type),
            ];
            if self.cinema.planned_only() {
                fields.push((Cinema(CinemaSort::Priority), Icon::Flag));
            }
            fields
        } else {
            vec![
                (Note(SortBy::Updated), Icon::HistoryClock),
                (Note(SortBy::DreamDate), Icon::CalendarDays),
                (Note(SortBy::Created), Icon::CalendarPlus),
                (Note(SortBy::Title), Icon::Type),
                (Note(SortBy::Number), Icon::Hash),
            ]
        }
    }

    pub(super) fn sort_targets(&self) -> Vec<Focus> {
        self.sort_fields()
            .into_iter()
            .map(|(field, _)| field)
            .chain([false, true].map(QuickSort::Ascending))
            .map(Focus::QuickSort)
            .collect()
    }

    pub(super) fn move_sort_focus(&mut self, forward: bool) -> Task<Message> {
        let targets = self.sort_targets();
        let i = targets
            .iter()
            .position(|v| Some(v) == self.focus.as_ref())
            .unwrap_or(0);
        let step = if forward { 1 } else { targets.len() - 1 };
        self.keyboard_focus = true;
        self.focus = Some(targets[(i + step) % targets.len()].clone());
        self.focus_task()
    }

    pub(super) fn close_sort_menu(&mut self) {
        if self.sort_open && matches!(self.focus, Some(Focus::QuickSort(_))) {
            self.focus = Some(Focus::ListSort);
        }
        self.sort_open = false;
    }

    pub(super) fn quick_sort_update(&mut self, choice: QuickSort) -> Task<Message> {
        use QuickSort::*;
        if choice == Close || (choice == Toggle && self.sort_open) {
            self.close_sort_menu();
            return Task::none();
        }
        if !self.can_show_sort() {
            return Task::none();
        }
        if choice == Toggle {
            self.sort_open = true;
            self.focus = Some(Focus::QuickSort(self.sort_field()));
            self.hover = None;
            self.tile_delete.clear();
            let measure = if self.nav.page == Page::Cinema {
                self.cinema.collapse_filters();
                Task::none()
            } else if self.filters_open {
                self.filters_open = false;
                self.notes_reveal = None;
                self.measure_positions(false)
            } else {
                Task::none()
            };
            return Task::batch([self.focus_task(), measure]);
        }
        if !self.sort_open || !self.sort_targets().contains(&Focus::QuickSort(choice)) {
            return Task::none();
        }
        self.focus = Some(Focus::QuickSort(choice));
        if choice == self.sort_field() || choice == Ascending(self.list_sort_ascending()) {
            return Task::none();
        }
        if self.nav.page == Page::Cinema {
            return self.cinema_update(match choice {
                Cinema(field) => cinema::Action::Sort(field),
                Ascending(_) => cinema::Action::ReverseSort,
                _ => return Task::none(),
            });
        }
        // Tag groups have a fixed order. Start from the order actually visible
        // when the user explicitly chooses a different field or direction.
        if self.grouped {
            self.grouped = false;
            self.nav.list.sort = SortBy::DreamDate;
            self.nav.list.direction = Direction::Descending;
        }
        match choice {
            Note(field) => self.nav.list.sort = field,
            Ascending(asc) => {
                self.nav.list.direction = if asc {
                    Direction::Ascending
                } else {
                    Direction::Descending
                }
            }
            _ => return Task::none(),
        }
        self.nav.list.reset_scroll();
        Self::scroll_list(0.)
    }

    fn sort_option(
        &self,
        choice: QuickSort,
        icon: Icon,
        label: String,
        selected: bool,
    ) -> Element<'static, Message> {
        let focus = self.keyboard_focus && self.focus == Some(Focus::QuickSort(choice));
        let tint = if selected {
            tokens::accent(self.light_theme)
        } else {
            tokens::muted(self.light_theme)
        };
        let glyph = move |icon: Icon| {
            icon.view()
                .width(16)
                .height(16)
                .style(move |_, _| iced::widget::svg::Style { color: Some(tint) })
        };
        let mut line = row![glyph(icon), text(label.clone()).size(13).width(Fill)]
            .spacing(10)
            .align_y(iced::Alignment::Center)
            .height(22);
        if selected {
            line = line.push(glyph(Icon::Check));
        }
        let msg = Message::QuickSort(choice);
        let button = button(line)
            .width(Fill)
            .padding([5, 10])
            .on_press_maybe(self.sort_open.then_some(msg.clone()))
            .style(move |theme, status| {
                let mut style = filters::segment_style(theme, status, selected, focus);
                if !selected && !matches!(status, button::Status::Hovered | button::Status::Pressed)
                {
                    style.background = None;
                    style.text_color = theme.palette().text;
                }
                style
            });
        self.accessible_control(
            format!("quick-sort-{choice:?}"),
            &label,
            self.sort_open,
            msg,
            button,
        )
    }

    pub(super) fn sort_panel(&self) -> Element<'static, Message> {
        use QuickSort::*;
        let current = self.sort_field();
        let order = match current {
            Note(SortBy::Title) | Cinema(CinemaSort::Title) => Order::Name,
            Note(SortBy::Number) | Cinema(CinemaSort::Rating) => Order::Number,
            Cinema(CinemaSort::Priority) => Order::Priority,
            _ => Order::Date,
        };
        let mut items = column![
            container(
                text(labels::SORTIROVKA)
                    .size(12)
                    .color(tokens::muted(self.light_theme))
            )
            .padding([4, 10])
        ]
        .spacing(2);
        for (field, icon) in self.sort_fields() {
            let label = match field {
                Note(sort) => sort.to_string(),
                Cinema(sort) => sort.to_string(),
                _ => unreachable!(),
            };
            items = items.push(self.sort_option(field, icon, label, current == field));
        }
        let line = container(Space::new().height(1).width(Fill))
            .style(|theme| container::background(tokens::panel(theme).border.color));
        items = items.push(container(line).padding([5, 4]));
        for (i, word) in filters::direction_words(order).into_iter().enumerate() {
            let asc = i == 1;
            let icon = if asc {
                Icon::SortAscending
            } else {
                Icon::SortDescending
            };
            items = items.push(self.sort_option(
                Ascending(asc),
                icon,
                word.into(),
                self.list_sort_ascending() == asc,
            ));
        }
        container(items)
            .width(268)
            .padding(8)
            .style(|theme| {
                let mut style = tokens::panel(theme);
                style.background = Some(
                    if tokens::light(theme) {
                        tokens::surface(theme)
                    } else {
                        iced::Color::from_rgb8(22, 22, 26)
                    }
                    .into(),
                );
                style
            })
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use QuickSort::*;
    fn catalog(page: Page) -> Shell {
        let mut s = Shell::with_demo(true);
        s.reduce = true;
        let _ = s.update(Message::Navigate(Intent::Page(page)));
        let _ = s.update(Message::ChangeView(page, ViewMode::List));
        let _ = s.update(Message::QuickSort(Toggle));
        assert!(s.sort_open);
        s
    }

    #[test]
    fn quick_sort_keeps_fields_and_direction_independent() {
        let mut s = catalog(Page::List);
        s.grouped = true;
        s.nav.list.search = "поезд".into();
        s.nav.list.scroll_y = 142.;
        let _ = s.update(Message::QuickSort(Ascending(false)));
        assert!(s.grouped);
        assert_eq!(s.nav.list.scroll_y, 142.);
        let _ = s.update(Message::QuickSort(Note(SortBy::Title)));
        assert!(!s.grouped);
        assert_eq!(s.nav.list.scroll_y, 0.);
        let _ = s.update(Message::QuickSort(Ascending(true)));
        assert!(s.list_sort_ascending());
        assert_eq!(s.nav.list.search, "поезд");
        assert_eq!(s.nav.list.sort, SortBy::Title);
        assert!(s.sort_open);
        let _ = s.update(Message::QuickSort(Toggle));
        let _ = s.update(Message::QuickSort(Note(SortBy::Updated)));
        assert_eq!(s.nav.list.sort, SortBy::Title);
    }

    #[test]
    fn quick_sort_background_and_focus() {
        for page in [Page::List, Page::Cinema] {
            let mut s = catalog(page);
            let _ = s.update(Message::Exchange(exchange::Action::Pulse));
            assert!(s.sort_open);
            let _ = s.move_sort_focus(true);
            let _ = s.update(Message::WindowFocus(false));
            assert!(!s.sort_open);
            assert_eq!(s.focus, Some(Focus::ListSort));
            let _ = s.update(Message::WindowFocus(true));
            let _ = s.activate();
            assert!(s.sort_open);
            let _ = s.update(Message::ChangeView(page, ViewMode::Cards));
            assert!(!s.sort_open);
        }
    }

    #[test]
    fn quick_sort_cinema_priority_requires_planned() {
        let mut s = catalog(Page::Cinema);
        let priority = Cinema(CinemaSort::Priority);
        let _ = s.update(Message::QuickSort(priority));
        assert_eq!(s.sort_field(), Cinema(CinemaSort::Updated));
        let _ = s.update(Message::QuickSort(Cinema(CinemaSort::Title)));
        assert!(s.list_sort_ascending());
        let _ = s.update(Message::QuickSort(Ascending(false)));
        assert!(!s.list_sort_ascending());
        let _ = s.update(Message::QuickSort(Close));
        let _ = s.update(Message::Cinema(cinema::Action::Filter(Some(
            crate::storage::cinema::PLANNED,
        ))));
        let _ = s.update(Message::QuickSort(Toggle));
        assert!(s.targets().contains(&Focus::QuickSort(priority)));
        let _ = s.update(Message::QuickSort(priority));
        assert_eq!(s.sort_field(), priority);
    }
}
