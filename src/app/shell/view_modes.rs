use super::*;
use crate::storage::settings::SettingsStore;

impl Shell {
    pub(super) fn list_sort_ascending(&self) -> bool {
        use crate::domain::query::Direction;
        match self.nav.page {
            Page::Cinema => matches!(self.cinema.list_order().1, Direction::Ascending),
            _ => !self.grouped && matches!(self.nav.list.direction, Direction::Ascending),
        }
    }

    pub(super) fn filter_buttons(
        &self,
        mode: ViewMode,
        toggle: Message,
        open: bool,
    ) -> Element<'_, Message> {
        let filters = self.action(labels::FIL_TRY, Focus::Filters, toggle, open);
        if mode != ViewMode::List {
            return filters;
        }
        let field = if self.nav.page == Page::Cinema {
            self.cinema.list_order().0.to_string()
        } else {
            self.note_axis().to_string()
        };
        let order = if self.list_sort_ascending() {
            labels::PO_VOZRASTANIYU
        } else {
            labels::PO_UBYVANIYU
        };
        let sort = self.action(
            &format!("{field} · {order}"),
            Focus::ListSort,
            Message::QuickSort(QuickSort::Toggle),
            self.sort_open,
        );
        let trigger = container(sort).id("list-sort").into();
        let panel: Option<crate::ui::sort_popup::Content<'_, Message>> = if self.can_show_sort() {
            Some(Box::new(move || self.sort_panel()))
        } else {
            None
        };
        let popup = crate::ui::sort_popup::anchored(
            trigger,
            panel,
            self.sort_open,
            Message::QuickSort(QuickSort::Close),
            !self.motion_enabled(),
        );
        row![filters, popup]
            .spacing(4)
            .align_y(iced::Alignment::Center)
            .into()
    }

    pub(super) fn view_switch(&self, current: ViewMode) -> Element<'static, Message> {
        let mut buttons = row![].spacing(3);
        for mode in ViewMode::ALL {
            let (icon, label) = match mode {
                ViewMode::Cards => (Icon::CardsView, "Карточки"),
                ViewMode::Compact => (Icon::BlocksView, "Компактные блоки"),
                ViewMode::List => (Icon::Bullet, "Список"),
            };
            let selected = mode == current;
            let focus = self.keyboard_focus && self.focus == Some(Focus::Display(mode));
            let action = Message::ChangeView(self.nav.page, mode);
            let enabled = !self.views_loading && !selected;
            let glyph = icon.view().width(19).height(19).style(move |theme, _| {
                let light = tokens::light(theme);
                iced::widget::svg::Style {
                    color: Some(if selected {
                        tokens::accent(light)
                    } else {
                        tokens::muted(light)
                    }),
                }
            });
            let control = button(container(glyph).center_x(39).center_y(36))
                .padding(0)
                .on_press_maybe(enabled.then(|| action.clone()))
                .style(move |theme, status| {
                    let accent = tokens::accent(tokens::light(theme));
                    let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: if selected {
                            Some(tokens::selected_fill(theme, false, 0.12).into())
                        } else {
                            hover.then(|| tokens::selected_fill(theme, true, 0.07).into())
                        },
                        border: iced::Border {
                            radius: 9.into(),
                            width: if focus { 2. } else { 1. },
                            color: if focus {
                                accent
                            } else if selected {
                                accent.scale_alpha(0.38)
                            } else {
                                iced::Color::TRANSPARENT
                            },
                        },
                        ..Default::default()
                    }
                });
            buttons = buttons.push(self.accessible_control(
                format!("view-{mode:?}"),
                label,
                enabled,
                action,
                crate::ui::tooltip::hint(control, label, iced::widget::tooltip::Position::Bottom),
            ));
        }
        row![
            container(iced::widget::Space::new().width(1).height(24))
                .style(|theme| container::background(tokens::panel(theme).border.color)),
            buttons
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center)
        .into()
    }

    pub(super) fn change_view(&mut self, page: Page, mode: ViewMode) -> Task<Message> {
        if self.views_loading
            || self.quit_after_views
            || page != self.nav.page
            || self.recovering()
            || self.nav.overlay.is_some()
            || self.nav.dialog.is_some()
            || self.cinema_present()
        {
            return Task::none();
        }
        let reset = match page {
            Page::List if mode != self.notes_view => {
                self.notes_view = mode;
                self.nav.list.reset_scroll();
                self.hover = None;
                self.tile_delete.clear();
                self.motion.clear();
                Self::scroll_list(0.)
            }
            Page::Cinema if mode != self.cinema_view => {
                self.cinema_view = mode;
                self.reset_cinema_view()
            }
            _ => return Task::none(),
        };
        self.focus = Some(Focus::Display(mode));
        Task::batch([reset, self.save_views()])
    }

    // Only one writer at a time. During a write the shell itself holds the latest pair.
    fn save_views(&mut self) -> Task<Message> {
        if self.demo || self.saving_views.is_some() {
            return Task::none();
        }
        let Some(dir) = self.settings_dir.clone() else {
            return Task::none();
        };
        let pair = (self.notes_view, self.cinema_view);
        self.saving_views = Some(pair);
        crate::app::worker::run(
            move || SettingsStore::save_view_modes(&dir, pair.0, pair.1).map_err(|e| e.to_string()),
            Message::ViewsSaved,
        )
    }

    pub(super) fn finish_view_save(&mut self, result: Result<(), String>) -> Task<Message> {
        if self.saving_views.take() != Some((self.notes_view, self.cinema_view)) {
            return self.save_views();
        }
        if let Err(error) = result {
            self.activity_toast(format!("Не удалось сохранить вид: {error}"), true);
        }
        if self.quit_after_views {
            self.quit_after_views = false;
            return self.update(Message::Navigate(Intent::Quit));
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_modes_sort_button_keeps_filter_sections_independent() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        shell.notes_section = NotesSection::Tags;
        assert!(!shell.targets().contains(&Focus::ListSort));
        shell.notes_view = ViewMode::List;
        assert!(shell.targets().contains(&Focus::ListSort));
        shell.nav.list.direction = crate::domain::query::Direction::Ascending;
        assert!(shell.list_sort_ascending());
        shell.grouped = true;
        assert!(!shell.list_sort_ascending());
        shell.focus = Some(Focus::ListSort);
        let _ = shell.activate();
        assert!(shell.sort_open && !shell.filters_open);
        assert_eq!(shell.notes_section, NotesSection::Tags);
        let _ = shell.update(Message::Dismiss);
        assert!(!shell.sort_open);
        shell.nav.page = Page::Cinema;
        let _ = shell.update(Message::Cinema(cinema::Action::Section(
            cinema::FilterSection::Announcements,
        )));
        shell.cinema_view = ViewMode::List;
        assert!(shell.targets().contains(&Focus::ListSort));
        assert!(!shell.list_sort_ascending());
        let _ = shell.update(Message::Cinema(cinema::Action::ReverseSort));
        assert!(shell.list_sort_ascending());
        shell.focus = Some(Focus::ListSort);
        let _ = shell.activate();
        assert!(shell.sort_open);
        assert!(
            shell
                .targets()
                .iter()
                .all(|target| matches!(target, Focus::QuickSort(_)))
        );
    }

    #[test]
    fn display_modes_are_independent_and_reselect_preserves_scroll() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        shell.nav.list.search = "Луна".into();
        shell
            .nav
            .list
            .remember_positions(&[(shell.cards[0].manifest.id, 280.)], 310.);
        let key = shell.note_grid_key();
        assert!(shell.targets().contains(&Focus::Display(ViewMode::Compact)));
        shell.focus = Some(Focus::Display(ViewMode::Compact));
        let _ = shell.activate();
        assert_eq!(shell.notes_view, ViewMode::Compact);
        assert_ne!(shell.note_grid_key(), key);
        assert_eq!(shell.nav.list.scroll_y, 0.);
        assert_eq!(shell.nav.list.scroll_anchor, None);
        assert_eq!(shell.nav.list.anchor_offset, 0.);
        assert_eq!(shell.nav.list.search, "Луна");
        shell.nav.list.scroll_y = 89.;
        let _ = shell.update(Message::ChangeView(Page::List, ViewMode::Compact));
        assert_eq!(shell.nav.list.scroll_y, 89.);
        assert_eq!(shell.cinema_view, ViewMode::Cards);
        shell.nav.page = Page::Cinema;
        let _ = shell.update(Message::ChangeView(Page::List, ViewMode::Cards));
        let _ = shell.update(Message::ChangeView(Page::Cinema, ViewMode::List));
        assert_eq!(
            (shell.notes_view, shell.cinema_view),
            (ViewMode::Compact, ViewMode::List)
        );
        assert!(shell.saving_views.is_none());
    }

    #[test]
    fn display_modes_wait_for_startup_and_save_latest_pair_before_quit() {
        let dir = tempfile::tempdir().unwrap();
        let mut shell = Shell::with_demo(true);
        shell.settings_dir = Some(dir.path().into());
        shell.demo = false;
        shell.nav.page = Page::List;
        shell.views_loading = true;
        let _ = shell.update(Message::ChangeView(Page::List, ViewMode::List));
        assert_eq!(shell.notes_view, ViewMode::Cards);
        let _ = shell.update(Message::ThemeLoaded(Ok((
            true,
            (ViewMode::Compact, ViewMode::List),
        ))));
        assert_eq!(shell.notes_view, ViewMode::Compact);
        assert_eq!(shell.cinema_view, ViewMode::List);
        shell.saving_views = Some((ViewMode::Compact, ViewMode::List));
        let _ = shell.update(Message::ChangeView(Page::List, ViewMode::Cards));
        let _ = shell.update(Message::ChangeView(Page::List, ViewMode::List));
        let _ = shell.effect(Effect::Quit);
        assert!(shell.quit_after_views);
        assert_eq!(
            shell.saving_views,
            Some((ViewMode::Compact, ViewMode::List))
        );
        let _save = shell.update(Message::ViewsSaved(Ok(())));
        assert_eq!(shell.saving_views, Some((ViewMode::List, ViewMode::List)));
        for _ in 0..200 {
            if SettingsStore::open(dir.path())
                .unwrap()
                .view_modes()
                .unwrap()
                == (ViewMode::List, ViewMode::List)
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("latest view pair was not persisted");
    }
}
